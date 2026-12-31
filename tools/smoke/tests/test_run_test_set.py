"""Tests of tools/smoke/run_test_set.py with a fake `reforgeon` program (fake_reforgeon.py).

Everything here is synthetic: no disc image exists, no real data directory is touched, and the
fake prints JSON built from the structure of the real program (see the fake's header).
"""

import contextlib
import importlib.util
import io
import json
import os
import pathlib
import re
import runpy
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

HERE = pathlib.Path(__file__).resolve().parent
SMOKE_DIR = HERE.parent
REPO_ROOT = SMOKE_DIR.parent.parent
FAKE = HERE / "fake_reforgeon.py"
GOLDEN_DIR = REPO_ROOT / "crates" / "reforgeon-cli" / "tests" / "golden"

SPEC = importlib.util.spec_from_file_location("run_test_set", SMOKE_DIR / "run_test_set.py")
rts = importlib.util.module_from_spec(SPEC)
sys.modules["run_test_set"] = rts
SPEC.loader.exec_module(rts)

PROGRAM = [sys.executable, "-I", "-S", str(FAKE)]
FORBIDDEN_TEXT = [
	re.compile(r"[A-Za-z]:[\\/]"),
	re.compile(r"/(home|Users|tmp|var)/"),
	re.compile(r"\\"),
	re.compile(r"\.(iso|chd|bin|elf)\b", re.IGNORECASE),
	re.compile(r"[0-9a-fA-F]{16,}"),
	re.compile(r"[\x00-\x08\x0b-\x1f\x7f]"),
	re.compile(r"someone|SECRETHOST|MARKER", re.IGNORECASE),
]
HOSTILE = "C:\\Users\\someone\\games\\MARKER.iso /home/someone/MARKER " + "ab" * 32 + " \x1b[2J\x00\r"


def pid_alive(pid):
	if os.name == "nt":
		import ctypes

		handle = ctypes.windll.kernel32.OpenProcess(0x1000, False, pid)
		if not handle:
			return False
		code = ctypes.c_ulong()
		ctypes.windll.kernel32.GetExitCodeProcess(handle, ctypes.byref(code))
		ctypes.windll.kernel32.CloseHandle(handle)
		return code.value == 259
	try:
		os.kill(pid, 0)
	except OSError:
		return False
	try:
		with open("/proc/%d/stat" % pid, encoding="ascii", errors="replace") as handle:
			# A zombie has been killed and only waits for its parent to collect it.
			return handle.read().rsplit(")", 1)[1].split()[0] != "Z"
	except (OSError, IndexError):
		return True


class Harness(unittest.TestCase):
	def setUp(self):
		self.tmp = tempfile.TemporaryDirectory()
		self.addCleanup(self.tmp.cleanup)
		root = pathlib.Path(self.tmp.name)
		self.root = root
		self.out = root / "MARKER_OUT"
		self.data = root / "MARKER_DATA"
		self.images = [str(root / "MARKER_SECRET_DIR" / "MARKER_ONE.iso"), str(root / "MARKER_SECRET_DIR" / "MARKER_TWO.iso")]
		self.log = root / "calls.log"
		self.state = root / "state"
		self.state.mkdir()
		env = {"SMOKE_FAKE_LOG": str(self.log), "SMOKE_FAKE_STATE": str(self.state),
			"SMOKE_FAKE_SCENARIO": str(root / "scenario.json")}
		patcher = mock.patch.dict(os.environ, env)
		patcher.start()
		self.addCleanup(patcher.stop)
		self.scenario({})

	def scenario(self, commands):
		(self.root / "scenario.json").write_text(json.dumps({"commands": commands}), encoding="utf-8")
		for item in self.state.glob("*.count"):
			item.unlink()

	def run_script(self, images=None, extra=None, data=True, out=True, program=PROGRAM):
		argv = []
		if data:
			argv += ["--data-dir", str(self.data)]
		if out:
			argv += ["--out", str(self.out)]
		argv += ["--step-seconds", "20", "--build-seconds", "20", "--run-seconds", "1"]
		argv += extra or []
		argv += self.images if images is None else images
		stdout, stderr = io.StringIO(), io.StringIO()
		with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
			code = rts.main(argv, program_argv=program)
		return code, stdout.getvalue(), stderr.getvalue()

	def records(self):
		return [json.loads(p.read_text(encoding="utf-8")) for p in sorted(self.out.glob("title-*.json"))]

	def calls(self):
		if not self.log.exists():
			return []
		return [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines()]

	def assert_clean(self, *texts):
		for text in texts:
			for pattern in FORBIDDEN_TEXT:
				self.assertIsNone(pattern.search(text), (pattern.pattern, text[:300]))
			for marker in (str(self.root), self.tmp.name):
				self.assertNotIn(marker, text)

	def step(self, record, name):
		return next(s for s in record["steps"] if s["name"] == name)


class Success(Harness):
	def test_one_title_runs_every_command_with_the_required_flags(self):
		code, out, err = self.run_script(images=self.images[:1])
		self.assertEqual(code, 0, err)
		(record,) = self.records()
		self.assertEqual(record["game_id"], "SLUS-21672")
		self.assertEqual(record["level"], "C3")
		self.assertEqual(record["first_failing_level"], "C4")
		self.assertIsNone(record["first_failing_stage"])
		self.assertEqual(record["reforgeon_version"], "0.7.0")
		self.assertTrue(record["completed"])
		self.assertEqual(record["run"]["ended_by"], "exited")
		self.assertEqual(set(record), rts.RECORD_FIELDS)
		for step in record["steps"]:
			self.assertEqual(set(step), rts.STEP_FIELDS)
			self.assertIsInstance(step["duration_ms"], int)
			self.assertEqual(step["exit_status"], 0)
		self.assertEqual([s["name"] for s in record["steps"]], ["identify", "add", "build", "run", "report"])
		self.assertTrue(all(s["outcome"] == "ok" for s in record["steps"]), record["steps"])
		calls = self.calls()
		commands = calls
		self.assertEqual(commands[0], ["--version"])
		for argv in commands[1:]:
			self.assertEqual(argv[:4], ["--json", "--offline", "--data-dir", str(self.data)], argv)
		tails = [argv[4:] for argv in commands[1:]]
		self.assertEqual(tails[0][0], "identify")
		self.assertEqual(tails[1][:2], ["library", "add"])
		self.assertEqual([t[0] for t in tails[2:]], ["build", "run", "report"])
		self.assertEqual(tails[2], ["build", "SLUS-21672"])
		self.assert_clean(out, err, json.dumps(record))

	def test_two_titles_make_two_records_and_the_screen_has_no_path(self):
		code, out, err = self.run_script()
		self.assertEqual(code, 0)
		self.assertEqual(len(self.records()), 2)
		self.assertEqual(sorted(p.name for p in self.out.iterdir()), ["title-001.json", "title-002.json"])
		self.assert_clean(out, err)

class ScanCanFail(Harness):
	def test_the_forbidden_content_scan_catches_what_it_is_meant_to_catch(self):
		for text in ["C:\\Users\\u\\x", "/home/u/x", "see " + "ab" * 16, "disc.iso", "esc \x1b[2J", "MARKER", self.tmp.name]:
			with self.subTest(text=text[:12]):
				with self.assertRaises(AssertionError):
					self.assert_clean(text)
		self.assert_clean("title 1 of 2: game SLUS-21672, level C3, first failing stage none")


class Failures(Harness):
	STAGES = [("identify", "identify", ["add", "build", "run", "report"]), ("library-add", "add", ["build", "run", "report"]),
		("build", "build", ["run", "report"]), ("run", "run", []), ("report", "report", [])]

	def test_every_stage_failing_is_recorded(self):
		for key, stage, skipped in self.STAGES:
			with self.subTest(stage=stage):
				if self.out.exists():
					self.out = self.root / ("MARKER_OUT_" + stage)
				self.scenario({key: {"mode": "fail", "code": "RF-ENGINE-004", "exit": 21, "stage": "check"}})
				self.log.unlink(missing_ok=True)
				code, out, err = self.run_script(images=self.images[:1])
				self.assertEqual(code, 0, err)
				(first,) = self.records()
				self.assertEqual(first["first_failing_stage"], stage)
				self.assertEqual(first["error_code"], "RF-ENGINE-004")
				self.assertEqual(self.step(first, stage)["outcome"], "failed")
				self.assertEqual(self.step(first, stage)["exit_status"], 21)
				for name in skipped:
					self.assertEqual(self.step(first, name)["outcome"], "skipped", (stage, name))
				if stage == "build":
					self.assertEqual(first["build_stage"], "check")
					self.assertIsNone(first["level"], "the report of an older build is not asked for")
					self.assertNotIn("report", [c[4] for c in self.calls() if len(c) > 4], "no report after a failed build")
				self.assert_clean(out, err, json.dumps(first))

	def test_the_next_title_still_runs_after_a_failed_one(self):
		self.scenario({"identify": [{"mode": "fail", "code": "RF-DISC-001", "exit": 21}, {}]})
		code, out, err = self.run_script()
		self.assertEqual(code, 0, err)
		first, second = self.records()
		self.assertEqual(first["first_failing_stage"], "identify")
		self.assertIsNone(first["game_id"], "a title that fails before identification has no game id")
		self.assertTrue(all(self.step(first, n)["outcome"] == "skipped" for n in ("add", "build", "run", "report")))
		self.assertIsNone(second["first_failing_stage"])
		self.assertTrue(second["completed"])
		self.assert_clean(out, err)

	def test_the_report_is_still_asked_after_a_failed_run_and_is_the_only_source_of_the_level(self):
		self.scenario({"run": {"mode": "fail", "code": "RF-ENGINE-006", "exit": 22}, "report": {"fields": {"level": "C2"}}})
		self.run_script(images=self.images[:1])
		(record,) = self.records()
		self.assertEqual(record["level"], "C2")
		self.assertEqual(record["first_failing_stage"], "run")
		self.scenario({"run": {"mode": "fail", "exit": 22}, "report": {"mode": "fail", "exit": 1}})
		self.out = self.root / "OUT2"
		self.run_script(images=self.images[:1])
		(record,) = self.records()
		self.assertIsNone(record["level"], "no report, no level: the script never invents one")

	def test_a_program_that_cannot_start_stops_early(self):
		code, out, err = self.run_script(program=[str(self.root / "MARKER_NO_SUCH_PROGRAM")])
		self.assertEqual(code, 2)
		self.assertFalse(self.out.exists())
		self.assert_clean(out, err)


class BadOutput(Harness):
	def check_invalid(self, behaviour, outcome, key="identify", extra=None):
		self.scenario({key: behaviour})
		code, out, err = self.run_script(images=self.images[:1], extra=extra)
		self.assertEqual(code, 0, err)
		(record,) = self.records()
		self.assertEqual(record["first_failing_stage"], "identify" if key == "identify" else key)
		return record

	def test_not_json_is_invalid_output(self):
		record = self.check_invalid({"mode": "raw", "lines": ["not json", "{broken", "\x1b[2J"]}, "invalid-output")
		self.assertEqual(self.step(record, "identify")["outcome"], "invalid-output")

	def test_exit_zero_without_a_terminal_event_is_invalid_output(self):
		record = self.check_invalid({"mode": "raw", "lines": ['{"event":"job.started"}']}, "invalid-output")
		self.assertEqual(self.step(record, "identify")["outcome"], "invalid-output")

	def test_empty_output_is_invalid_output(self):
		record = self.check_invalid({"mode": "raw", "lines": []}, "invalid-output")
		self.assertEqual(self.step(record, "identify")["outcome"], "invalid-output")

	def test_a_line_over_the_line_limit_is_dropped_not_stored(self):
		record = self.check_invalid({"mode": "longline", "bytes": 300000}, "invalid-output")
		self.assertEqual(self.step(record, "identify")["outcome"], "invalid-output")

	def test_output_beyond_the_total_limit_stops_the_child(self):
		record = self.check_invalid({"mode": "flood", "bytes": 50 << 20}, "output-limit", extra=["--max-output-mib", "1"])
		self.assertEqual(self.step(record, "identify")["outcome"], "output-limit")

	def test_a_failure_exit_without_a_failure_event_has_no_error_code(self):
		record = self.check_invalid({"mode": "raw", "lines": ["x"], "exit": 7}, "failed")
		self.assertEqual(self.step(record, "identify")["outcome"], "failed")
		self.assertEqual(self.step(record, "identify")["exit_status"], 7)
		self.assertIsNone(record["error_code"])

	def test_stderr_is_never_stored_or_shown(self):
		self.scenario({"identify": {"mode": "raw", "lines": ["x"], "exit": 1, "stderr": "error: " + HOSTILE}})
		code, out, err = self.run_script(images=self.images[:1])
		self.assert_clean(out, err, json.dumps(self.records()))


class Hostile(Harness):
	def test_hostile_strings_in_every_field_never_reach_a_record_or_the_screen(self):
		hostile_result = {"game_id": HOSTILE, "level": HOSTILE, "first_failing": {"level": HOSTILE, "reason": HOSTILE},
			"build_id": HOSTILE, "paths": {"json": HOSTILE}, "failed_stage": HOSTILE, "outcome": HOSTILE}
		self.scenario({
			"version": {"text": "reforgeon " + HOSTILE},
			"identify": {"fields": {"game_id": HOSTILE, "volume_id": HOSTILE}},
			"library-add": {"fields": {"entry": {"game_id": HOSTILE}}},
			"build": {"fields": hostile_result},
			"run": {"fields": hostile_result},
			"report": {"fields": hostile_result},
		})
		code, out, err = self.run_script(images=self.images[:1])
		self.assertEqual(code, 0, err)
		for record in self.records():
			self.assertIsNone(record["game_id"])
			self.assertIsNone(record["level"])
			self.assertIsNone(record["first_failing_level"])
			self.assertIsNone(record["reforgeon_version"])
			self.assert_clean(json.dumps(record))
		self.assert_clean(out, err)

	def test_hostile_failure_text_cannot_enter_the_record(self):
		self.scenario({"build": {"mode": "fail", "code": HOSTILE, "message": HOSTILE, "stage": HOSTILE, "exit": 21}})
		code, out, err = self.run_script(images=self.images[:1])
		(record,) = self.records()
		self.assertIsNone(record["error_code"])
		self.assertIsNone(record["build_stage"])
		self.assertEqual(record["first_failing_stage"], "build")
		self.assert_clean(out, err, json.dumps(record))

	def test_the_whole_output_has_no_forbidden_content_with_valid_and_hostile_fields_mixed(self):
		self.scenario({
			"build": [{"mode": "fail", "code": "RF-ENGINE-004", "message": HOSTILE, "stage": "check", "exit": 21}, {}],
			"report": {"fields": {"first_failing": {"level": "C4", "reason": HOSTILE}}},
			"run": [{"mode": "raw", "lines": [HOSTILE, json.dumps({"event": "job.failed", "code": HOSTILE})], "exit": 1, "stderr": HOSTILE}, {}],
		})
		code, out, err = self.run_script()
		combined = out + err + "".join(p.read_text(encoding="utf-8") for p in self.out.iterdir())
		self.assert_clean(combined)
		for record in self.records():
			self.assertEqual(set(record), rts.RECORD_FIELDS)
			self.assertLess(len(json.dumps(record)), rts.MAX_RECORD_BYTES)

class Interruption(Harness):
	def test_ctrl_c_kills_the_child_keeps_finished_records_and_marks_the_interrupted_one(self):
		pidfile = self.root / "run.pid"
		self.scenario({"build": [{}, {"sleep": 60, "pidfile": str(pidfile)}]})
		real_wait = rts._wait
		state = {"hit": False}

		def interrupting_wait(proc, timeout):
			if pidfile.exists() and not state["hit"]:
				state["hit"] = True
				raise KeyboardInterrupt
			return real_wait(proc, timeout)

		with mock.patch.object(rts, "_wait", interrupting_wait):
			code, out, err = self.run_script(extra=["--build-seconds", "30"])
		self.assertEqual(code, 130)
		first, second = self.records()
		self.assertTrue(first["completed"])
		self.assertFalse(second["completed"])
		self.assertEqual(self.step(second, "build")["outcome"], "interrupted")
		self.assertEqual(second["first_failing_stage"], "build")
		pid = int(pidfile.read_text())
		deadline = time.monotonic() + 5
		while pid_alive(pid) and time.monotonic() < deadline:
			time.sleep(0.1)
		self.assertFalse(pid_alive(pid))
		self.assert_clean(out, err)


class NoSetup(Harness):
	def test_nothing_is_downloaded_the_script_never_prepares_or_configures(self):
		self.run_script()
		for argv in self.calls():
			joined = " ".join(argv)
			self.assertNotIn("prepare", joined)
			self.assertNotIn("config", joined)
			if "--json" in argv:
				self.assertIn("--offline", argv)


class Refusals(Harness):
	def refused(self, code_expected=2, **kwargs):
		code, out, err = self.run_script(**kwargs)
		self.assertEqual(code, code_expected, (out, err))
		self.assertEqual(self.calls(), [], "nothing was started")
		self.assert_clean(out, err)
		return out + err

	def test_no_data_dir_is_refused(self):
		self.refused(data=False)

	def test_the_default_data_directories_are_refused(self):
		base = self.root / "home"
		env = {"LOCALAPPDATA": str(base / "local"), "HOME": str(base / "home"), "XDG_DATA_HOME": str(base / "xdg")}
		candidates = [base / "local" / "reforgeon", base / "local" / rts.OLD_DIR, base / "home" / ".local" / "share" / "reforgeon",
			base / "xdg" / "reforgeon", base / "home" / "Library" / "Application Support" / rts.OLD_DIR]
		with mock.patch.dict(os.environ, env):
			for candidate in candidates:
				self.data = candidate
				self.refused()

	def test_an_existing_non_empty_out_folder_is_refused_and_nothing_is_overwritten(self):
		self.out.mkdir()
		(self.out / "title-001.json").write_text("keep", encoding="utf-8")
		self.refused()
		self.assertEqual((self.out / "title-001.json").read_text(encoding="utf-8"), "keep")

	def test_an_out_that_is_a_file_is_refused(self):
		self.out.write_text("x", encoding="utf-8")
		self.refused()

	def test_the_program_must_be_named_by_its_path_and_is_never_searched_for(self):
		base = ["--data-dir", str(self.data), "--out", str(self.out), self.images[0]]
		for extra in ([], ["--reforgeon", "python"], ["--reforgeon", str(self.root / "MARKER_none.exe")], ["--reforgeon", str(self.root)]):
			with self.subTest(extra=len(extra)):
				stdout, stderr = io.StringIO(), io.StringIO()
				with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
					code = rts.main(base + extra)
				self.assertEqual(code, 2, stderr.getvalue())
				self.assertFalse(self.out.exists())
				self.assert_clean(stdout.getvalue(), stderr.getvalue())

	def test_no_out_is_refused(self):
		self.refused(out=False)

	def test_no_images_is_refused(self):
		self.refused(images=[])

	def test_an_image_that_looks_like_an_option_is_refused(self):
		self.refused(images=["--data-dir"])

	def test_an_empty_run_limit_is_refused(self):
		self.refused(extra=["--run-seconds", "0"])

	def test_usage_errors_do_not_echo_the_arguments(self):
		stdout, stderr = io.StringIO(), io.StringIO()
		with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
			code = rts.main(["--bogus", "MARKER_VALUE", "--data-dir", "MARKER_D"], program_argv=PROGRAM)
		self.assertEqual(code, 2)
		self.assert_clean(stdout.getvalue(), stderr.getvalue())
		self.assertNotIn("bogus", stderr.getvalue())

	def test_the_title_does_not_need_to_exist_the_script_never_opens_an_image(self):
		code, _, _ = self.run_script(images=self.images[:1])
		self.assertEqual(code, 0)
		self.assertFalse(pathlib.Path(self.images[0]).exists())


class ListFile(Harness):
	def listed(self, text, expect=0):
		path = self.root / "titles.txt"
		path.write_bytes(text if isinstance(text, bytes) else text.encode("utf-8"))
		code, out, err = self.run_script(images=[], extra=["--list", str(path)])
		self.assertEqual(code, expect, (out, err))
		self.assert_clean(out, err)
		return code

	def test_comments_and_blank_lines_are_skipped(self):
		self.listed("# local list\n\n%s\n  \n%s\n" % tuple(self.images))
		self.assertEqual(len(self.records()), 2)

	def test_control_characters_and_options_are_refused_without_echo(self):
		self.listed("good\x00bad\n", expect=2)
		self.listed("--json\n", expect=2)
		self.listed(b"\xff\xfe\n", expect=2)

	def test_a_huge_list_is_refused(self):
		self.listed("\n".join(["x" * 10] * (rts.MAX_TITLES + 1)), expect=2)
		self.listed("x" * (rts.MAX_LIST_BYTES + 1), expect=2)

	def test_a_missing_list_file_is_refused(self):
		code, out, err = self.run_script(images=[], extra=["--list", str(self.root / "MARKER_none.txt")])
		self.assertEqual(code, 2)
		self.assert_clean(out, err)


class JumpClock:
	"""A clock that jumps past every time limit as soon as `ready()` is true.

	The limit is then reached at a chosen moment (the process tree exists), not after a guessed number of
	seconds, so these tests do not depend on how fast the machine is.
	"""

	def __init__(self, ready):
		self.ready = ready
		self.offset = 0.0

	def monotonic(self):
		if not self.offset and self.ready():
			self.offset = 100000.0
		return time.monotonic() + self.offset


def wait_dead(pid, seconds=15):
	deadline = time.monotonic() + seconds
	while pid_alive(pid) and time.monotonic() < deadline:
		time.sleep(0.05)
	return not pid_alive(pid)


class ReportHonesty(Harness):
	def test_a_report_about_another_build_gives_no_level(self):
		self.scenario({"report": {"fields": {"started_build_id": "bld-20250101T000000Z-deadbeef", "level": "C5"}}})
		self.run_script(images=self.images[:1])
		(record,) = self.records()
		self.assertIsNone(record["level"])
		self.assertIsNone(record["first_failing_level"])
		self.assertEqual(self.step(record, "report")["outcome"], "invalid-output")
		self.assertEqual(record["first_failing_stage"], "report")

	def test_a_report_that_names_no_build_gives_no_level(self):
		lines = [json.dumps({"event": "job.started", "args": {}}), json.dumps({"event": "job.finished", "state": "succeeded",
			"result": {"level": "C5", "first_failing": None}})]
		self.scenario({"report": {"mode": "raw", "lines": lines}})
		self.run_script(images=self.images[:1])
		(record,) = self.records()
		self.assertIsNone(record["level"])
		self.assertEqual(record["first_failing_stage"], "report")

	def test_a_build_that_names_no_build_gives_no_level(self):
		lines = [json.dumps({"event": "job.started", "args": {}}), json.dumps({"event": "job.finished", "state": "succeeded",
			"result": {}})]
		self.scenario({"build": {"mode": "raw", "lines": lines}})
		self.run_script(images=self.images[:1])
		(record,) = self.records()
		self.assertIsNone(record["level"], "the level of a report cannot be tied to this run's build")

	def test_after_a_failed_build_the_old_level_is_never_recorded(self):
		self.scenario({"build": {"mode": "fail", "exit": 21, "stage": "build"}, "report": {"fields": {"level": "C5"}}})
		self.run_script(images=self.images[:1])
		(record,) = self.records()
		self.assertIsNone(record["level"])
		self.assertEqual(self.step(record, "report")["outcome"], "skipped")
		self.assertNotIn("report", [c[4] for c in self.calls() if len(c) > 4])

class ProcessTree(Harness):
	"""The game is started in a process group of its own, so ending the program's group is not enough."""

	def run_with_tree(self, behaviour, key="run", extra=None, images=None):
		pidfile = self.root / "game.pid"
		behaviour = dict(behaviour, grandchild=str(pidfile))
		self.scenario({key: behaviour})
		with mock.patch.object(rts, "time", JumpClock(pidfile.exists)):
			result = self.run_script(images=images or self.images[:1], extra=extra or ["--run-seconds", "30", "--build-seconds", "30"])
		self.assertTrue(pidfile.exists(), "the fake never started its game")
		return int(pidfile.read_text()), result

	def test_the_game_dies_with_the_program_at_the_time_limit_and_the_record_claims_nothing_more(self):
		game, (code, out, err) = self.run_with_tree({"sleep": 60})
		(record,) = self.records()
		self.assertEqual(self.step(record, "run")["outcome"], "limit-reached")
		self.assertEqual(record["run"], {"limit_seconds": 30, "ended_by": "limit"})
		self.assertIsNone(record["first_failing_stage"], "reaching the limit is not a failure")
		self.assertIsNone(self.step(record, "run")["exit_status"], "a killed program has no exit status")
		self.assertEqual(self.step(record, "report")["outcome"], "ok")
		self.assertNotRegex(out + json.dumps(record), r"(?i)playable|plays|works")
		self.assert_clean(out, err, json.dumps(record))
		self.assertTrue(wait_dead(game), "the game was left running")

	def test_the_game_dies_when_a_build_step_times_out(self):
		game, _ = self.run_with_tree({"sleep": 60}, key="build")
		(record,) = self.records()
		self.assertEqual(self.step(record, "build")["outcome"], "timeout")
		self.assertEqual(record["first_failing_stage"], "build")
		self.assertIsNone(self.step(record, "build")["exit_status"])
		self.assertTrue(wait_dead(game), "the tool of a build was left running")

	def test_a_game_that_keeps_the_output_pipe_open_does_not_hang_the_script(self):
		started = time.monotonic()
		game, _ = self.run_with_tree({"sleep": 60, "hold_stdout": True})
		self.assertLess(time.monotonic() - started, 60)
		self.assertTrue(wait_dead(game))

	def test_ctrl_c_ends_the_game_too(self):
		pidfile = self.root / "game.pid"
		self.scenario({"run": {"grandchild": str(pidfile), "sleep": 60}})
		real_wait = rts._wait
		state = {"hit": False}

		def interrupting_wait(proc, timeout):
			if pidfile.exists() and not state["hit"]:
				state["hit"] = True
				raise KeyboardInterrupt
			return real_wait(proc, timeout)

		with mock.patch.object(rts, "_wait", interrupting_wait):
			code, out, err = self.run_script(images=self.images[:1], extra=["--run-seconds", "60"])
		self.assertEqual(code, 130)
		(record,) = self.records()
		self.assertEqual(self.step(record, "run")["outcome"], "interrupted")
		self.assertFalse(record["completed"])
		self.assertTrue(wait_dead(int(pidfile.read_text())), "Ctrl+C left the game running")

	def test_a_second_ctrl_c_while_the_tree_is_ended_does_not_leave_the_game(self):
		pidfile = self.root / "game.pid"
		self.scenario({"run": {"grandchild": str(pidfile), "sleep": 60}})
		real_wait, real_terminate = rts._wait, rts._terminate
		state = {"waits": 0, "terminates": 0}

		def interrupting_wait(proc, timeout):
			if pidfile.exists():
				raise KeyboardInterrupt
			return real_wait(proc, timeout)

		def impatient_terminate(proc, job=None):
			if pidfile.exists():
				state["terminates"] += 1
				if state["terminates"] == 1:
					raise KeyboardInterrupt
			return real_terminate(proc, job)

		with mock.patch.object(rts, "_wait", interrupting_wait), mock.patch.object(rts, "_terminate", impatient_terminate):
			code, out, err = self.run_script(images=self.images[:1], extra=["--run-seconds", "60"])
		self.assertEqual(code, 130)
		self.assertGreaterEqual(state["terminates"], 2)
		self.assertTrue(wait_dead(int(pidfile.read_text())))

	@unittest.skipUnless(os.name == "nt", "the job object exists on Windows only; POSIX has no way to find a game the program left after it exited")
	def test_windows_a_game_left_behind_by_a_program_that_exited_is_ended(self):
		pidfile = self.root / "game.pid"
		self.scenario({"run": {"grandchild": str(pidfile), "exit_early": True}})
		code, out, err = self.run_script(images=self.images[:1], extra=["--run-seconds", "30"])
		self.assertEqual(code, 0, err)
		self.assertTrue(wait_dead(int(pidfile.read_text())), "the job object did not end the stray game")

	@unittest.skipUnless(os.name == "nt", "job objects are Windows only")
	def test_windows_closing_a_job_twice_is_safe_and_ends_its_process(self):
		sleeper = subprocess.Popen([sys.executable, "-I", "-S", "-c", "import time; time.sleep(60)"], stdin=subprocess.DEVNULL)
		self.addCleanup(sleeper.kill)
		job = rts.open_job(sleeper.pid)
		self.assertIsNotNone(job, "no job object could be made")
		job.close()
		job.close()
		self.assertTrue(wait_dead(sleeper.pid))


class ProcessTable(unittest.TestCase):
	def test_the_table_is_parsed_and_only_descendants_are_found(self):
		table = rts.parse_process_table("  1 0\n 20 1\n 21 20\n 22 21\n 30 1\nbad line\n 99999999999 1\n x 1\n")
		self.assertEqual(table, {1: 0, 20: 1, 21: 20, 22: 21, 30: 1})
		self.assertEqual(rts.descendants_of(table, 20), {21, 22})
		self.assertEqual(rts.descendants_of(table, 30), set())
		self.assertEqual(rts.descendants_of({5: 6, 6: 5}, 5), {6}, "a cycle ends")
		self.assertEqual(rts.descendants_of({}, 5), set())


def make_dir_link(link, target):
	"""A symbolic link, or on Windows a junction, between two temporary folders. Returns how it was made."""
	try:
		os.symlink(target, link, target_is_directory=True)
		return "symlink"
	except (OSError, NotImplementedError):
		if os.name == "nt":
			done = subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(target)], stdin=subprocess.DEVNULL,
				stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)
			if done.returncode == 0:
				return "junction"
		raise unittest.SkipTest("this machine cannot make a link")


def remove_link(link):
	"""Removes the link itself, never what it points to."""
	try:
		os.rmdir(link)
	except OSError:
		os.unlink(link)


class DataFolderGuard(Harness):
	def setUp(self):
		super().setUp()
		base = self.root / "home"
		self.local = base / "local"
		self.default = self.local / "reforgeon"
		env = {"LOCALAPPDATA": str(self.local), "HOME": str(base / "h"), "USERPROFILE": str(base / "h"), "XDG_DATA_HOME": str(base / "xdg")}
		patcher = mock.patch.dict(os.environ, env)
		patcher.start()
		self.addCleanup(patcher.stop)
		self.default.mkdir(parents=True)
		(self.default / "library.json").write_text("{}", encoding="utf-8")

	def refused(self):
		code, out, err = self.run_script()
		self.assertEqual(code, 2, (out, err))
		self.assertEqual(self.calls(), [], "no command may start")
		self.assert_clean(out, err)

	def test_a_link_to_the_default_folder_is_refused(self):
		link = self.root / "MARKER_LINK"
		make_dir_link(link, self.default)
		self.addCleanup(remove_link, link)
		self.data = link
		self.refused()
		self.assertEqual((self.default / "library.json").read_text(encoding="utf-8"), "{}")
		self.assertEqual(sorted(p.name for p in self.default.iterdir()), ["library.json"], "nothing was added to the real folder")

	def test_a_folder_inside_the_default_folder_is_refused(self):
		self.data = self.default / "inner"
		self.refused()
		self.assertFalse(self.data.exists())

	def test_a_folder_that_contains_the_default_folder_is_refused(self):
		for parent in (self.local, self.local.parent):
			self.data = parent
			self.refused()

	def test_a_dotdot_and_a_trailing_separator_do_not_hide_the_default_folder(self):
		for spelled in (str(self.local / "x" / ".." / "reforgeon"), str(self.default) + os.sep):
			self.data = spelled
			self.refused()

	def test_another_letter_case_of_the_default_folder_is_refused_on_a_disk_that_ignores_case(self):
		spelled = str(self.default).swapcase()
		if spelled == str(self.default) or not os.path.isdir(spelled):
			self.skipTest("this disk tells folders apart by letter case, so that spelling is another folder")
		self.data = spelled
		self.refused()

	def test_a_link_that_points_into_the_default_folder_from_inside_a_safe_folder_is_refused(self):
		safe = self.root / "MARKER_SAFE"
		safe.mkdir()
		link = safe / "inner"
		make_dir_link(link, self.default)
		self.addCleanup(remove_link, link)
		self.data = link
		self.refused()

	def test_the_data_folder_is_checked_again_before_every_command(self):
		safe = self.root / "MARKER_SWAP"
		safe.mkdir()
		runner = rts.Runner(PROGRAM, str(safe), rts.Limits())
		runner.run("version", ["--version"], 30, global_flags=False)
		before = len(self.calls())
		self.assertEqual(before, 1)
		safe.rmdir()
		make_dir_link(safe, self.default)
		self.addCleanup(remove_link, safe)
		with self.assertRaises(rts.Refusal):
			runner.run("identify", ["identify", "x"], 30)
		self.assertEqual(len(self.calls()), before, "no command was started after the swap")

	def test_the_records_folder_is_not_inside_or_equal_to_the_data_folder(self):
		self.data.mkdir()
		for out in (self.data, self.data / "records"):
			self.out = out
			self.refused()

	def test_the_records_folder_needs_an_existing_parent_and_creates_no_other_folder(self):
		self.out = self.root / "MARKER_MISSING" / "MARKER_DEEP"
		self.refused()
		self.assertFalse((self.root / "MARKER_MISSING").exists())

	def test_variables_that_name_a_data_folder_never_reach_the_program(self):
		extra = {"REFORGEON_DATA_DIR": str(self.default), rts.OLD_PREFIX + "DATA_DIR": str(self.default), "REFORGEON_OFFLINE": "0"}
		with mock.patch.dict(os.environ, extra):
			code, out, err = self.run_script(images=self.images[:1])
		self.assertEqual(code, 0, err)
		names = [json.loads(line) for line in pathlib.Path(str(self.log) + ".env").read_text(encoding="utf-8").splitlines()]
		self.assertTrue(names)
		self.assertTrue(all(n == [] for n in names), names)
		for argv in self.calls()[1:]:
			self.assertEqual(argv[argv.index("--data-dir") + 1], str(self.data))


class RecordFile(Harness):
	def test_an_existing_record_or_a_link_in_its_place_is_never_overwritten(self):
		self.out.mkdir()
		target = self.root / "MARKER_TARGET.txt"
		target.write_text("keep", encoding="utf-8")
		(self.out / "title-001.json").write_text("mine", encoding="utf-8")
		with self.assertRaises(FileExistsError):
			rts.write_record(str(self.out), 1, {"a": 1})
		self.assertEqual((self.out / "title-001.json").read_text(encoding="utf-8"), "mine")
		try:
			os.symlink(target, self.out / "title-002.json")
		except (OSError, NotImplementedError):
			return
		with self.assertRaises(FileExistsError):
			rts.write_record(str(self.out), 2, {"a": 1})
		self.assertEqual(target.read_text(encoding="utf-8"), "keep")

	def test_a_failed_write_leaves_no_partial_record(self):
		self.out.mkdir()
		with mock.patch.object(rts.os, "fsync", side_effect=OSError("MARKER")):
			with self.assertRaises(OSError):
				rts.write_record(str(self.out), 1, {"a": 1})
		self.assertEqual(list(self.out.iterdir()), [])


class WhenTheScriptItselfFails(Harness):
	def as_main(self, side_effect):
		argv = ["run_test_set.py", "--data-dir", str(self.data), "--out", str(self.out), "--reforgeon", str(FAKE), self.images[0]]
		stderr, stdout = io.StringIO(), io.StringIO()
		with mock.patch.object(sys, "argv", argv), mock.patch("subprocess.Popen", side_effect=side_effect):
			with contextlib.redirect_stderr(stderr), contextlib.redirect_stdout(stdout):
				with self.assertRaises(SystemExit) as stop:
					runpy.run_path(str(SMOKE_DIR / "run_test_set.py"), run_name="__main__")
		return stop.exception.code, stdout.getvalue(), stderr.getvalue()

	def keep_signal_handlers(self):
		if os.name != "nt":
			for name in ("SIGTERM", "SIGHUP"):
				self.addCleanup(signal.signal, getattr(signal, name), signal.getsignal(getattr(signal, name)))

	def test_an_unexpected_error_prints_one_fixed_line_and_no_traceback(self):
		self.keep_signal_handlers()
		code, out, err = self.as_main(RuntimeError("C:\\Users\\someone\\MARKER.iso /home/someone/MARKER"))
		self.assertEqual(code, 1)
		self.assertNotIn("Traceback", err)
		self.assertEqual(len(err.strip().splitlines()), 1)
		self.assert_clean(out, err)

	def test_ctrl_c_anywhere_prints_no_traceback(self):
		self.keep_signal_handlers()
		code, out, err = self.as_main(KeyboardInterrupt())
		self.assertEqual(code, 130)
		self.assertNotIn("Traceback", err)
		self.assert_clean(out, err)

	def test_ctrl_c_between_two_steps_keeps_the_records_and_prints_no_traceback(self):
		with mock.patch.object(rts, "write_record", side_effect=KeyboardInterrupt):
			code, out, err = self.run_script(images=self.images[:1])
		self.assertEqual(code, 130)
		self.assertNotIn("Traceback", err)
		self.assert_clean(out, err)

	def test_a_hang_up_or_a_kill_is_handled_like_ctrl_c_on_posix(self):
		if os.name == "nt":
			self.skipTest("POSIX signals only")
		self.keep_signal_handlers()
		rts.install_signal_handlers()
		for name in ("SIGTERM", "SIGHUP"):
			with self.assertRaises(KeyboardInterrupt):
				signal.getsignal(getattr(signal, name))(getattr(signal, name), None)

	def test_arguments_that_are_not_valid_text_are_never_echoed_and_never_crash(self):
		bad = "MARKER_\udcff"
		for kwargs in ({"images": [bad]}, {"extra": ["--list", bad], "images": []}):
			with self.subTest(kwargs=list(kwargs)):
				if self.out.exists():
					self.out = self.root / "OUT_BAD"
				code, out, err = self.run_script(**kwargs)
				self.assertIn(code, (0, 2), (out, err))
				self.assertNotIn("Traceback", err)
				self.assertNotIn("MARKER_", out + err)
		self.data = bad
		code, out, err = self.run_script()
		self.assertIn(code, (0, 2))
		self.assertNotIn("MARKER_", out + err)
		self.assertNotIn("Traceback", err)


class FakeMatchesTheRealProgram(unittest.TestCase):
	"""The fake's documents are checked against the goldens of the real program."""

	@staticmethod
	def golden_lines(name):
		text = (GOLDEN_DIR / name).read_text(encoding="utf-8")
		body = text.split("--- stdout ---\n", 1)[1].split("--- stderr ---", 1)[0]
		body = re.sub(r"<(MS|PID)>", "0", body)
		return [json.loads(line) for line in body.splitlines() if line.strip()]

	@staticmethod
	def fake_lines(key):
		sys.path.insert(0, str(HERE))
		try:
			import fake_reforgeon as fake
		finally:
			sys.path.pop(0)
		buffer = io.StringIO()
		with contextlib.redirect_stdout(buffer):
			fake.ok_output(key, {})
		return [json.loads(line) for line in buffer.getvalue().splitlines()]

	def test_event_names_and_the_terminal_keys_match_the_goldens(self):
		for key, golden in [("identify", "identify.json.txt"), ("library-add", "library-add.json.txt"),
				("build", "build.json.txt"), ("run", "run.json.txt"), ("report", "report.json.txt")]:
			with self.subTest(key=key):
				real, fake = self.golden_lines(golden), self.fake_lines(key)
				self.assertEqual({e["event"] for e in fake}, {e["event"] for e in real})
				self.assertEqual(set(fake[-1]), set(real[-1]))
				self.assertEqual(set(fake[-1]["result"]) - set(real[-1]["result"]) - {"schema_version"}, set())

	def test_the_build_id_of_the_real_goldens_is_where_the_script_reads_it(self):
		valid = "bld-20261128T120000Z-a1b2c3d4"
		ids = []
		for name in ("build.json.txt", "report.json.txt"):
			text = (GOLDEN_DIR / name).read_text(encoding="utf-8").split("--- stdout ---\n", 1)[1].split("--- stderr ---", 1)[0]
			collector = rts.Collector(rts.Limits())
			for line in text.replace("<BUILD>", valid).replace("<MS>", "0").splitlines():
				if line.strip():
					collector.take_object(json.loads(line))
			ids.append(collector.build_id)
		self.assertEqual(ids, [valid, valid], "the job.started event of build and report carries args.build_id")

	def test_the_parser_reads_the_real_goldens(self):
		collector = rts.Collector(rts.Limits())
		for event in self.golden_lines("build.json.txt"):
			collector.take_object(event)
		self.assertEqual(collector.terminal["state"], "succeeded")
		collector = rts.Collector(rts.Limits())
		for event in self.golden_lines("report.json.txt"):
			collector.take_object(event)
		self.assertEqual(rts.clean_level(collector.terminal["result"]["level"]), "C3")
		self.assertEqual(rts.clean_level(collector.terminal["result"]["first_failing"]["level"]), "C4")


class Validators(unittest.TestCase):
	def test_game_id_level_code_and_stage_patterns(self):
		self.assertEqual(rts.clean_game_id("SLUS-21672"), "SLUS-21672")
		for bad in ["slus-21672", "SLUS-2167", "SLUS-21672\n", "SLUS-21672 ", 5, None, "C:\\x"]:
			self.assertIsNone(rts.clean_game_id(bad))
		self.assertEqual(rts.clean_level("C0"), "C0")
		for bad in ["C10", "c3", "C3\n", "level", 3]:
			self.assertIsNone(rts.clean_level(bad))
		self.assertEqual(rts.clean_code("RF-ENGINE-004"), "RF-ENGINE-004")
		for bad in ["RF-ENGINE-4", "rf-engine-004", "RF-ENGINE-004\n", "x" * 40]:
			self.assertIsNone(rts.clean_code(bad))
		self.assertEqual(rts.clean_build_stage("check"), "check")
		self.assertEqual(rts.clean_build_stage(3), "check")
		for bad in ["Check", "translate", "../x", 0, 7, True, None]:
			self.assertIsNone(rts.clean_build_stage(bad))
		self.assertEqual(rts.clean_version("reforgeon 0.7.0"), "0.7.0")
		for bad in ["reforgeon 0.7", "other 0.7.0", "reforgeon 0.7.0 extra"]:
			self.assertIsNone(rts.clean_version(bad))
		self.assertIsNone(rts.clean_int(True))
		self.assertIsNone(rts.clean_int(2 ** 40))
		self.assertEqual(rts.clean_int(-1), -1)


if __name__ == "__main__":
	unittest.main()
