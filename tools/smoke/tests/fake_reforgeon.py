"""A fake `reforgeon` program for the tests of run_test_set.py. It prints synthetic JSON only.

The structure of every document comes from the real program:
- job commands print JSON Lines: `job.started`, `job.progress`, `build.stage`, `run.started`,
  `run.exited`, and one terminal `job.finished` (`state`, `duration_ms`, `result`) or
  `job.failed` (`code`, `message`, `exit_code`, `duration_ms`, `detail`). Sources:
  crates/reforgeon-core/src/events.rs and the goldens crates/reforgeon-cli/tests/golden/*.json.txt.

The scenario is a JSON file named by SMOKE_FAKE_SCENARIO: {"commands": {<key>: <behaviour>}},
where <behaviour> is a dict, or a list indexed by the number of earlier calls of that command
(the last one repeats). SMOKE_FAKE_STATE is a directory for the call counters and SMOKE_FAKE_LOG a
file that receives one JSON line with the argument list of every call.

Behaviour keys: mode (ok, fail, raw, sleep, flood, longline), exit, code, message, fields (merged
into the result or the data), lines (raw lines), sleep, pidfile, stage, bytes, grandchild (a file that
receives the pid of a sleeping process started in a process group of its own, like the game),
hold_stdout (that process keeps the program's output pipe open), exit_early (exit 0 right after it).
"""

import json
import os
import subprocess
import sys
import time

KEYS = {"identify", "library-add", "build", "run", "report", "version"}
GAME = "SLUS-21672"
BUILD = "bld-20261128T120000Z-a1b2c3d4"
STAGES = ["disc", "executable", "check", "player", "manifest", "ready"]


def emit(obj):
	sys.stdout.write(json.dumps(obj, sort_keys=True) + "\n")
	sys.stdout.flush()


def common(event, kind, extra=None):
	line = {"event": event, "game_id": None, "job_id": "job-synthetic", "schema_version": 1, "ts": "2026-11-28T12:00:00Z"}
	if kind:
		line["kind"] = kind
	line.update(extra or {})
	return line


def finished(result):
	return {"duration_ms": 5, "event": "job.finished", "game_id": GAME, "job_id": "job-synthetic",
		"result": result, "schema_version": 1, "state": "succeeded", "ts": "2026-11-28T12:00:01Z"}


def failed(code, message, exit_code):
	return {"code": code, "detail": None, "duration_ms": 5, "event": "job.failed", "exit_code": exit_code,
		"game_id": GAME, "job_id": "job-synthetic", "message": message, "schema_version": 1,
		"ts": "2026-11-28T12:00:01Z"}


def command_key(argv):
	rest = []
	skip = False
	for item in argv:
		if skip:
			skip = False
		elif item == "--data-dir":
			skip = True
		elif item in ("--json", "--offline"):
			continue
		else:
			rest.append(item)
	if rest[:1] == ["--version"]:
		return "version"
	if rest[:2] == ["library", "add"]:
		return "library-add"
	return rest[0] if rest and rest[0] in KEYS else "unknown"


def behaviour(key):
	scenario = {}
	path = os.environ.get("SMOKE_FAKE_SCENARIO")
	if path:
		with open(path, encoding="utf-8") as handle:
			scenario = json.load(handle)
	entry = scenario.get("commands", {}).get(key, {})
	if isinstance(entry, list):
		state = os.environ.get("SMOKE_FAKE_STATE")
		count_file = os.path.join(state, key + ".count") if state else None
		index = 0
		if count_file and os.path.exists(count_file):
			with open(count_file, encoding="utf-8") as handle:
				index = int(handle.read() or "0")
		if count_file:
			with open(count_file, "w", encoding="utf-8") as handle:
				handle.write(str(index + 1))
		entry = entry[min(index, len(entry) - 1)] if entry else {}
	return entry


def ok_output(key, fields):
	args = {"build_id": fields.get("started_build_id", BUILD)} if key in ("build", "report", "run") else {}
	emit(common("job.started", key.replace("library-add", "identify"), {"args": args}))
	if key == "identify":
		emit(common("job.progress", None, {"current": 1, "message": "working", "percent": 100.0, "total": 1}))
	if key == "identify":
		result = {"boot_executable": {"name": "SLUS_216.72", "size_bytes": 96}, "disc_version": "1.00",
			"game_id": GAME, "identified_at": "2026-11-28T12:00:00Z",
			"image": {"format": "iso", "sha256": "a" * 64, "size_bytes": 43008}, "media": "cd",
			"region": "NTSC-U", "schema_version": 1, "serial_raw": "SLUS_216.72", "tool_version": "0.7.0",
			"video_mode": "NTSC", "volume_id": "SYNTHETIC"}
	elif key == "library-add":
		result = {"entry": {"compat_level": "C1", "game_id": GAME, "image_format": "iso", "state": "imported",
			"title": None}, "outcome": "added"}
	elif key == "build":
		for number, name in enumerate(STAGES, start=1):
			for status in ("started", "ok"):
				emit(common("build.stage", None, {"duration_ms": None if status == "started" else 3,
					"name": name, "stage": number, "status": status}))
		result = {"build_id": BUILD, "engine": {"kind": "reforgeon-ps2"}, "outcome": "succeeded", "stages": []}
	elif key == "run":
		emit(common("run.started", None, {"build_id": BUILD, "command_id": "scale2-windowed", "pid": 4242}))
		emit(common("run.exited", None, {"build_id": BUILD, "duration_ms": 3, "exit_status": 0, "signal": None}))
		result = {"build_id": BUILD, "duration_ms": 3, "exit_code": 0}
	elif key == "report":
		result = {"first_failing": {"level": "C4", "reason": "no valid evidence record for C4"}, "level": "C3",
			"paths": {"json": "games/x/reports/y.json", "markdown": "games/x/reports/y.md"}}
	else:
		result = {}
	result.update({k: v for k, v in fields.items() if k != "started_build_id"})
	emit(finished(result))


def fail_output(key, spec):
	code = spec.get("code", "RF-ENGINE-004")
	message = spec.get("message", "synthetic failure")
	exit_code = spec.get("exit", 1)
	emit(common("job.started", key, {"args": {}}))
	if key == "build" and spec.get("stage"):
		emit(common("build.stage", None, {"duration_ms": None, "name": spec["stage"], "stage": 3, "status": "started"}))
		emit(common("build.stage", None, {"duration_ms": 1, "name": spec["stage"], "stage": 3, "status": "failed"}))
	emit(failed(code, message, exit_code))
	return exit_code


def start_grandchild(pidfile, seconds, hold_stdout):
	"""Starts a sleeping process the way a game can be started: in a process group of its own,
	so that ending the program's own group does not reach it. Its output is not the program's pipe."""
	options = {"stdin": subprocess.DEVNULL, "stdout": None if hold_stdout else subprocess.DEVNULL,
		"stderr": subprocess.DEVNULL, "close_fds": True}
	if os.name == "nt":
		options["creationflags"] = 0x00000200 | 0x08000000  # CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW
	else:
		options["preexec_fn"] = os.setpgrp
	subprocess.Popen([sys.executable, "-I", "-S", os.path.abspath(__file__), "--sleeper", pidfile, str(seconds)], **options)
	deadline = time.monotonic() + 20
	while not os.path.exists(pidfile) and time.monotonic() < deadline:
		time.sleep(0.02)


def main(argv):
	if argv[:1] == ["--sleeper"]:
		with open(argv[1], "w", encoding="utf-8") as handle:
			handle.write(str(os.getpid()))
		time.sleep(float(argv[2]))
		return 0
	key = command_key(argv)
	log = os.environ.get("SMOKE_FAKE_LOG")
	if log:
		with open(log, "a", encoding="utf-8") as handle:
			handle.write(json.dumps(argv) + "\n")
		# The names of the program's own variables that reached it (the script must have removed them).
		names = sorted(k for k in os.environ if k.upper().startswith(("REFORGEON_", "REFOR" + "GE_")))
		with open(log + ".env", "a", encoding="utf-8") as handle:
			handle.write(json.dumps(names) + "\n")
	spec = behaviour(key)
	if spec.get("pidfile"):
		with open(spec["pidfile"], "w", encoding="utf-8") as handle:
			handle.write(str(os.getpid()))
	if spec.get("grandchild"):
		start_grandchild(spec["grandchild"], spec.get("grandchild_seconds", 120), spec.get("hold_stdout", False))
	if spec.get("exit_early"):
		return 0
	if spec.get("sleep"):
		time.sleep(spec["sleep"])
	mode = spec.get("mode", "ok")
	if mode == "raw":
		for line in spec.get("lines", []):
			sys.stdout.write(line + "\n")
		sys.stdout.flush()
		sys.stderr.write(spec.get("stderr", ""))
		return spec.get("exit", 0)
	if mode == "flood":
		chunk = ("x" * 1023 + "\n").encode("ascii")
		total = spec.get("bytes", 1 << 20)
		written = 0
		try:
			while written < total:
				sys.stdout.buffer.write(chunk)
				written += len(chunk)
			sys.stdout.buffer.flush()
		except (BrokenPipeError, OSError):
			return 1
		return 0
	if mode == "longline":
		sys.stdout.write("{" + '"a":"' + "y" * spec.get("bytes", 1 << 20) + '"}\n')
		sys.stdout.flush()
		return 0
	if mode == "fail":
		return fail_output(key, spec)
	if key == "version":
		sys.stdout.write(spec.get("text", "reforgeon 0.7.0") + "\n")
		return 0
	ok_output(key, spec.get("fields", {}))
	return spec.get("exit", 0)


if __name__ == "__main__":
	sys.exit(main(sys.argv[1:]))
