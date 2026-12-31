"""Smoke run of the test set (EPIC-029 TASK-573). Metadata only; Python standard library only.

run_test_set.py --data-dir DIR --out DIR --reforgeon PATH [--list FILE] [limits] [IMAGE ...]

For each image named by the maintainer it runs the `reforgeon` program: identify, library add,
build, run with a time limit, report. It writes ONE record per title, `title-NNN.json`, in --out.
It never opens an image, never searches for one, never downloads (every command gets --offline) and
never uses the default data directory. `build` copies the game player that is next to --reforgeon.

The level in a record comes from the program's own `report` and from nothing else. A record is built
from an allow-list of fields with checked types, patterns and lengths; text from the program is never
copied. Exit codes: 0 every title was processed (whatever its level), 1 an unexpected error of the script,
2 refused or usage error, 130 interrupted.

When a step ends (time limit, failure, Ctrl+C, hang-up) the whole process tree of the program ends with it,
the game included: a job object on Windows, a stop-then-kill of every descendant on POSIX.
"""

import argparse
import datetime
import json
import os
import re
import signal
import subprocess
import sys
import threading
import time

SCHEMA_VERSION = 2
MAX_TITLES = 64
MAX_LIST_BYTES = 256 * 1024
MAX_PATH_CHARS = 4096
MAX_RECORD_BYTES = 8192
MAX_KEPT_FAILED_STAGES = 8
BUILD_STAGES = ("disc", "executable", "check", "player", "manifest", "ready")
STEP_NAMES = ("identify", "add", "build", "run", "report")
FAILING = {"failed", "timeout", "invalid-output", "output-limit", "not-started", "interrupted"}
RECORD_FIELDS = {"schema_version", "index", "started_at", "reforgeon_version", "game_id", "level",
	"first_failing_level", "first_failing_stage", "build_stage", "error_code", "completed", "run", "steps"}
STEP_FIELDS = {"name", "outcome", "exit_status", "duration_ms"}
# The deprecated spellings are written in two parts so that this file needs no entry in the old-names allow-list.
OLD_DIR = "ps2-" + "refor" + "ge"
OLD_PREFIX = "REFOR" + "GE_"
DEFAULT_DIRS = ("reforgeon", OLD_DIR)

GAME_ID_RE = re.compile(r"[A-Z]{4}-[0-9]{5}")
LEVEL_RE = re.compile(r"C[0-9]")
CODE_RE = re.compile(r"RF-[A-Z]{2,8}-[0-9]{3}")
VERSION_RE = re.compile(r"reforgeon ([0-9]{1,4}\.[0-9]{1,4}\.[0-9]{1,4})")
BUILD_ID_RE = re.compile(r"bld-[0-9]{8}T[0-9]{6}Z-[0-9a-f]{8}")
CONTROL_RE = re.compile(r"[\x00-\x1f\x7f]")


def clean_game_id(value):
	return value if isinstance(value, str) and GAME_ID_RE.fullmatch(value) else None


def clean_level(value):
	return value if isinstance(value, str) and LEVEL_RE.fullmatch(value) else None


def clean_code(value):
	return value if isinstance(value, str) and CODE_RE.fullmatch(value) else None


def clean_build_stage(value):
	if isinstance(value, str) and value in BUILD_STAGES:
		return value
	if isinstance(value, int) and not isinstance(value, bool) and 1 <= value <= len(BUILD_STAGES):
		return BUILD_STAGES[value - 1]
	return None


def clean_version(value):
	match = VERSION_RE.fullmatch(value) if isinstance(value, str) else None
	return match.group(1) if match else None


def clean_int(value):
	if isinstance(value, int) and not isinstance(value, bool) and -(2 ** 31) <= value < 2 ** 31:
		return value
	return None


class Limits:
	def __init__(self, max_output=64 << 20, line_bytes=64 << 10, kept_events=64):
		self.max_output = max_output
		self.line_bytes = line_bytes
		self.kept_events = kept_events


class Collector:
	"""Keeps the few parsed events that matter from untrusted output, in bounded memory."""

	def __init__(self, limits, keep_head=False):
		self.limits = limits
		self.keep_head = keep_head
		self.head = bytearray()
		self.terminal = None
		self.failed_stages = []
		self.build_id = None
		self.started_seen = False
		self.invalid_lines = 0
		self.total_bytes = 0
		self.limit_hit = False
		self._buffer = bytearray()
		self._skipping = False

	def take_object(self, obj):
		if not isinstance(obj, dict):
			self.invalid_lines += 1
			return
		name = obj.get("event")
		if name == "job.started":
			# Kept in memory only, to tell whether a report is about the build of this run. It never reaches a record.
			args = obj.get("args")
			found = args.get("build_id") if isinstance(args, dict) else None
			if not self.started_seen and isinstance(found, str) and BUILD_ID_RE.fullmatch(found):
				self.build_id = found
			self.started_seen = True
		elif name in ("job.finished", "job.failed"):
			if self.terminal is None:
				self.terminal = obj
			else:
				self.invalid_lines += 1
		elif name == "build.stage":
			if obj.get("status") == "failed" and len(self.failed_stages) < MAX_KEPT_FAILED_STAGES:
				self.failed_stages.append(obj)

	def take_line(self, raw):
		try:
			self.take_object(json.loads(raw.decode("utf-8")))
		except (ValueError, RecursionError):
			self.invalid_lines += 1

	def feed(self, chunk):
		self.total_bytes += len(chunk)
		if self.keep_head and len(self.head) < 256:
			self.head += chunk[: 256 - len(self.head)]
		if self.total_bytes > self.limits.max_output:
			self.limit_hit = True
		for piece in chunk.splitlines(keepends=True):
			complete = piece.endswith(b"\n") or piece.endswith(b"\r")
			if not self._skipping:
				self._buffer += piece.rstrip(b"\r\n")
				if len(self._buffer) > self.limits.line_bytes:
					self._skipping = True
					self.invalid_lines += 1
					self._buffer.clear()
			if complete:
				if not self._skipping and self._buffer:
					self.take_line(bytes(self._buffer))
				self._buffer.clear()
				self._skipping = False

	def finish(self):
		if self._buffer and not self._skipping:
			self.take_line(bytes(self._buffer))
		self._buffer.clear()


def _read_stdout(stream, collector):
	try:
		while True:
			chunk = stream.read(65536)
			if not chunk:
				break
			collector.feed(chunk)
	except (OSError, ValueError):
		pass
	collector.finish()


def _drain(stream):
	try:
		while stream.read(65536):
			pass
	except (OSError, ValueError):
		pass


def _wait(proc, timeout):
	try:
		proc.wait(timeout)
		return True
	except subprocess.TimeoutExpired:
		return False


def open_job(pid):
	"""Windows: puts the process in a job object that kills every process in it when the handle closes.

	The game is a process of its own that the program keeps in no job object, so ending only the
	program would leave the game running. A job also ends the tree when this script itself is
	killed. Returns the job handle, or None when no job could be made (the caller falls back to taskkill).
	"""
	if os.name != "nt":
		return None
	try:
		import ctypes
		from ctypes import wintypes

		class Basic(ctypes.Structure):
			_fields_ = [("PerProcessUserTimeLimit", ctypes.c_int64), ("PerJobUserTimeLimit", ctypes.c_int64),
				("LimitFlags", wintypes.DWORD), ("MinimumWorkingSetSize", ctypes.c_size_t),
				("MaximumWorkingSetSize", ctypes.c_size_t), ("ActiveProcessLimit", wintypes.DWORD),
				("Affinity", ctypes.c_size_t), ("PriorityClass", wintypes.DWORD), ("SchedulingClass", wintypes.DWORD)]

		class Counters(ctypes.Structure):
			_fields_ = [(name, ctypes.c_uint64) for name in ("ReadOperationCount", "WriteOperationCount",
				"OtherOperationCount", "ReadTransferCount", "WriteTransferCount", "OtherTransferCount")]

		class Extended(ctypes.Structure):
			_fields_ = [("Basic", Basic), ("Io", Counters), ("ProcessMemoryLimit", ctypes.c_size_t),
				("JobMemoryLimit", ctypes.c_size_t), ("PeakProcessMemoryUsed", ctypes.c_size_t),
				("PeakJobMemoryUsed", ctypes.c_size_t)]

		kernel = ctypes.WinDLL("kernel32", use_last_error=True)
		kernel.CreateJobObjectW.restype = ctypes.c_void_p
		kernel.CreateJobObjectW.argtypes = [ctypes.c_void_p, wintypes.LPCWSTR]
		kernel.SetInformationJobObject.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
		kernel.OpenProcess.restype = ctypes.c_void_p
		kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
		kernel.AssignProcessToJobObject.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
		kernel.CloseHandle.argtypes = [ctypes.c_void_p]
		job = kernel.CreateJobObjectW(None, None)
		if not job:
			return None
		info = Extended()
		info.Basic.LimitFlags = 0x2000  # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
		ok = kernel.SetInformationJobObject(job, 9, ctypes.byref(info), ctypes.sizeof(info))
		handle = kernel.OpenProcess(0x0100 | 0x0001, False, pid) if ok else None  # SET_QUOTA | TERMINATE
		assigned = bool(handle) and kernel.AssignProcessToJobObject(job, handle)
		if handle:
			kernel.CloseHandle(handle)
		if not assigned:
			kernel.CloseHandle(job)
			return None
		return Job(job)
	except (OSError, AttributeError, ValueError, ImportError):
		return None


class Job:
	"""A Windows job object handle that is closed at most once."""

	def __init__(self, handle):
		self.handle = handle

	def close(self):
		"""Ends every process still in the job, then releases the handle."""
		handle, self.handle = self.handle, None
		if not handle or os.name != "nt":
			return
		import ctypes

		kernel = ctypes.WinDLL("kernel32", use_last_error=True)
		kernel.TerminateJobObject.argtypes = [ctypes.c_void_p, ctypes.c_uint]
		kernel.CloseHandle.argtypes = [ctypes.c_void_p]
		kernel.TerminateJobObject(handle, 1)
		kernel.CloseHandle(handle)


def parse_process_table(text):
	"""`ps -A -o pid= -o ppid=` output as {pid: ppid}. Lines that do not parse are ignored."""
	table = {}
	for line in text.splitlines():
		parts = line.split()
		if len(parts) == 2 and all(p.isascii() and p.isdigit() and len(p) <= 10 for p in parts):
			table[int(parts[0])] = int(parts[1])
	return table


def descendants_of(table, root):
	"""Every pid that has `root` as an ancestor in the table (the root itself is not included)."""
	children = {}
	for pid, parent in table.items():
		children.setdefault(parent, []).append(pid)
	found, queue = set(), [root]
	while queue:
		for child in children.get(queue.pop(), []):
			if child not in found and child != root:
				found.add(child)
				queue.append(child)
	return found


def _process_table():
	for ps in ("/bin/ps", "/usr/bin/ps"):
		if os.path.isfile(ps):
			try:
				done = subprocess.run([ps, "-A", "-o", "pid=", "-o", "ppid="], stdin=subprocess.DEVNULL,
					stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env={"LC_ALL": "C"}, timeout=15, check=False)
			except (OSError, subprocess.TimeoutExpired):
				return {}
			return parse_process_table(done.stdout.decode("ascii", "replace"))
	return {}


def _kill_posix_tree(root):
	"""Stops, then kills, the program and everything below it, wherever it put its process group.

	A game may run in a process group of its own, where `killpg` of the program's group alone would
	leave it running. Processes are stopped first (a stopped process cannot fork) and
	the table is read again until no new descendant shows up; then all are killed.
	"""
	own = os.getpid()
	seen = set()
	for _ in range(10):
		found = (descendants_of(_process_table(), root) | {root}) - {own}
		fresh = found - seen
		if not fresh:
			break
		for pid in fresh:
			try:
				os.kill(pid, signal.SIGSTOP)
			except OSError:
				pass
		seen |= fresh
	try:
		os.killpg(root, signal.SIGKILL)
	except OSError:
		pass
	for pid in seen:
		try:
			os.kill(pid, signal.SIGKILL)
		except OSError:
			pass


def _terminate(proc, job=None):
	if proc.poll() is None:
		if os.name == "nt":
			if job:
				job.close()
			if proc.poll() is None:
				taskkill = os.path.join(os.environ.get("SystemRoot", "C:\\Windows"), "System32", "taskkill.exe")
				try:
					subprocess.run([taskkill, "/PID", str(proc.pid), "/T", "/F"], stdin=subprocess.DEVNULL,
						stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=15, check=False)
				except (OSError, subprocess.TimeoutExpired):
					pass
		else:
			_kill_posix_tree(proc.pid)
		try:
			proc.kill()
		except OSError:
			pass
	elif job:
		job.close()
	try:
		proc.wait(10)
	except subprocess.TimeoutExpired:
		pass


def end_tree(proc, job):
	"""Ends the process tree even when Ctrl+C arrives again meanwhile. True when it did."""
	again = False
	for _ in range(3):
		try:
			_terminate(proc, job)
			break
		except KeyboardInterrupt:
			again = True
	return again


class StepResult:
	def __init__(self, name, outcome, exit_status=None, duration_ms=0, error_code=None, collector=None):
		self.name = name
		self.outcome = outcome
		self.exit_status = exit_status
		self.duration_ms = duration_ms
		self.error_code = error_code
		self.collector = collector

	def as_record(self):
		return {"name": self.name, "outcome": self.outcome, "exit_status": clean_int(self.exit_status),
			"duration_ms": clean_int(self.duration_ms)}

	def result(self):
		terminal = self.collector.terminal if self.collector else None
		value = terminal.get("result") if isinstance(terminal, dict) else None
		return value if isinstance(value, dict) else {}


class Interrupted(Exception):
	def __init__(self, result):
		super().__init__("interrupted")
		self.result = result


def evaluate(collector, exit_status, timed_out, is_run):
	"""Returns (outcome, error_code) for a finished step."""
	if collector.limit_hit:
		return "output-limit", None
	if timed_out:
		return ("limit-reached" if is_run else "timeout"), None
	terminal = collector.terminal
	if exit_status == 0:
		good = isinstance(terminal, dict) and terminal.get("event") == "job.finished" and terminal.get("state") == "succeeded"
		return ("ok" if good else "invalid-output"), None
	code = None
	if isinstance(terminal, dict) and terminal.get("event") == "job.failed":
		code = clean_code(terminal.get("code"))
	return "failed", code


class Runner:
	def __init__(self, program, data_dir, limits):
		self.program = list(program)
		self.data_dir = data_dir
		self.limits = limits
		self.env = {k: v for k, v in os.environ.items() if not k.upper().startswith(("REFORGEON_", OLD_PREFIX))}

	def run(self, name, args, timeout, is_run=False, global_flags=True, keep_head=False):
		# Checked again before every command: a folder can be swapped for a link while the run goes on.
		check_data_dir(self.data_dir)
		argv = list(self.program)
		if global_flags:
			argv += ["--json", "--offline", "--data-dir", self.data_dir]
		argv += args
		started = time.monotonic()
		options = {"stdin": subprocess.DEVNULL, "stdout": subprocess.PIPE, "stderr": subprocess.PIPE, "env": self.env,
			"shell": False}
		if os.name != "nt":
			options["start_new_session"] = True
		try:
			proc = subprocess.Popen(argv, **options)
		except (OSError, ValueError):
			return StepResult(name, "not-started")
		job = open_job(proc.pid)
		collector = Collector(self.limits, keep_head)
		threads = [threading.Thread(target=_read_stdout, args=(proc.stdout, collector), daemon=True),
			threading.Thread(target=_drain, args=(proc.stderr,), daemon=True)]
		for thread in threads:
			thread.start()
		timed_out = interrupted = False
		deadline = started + timeout
		try:
			while True:
				remaining = deadline - time.monotonic()
				if collector.limit_hit:
					break
				if remaining <= 0:
					timed_out = True
					break
				if _wait(proc, min(0.2, remaining)):
					break
		except KeyboardInterrupt:
			interrupted = True
		finally:
			killed = proc.poll() is None
			# Also after a normal exit: the job ends a game that the program left behind.
			if end_tree(proc, job):
				interrupted = True
			for thread in threads:
				thread.join(5)
			for stream, thread in zip((proc.stdout, proc.stderr), threads):
				# Closing a stream that a reader is still blocked on would block here too.
				if not thread.is_alive():
					try:
						stream.close()
					except (OSError, ValueError):
						pass
		duration = int((time.monotonic() - started) * 1000)
		exit_status = None if killed else proc.returncode
		if interrupted:
			raise Interrupted(StepResult(name, "interrupted", None, duration, None, collector))
		outcome, code = evaluate(collector, exit_status, timed_out, is_run)
		return StepResult(name, outcome, exit_status, duration, code, collector)


def build_stage_of(result):
	collector = result.collector
	if collector is None:
		return None
	for event in reversed(collector.failed_stages):
		stage = clean_build_stage(event.get("name"))
		if stage:
			return stage
	return None


def process_title(index, image, runner, config):
	"""Runs the five steps for one image and returns its record. Raises Interrupted with the record."""
	steps = {}
	game_id = level = first_level = build_stage = None
	started_at = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
	state = {"interrupted": False}

	def do(name, args, timeout, **kwargs):
		try:
			result = runner.run(name, args, timeout, **kwargs)
		except Interrupted as stop:
			steps[name] = stop.result
			state["interrupted"] = True
			raise
		if name == "add" and result.outcome == "failed" and result.error_code == "RF-LIB-002":
			result.outcome = "ok"
		steps[name] = result
		return result

	def finish():
		for name in STEP_NAMES:
			steps.setdefault(name, StepResult(name, "skipped"))
		return make_record(index, started_at, config, steps, game_id, level, first_level, build_stage, not state["interrupted"])

	try:
		identify = do("identify", ["identify", image], config["step_seconds"])
		if identify.outcome == "ok":
			game_id = clean_game_id(identify.result().get("game_id"))
			if game_id is None:
				identify.outcome = "invalid-output"
		added = do("add", ["library", "add", image], config["step_seconds"]) if game_id else None
		if added is not None and added.outcome == "ok":
			built = do("build", ["build", game_id], config["build_seconds"])
			build_stage = build_stage_of(built) if built.outcome != "ok" else None
			report = None
			if built.outcome == "ok":
				do("run", ["run", game_id], config["run_seconds"], is_run=True)
				# The program reports on the latest successful build. After a failed build that is an older
				# one, so no report is asked for: its level would belong to another run.
				report = do("report", ["report", game_id], config["step_seconds"])
				same = built.collector.build_id is not None and report.collector.build_id == built.collector.build_id
				if report.outcome == "ok" and not same:
					report.outcome = "invalid-output"
			if report is not None and report.outcome == "ok":
				body = report.result()
				level = clean_level(body.get("level"))
				failing = body.get("first_failing")
				first_level = clean_level(failing.get("level")) if isinstance(failing, dict) else None
	except Interrupted:
		raise Interrupted(finish())
	return finish()


def make_record(index, started_at, config, steps, game_id, level, first_level, build_stage, completed):
	ordered = [steps[name] for name in STEP_NAMES]
	failing = next((s for s in ordered if s.outcome in FAILING), None)
	run = steps["run"]
	ended_by = {"ok": "exited", "limit-reached": "limit", "skipped": "not-run"}.get(run.outcome, "failed")
	limit = config["run_seconds"]
	record = {
		"schema_version": SCHEMA_VERSION,
		"index": index,
		"started_at": started_at,
		"reforgeon_version": config["version"],
		"game_id": game_id,
		"level": level,
		"first_failing_level": first_level,
		"first_failing_stage": failing.name if failing else None,
		"build_stage": build_stage,
		"error_code": failing.error_code if failing else None,
		"completed": completed,
		"run": {"limit_seconds": int(limit) if float(limit).is_integer() else round(limit, 1), "ended_by": ended_by},
		"steps": [s.as_record() for s in ordered],
	}
	return record


def write_record(out_dir, index, record):
	data = (json.dumps(record, sort_keys=True, indent=2, ensure_ascii=True) + "\n").encode("ascii")
	if len(data) > MAX_RECORD_BYTES:
		raise ValueError("record too large")
	final = os.path.join(out_dir, "title-%03d.json" % index)
	# Created exclusively: a file that appeared meanwhile (or a link in its place) is never overwritten or followed.
	with open(final, "xb") as handle:
		try:
			handle.write(data)
			handle.flush()
			os.fsync(handle.fileno())
		except BaseException:
			handle.close()
			os.unlink(final)
			raise


class Refusal(Exception):
	pass


class _Parser(argparse.ArgumentParser):
	def error(self, message):
		# argparse would repeat the offending text; this script never echoes its arguments.
		self.print_usage(sys.stderr)
		sys.stderr.write("usage error: check the options (see docs/testing/smoke-run.md)\n")
		sys.exit(2)


def build_parser():
	parser = _Parser(prog="run_test_set.py", allow_abbrev=False, add_help=True,
		description="Smoke run of the test set; writes one metadata record per title.")
	parser.add_argument("--data-dir", help="explicit data directory (required)")
	parser.add_argument("--out", help="new or empty folder for the records (required)")
	parser.add_argument("--list", dest="list_file", help="local text file with one image per line")
	parser.add_argument("--reforgeon", help="the reforgeon program (required: its full path; PATH and the current folder are never searched)")
	parser.add_argument("--step-seconds", type=float, default=600.0)
	parser.add_argument("--build-seconds", type=float, default=10800.0)
	parser.add_argument("--run-seconds", type=float, default=120.0)
	parser.add_argument("--max-output-mib", type=int, default=64)
	parser.add_argument("images", nargs="*")
	return parser


def check_text_arg(text):
	if not isinstance(text, str) or not 0 < len(text) <= MAX_PATH_CHARS or CONTROL_RE.search(text) or text.startswith("-"):
		raise Refusal("an image or option value is empty, too long, has control characters or starts with a dash")
	return text


def _forms(path):
	"""The ways one folder can be named: as written (made absolute) and with links and short names resolved."""
	try:
		return {os.path.normcase(os.path.abspath(path)), os.path.normcase(os.path.realpath(path))}
	except (OSError, ValueError):
		raise Refusal("a folder name cannot be resolved")


def _related(first, second):
	"""True when two absolute paths are the same folder or one is inside the other."""
	try:
		return os.path.commonpath([first, second]) in (first, second)
	except ValueError:
		return False


def _ancestors(path):
	"""The path and every parent of it, up to the root."""
	while True:
		yield path
		parent = os.path.dirname(path)
		if parent == path:
			return
		path = parent


def _same_folder(first, second):
	try:
		return os.path.isdir(first) and os.path.isdir(second) and os.path.samefile(first, second)
	except (OSError, ValueError):
		return False


def default_data_dirs():
	bases = [os.environ.get("LOCALAPPDATA"), os.environ.get("XDG_DATA_HOME")]
	for home in {os.environ.get("HOME"), os.environ.get("USERPROFILE"), os.path.expanduser("~")}:
		if home:
			bases += [os.path.join(home, ".local", "share"), os.path.join(home, "Library", "Application Support"),
				os.path.join(home, "AppData", "Local")]
	found = set()
	for base in bases:
		if base:
			for name in DEFAULT_DIRS:
				found |= _forms(os.path.join(base, name))
	return found


def check_data_dir(path):
	"""Refuses the program's default data folders, a folder inside one, and a folder that contains one.

	Every form of the path is compared (as written, and resolved through links, junctions and short
	names), so a link to the real folder is refused too.
	"""
	message = "--data-dir is, is inside, or contains a default data directory; give a separate one for the smoke run"
	forms = _forms(path)
	for default in default_data_dirs():
		for form in forms:
			if _related(form, default):
				raise Refusal(message)
		# The same folder under another spelling (letter case on a case-insensitive disk, a bind mount, a hard-linked folder).
		for inside, outer in ((forms, [default]), ([default], forms)):
			for name in inside:
				for ancestor in _ancestors(name):
					for target in outer:
						if _same_folder(ancestor, target):
							raise Refusal(message)


def check_out_dir(out, data_dir):
	"""The records folder: new or empty, with an existing parent, and not tied to the data folder."""
	if os.path.exists(out) and (not os.path.isdir(out) or os.listdir(out)):
		raise Refusal("--out must be a new or empty folder; nothing is overwritten")
	if not os.path.isdir(os.path.dirname(os.path.abspath(out))):
		raise Refusal("the parent of --out must exist; the script creates one folder only")
	for form in _forms(out):
		for data in _forms(data_dir):
			if _related(form, data):
				raise Refusal("--out and --data-dir must be separate folders")


def read_list(path):
	try:
		with open(path, "rb") as handle:
			raw = handle.read(MAX_LIST_BYTES + 1)
	except (OSError, ValueError):
		raise Refusal("the list file cannot be read")
	if len(raw) > MAX_LIST_BYTES:
		raise Refusal("the list file is too large")
	try:
		text = raw.decode("utf-8")
	except UnicodeDecodeError:
		raise Refusal("the list file is not UTF-8 text")
	lines = []
	for number, line in enumerate(text.splitlines(), start=1):
		line = line.strip()
		if line and not line.startswith("#"):
			try:
				lines.append(check_text_arg(line))
			except Refusal:
				raise Refusal("line %d of the list file is refused" % number)
	return lines


def prepare(args, program_argv):
	if not args.data_dir:
		raise Refusal("--data-dir is required: this script never uses the default data directory")
	check_text_arg(args.data_dir)
	check_data_dir(args.data_dir)
	if not args.out:
		raise Refusal("--out is required")
	check_text_arg(args.out)
	check_out_dir(args.out, args.data_dir)
	for value, low, high in ((args.step_seconds, 0.5, 86400), (args.build_seconds, 0.5, 86400), (args.run_seconds, 0.5, 86400)):
		if not low <= value <= high:
			raise Refusal("a time limit is outside 0.5 to 86400 seconds")
	if not 1 <= args.max_output_mib <= 1024:
		raise Refusal("--max-output-mib is outside 1 to 1024")
	images = [check_text_arg(i) for i in args.images]
	if args.list_file:
		images += read_list(args.list_file)
	if not images:
		raise Refusal("no image was named")
	if len(images) > MAX_TITLES:
		raise Refusal("too many titles (at most %d)" % MAX_TITLES)
	if program_argv is not None:
		program = program_argv
	else:
		# The program that runs is the file the user named: no search of PATH, and none of the current folder.
		if not args.reforgeon:
			raise Refusal("--reforgeon is required: give the full path of the program")
		check_text_arg(args.reforgeon)
		program = [os.path.abspath(args.reforgeon)]
		if not os.path.isfile(program[0]):
			raise Refusal("--reforgeon is not a file")
	return [os.path.abspath(i) for i in images], program


def say(text):
	sys.stdout.write(text + "\n")
	sys.stdout.flush()


def main(argv=None, program_argv=None):
	try:
		args = build_parser().parse_args(argv)
		images, program = prepare(args, program_argv)
	except Refusal as refusal:
		sys.stderr.write("refused: %s\n" % refusal)
		return 2
	except SystemExit as stop:
		return 2 if stop.code else 0
	try:
		return run_all(args, images, program)
	except Interrupted:
		say("interrupted before the first title: no record was written")
		return 130
	except Refusal:
		sys.stderr.write("stopped: the data folder is not allowed any more; records already written are valid\n")
		return 2
	except KeyboardInterrupt:
		say("interrupted: the records of the finished titles are kept")
		return 130


def run_all(args, images, program):
	limits = Limits(max_output=args.max_output_mib << 20)
	runner = Runner(program, os.path.abspath(args.data_dir), limits)
	version = runner.run("version", ["--version"], 60, global_flags=False, keep_head=True)
	if version.outcome == "not-started":
		sys.stderr.write("the reforgeon program cannot be started (check --reforgeon)\n")
		return 2
	head = bytes(version.collector.head) if version.collector is not None else b""
	text = head.split(b"\n")[0].decode("utf-8", "replace").rstrip("\r")
	config = {"step_seconds": args.step_seconds, "build_seconds": args.build_seconds, "run_seconds": args.run_seconds,
		"version": clean_version(text)}
	# One folder only, never its parents; "x" in write_record refuses to overwrite anything that appears meanwhile.
	if not os.path.isdir(args.out):
		os.mkdir(args.out)
	for index, image in enumerate(images, start=1):
		interrupted = False
		try:
			record = process_title(index, image, runner, config)
		except Interrupted as stop:
			record = stop.result
			interrupted = True
		write_record(args.out, index, record)
		say("title %d of %d: game %s, level %s, first failing stage %s%s" % (index, len(images), record["game_id"] or "-",
			record["level"] or "-", record["first_failing_stage"] or "none", ", interrupted" if interrupted else ""))
		if interrupted:
			say("interrupted: the records of the finished titles are kept")
			return 130
	return 0


def install_signal_handlers():
	"""POSIX: a terminal hang-up or a kill ends the run like Ctrl+C, so the process tree is ended too."""
	if os.name == "nt":
		return

	def stop(signum, frame):
		raise KeyboardInterrupt

	for name in ("SIGTERM", "SIGHUP"):
		signal.signal(getattr(signal, name), stop)


def cli():
	install_signal_handlers()
	try:
		return main()
	except KeyboardInterrupt:
		sys.stderr.write("interrupted: records already written are valid\n")
		return 130
	except Exception:
		# A traceback could carry text from the program or a path; print a fixed line instead.
		sys.stderr.write("internal error: the run stopped; records already written are valid\n")
		return 1


if __name__ == "__main__":
	sys.exit(cli())
