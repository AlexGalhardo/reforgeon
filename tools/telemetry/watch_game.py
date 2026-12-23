"""Supervised game launcher with crash capture, automatic GPU backend fallback, and GitHub Issues sync.

Usage:
  python -I tools/telemetry/watch_game.py --title "The Simpsons: Hit & Run" --exe <path> --cwd <dir> -- <game args...>

Behaviour:
- Launches the native game executable with the configured GPU backend (default: vulkan) and waits.
- If the process exits with a non-zero code (native crash / access violation / GPU fault):
  1. Collects the exit code (hex NTSTATUS), tail of stderr, and tail of the latest `logs/ps2run_*.log`.
  2. Appends a structured CRITICAL RuntimeIssue to `development/runtime-issues/issues.jsonl` and
     refreshes `development/runtime-issues/LATEST_ISSUES.md`.
  3. Runs `tools/telemetry/sync_github_issues.py --sync` (offline-safe, deduplicated, metadata-only).
  4. If the crash happened quickly on Vulkan (< 20 s) or mentions GPU/Vulkan/surface, automatically
     retries once using the DX12 fallback (`PS2_GPU_BACKEND=dx12`).
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import platform
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
REPO_ROOT = HERE.parent.parent
ISSUES_DIR = REPO_ROOT / "development" / "runtime-issues"
ISSUES_JSONL = ISSUES_DIR / "issues.jsonl"
LATEST_MD = ISSUES_DIR / "LATEST_ISSUES.md"

sys.path.insert(0, str(HERE))
import sync_github_issues as sgi  # noqa: E402


def latest_game_log_tail(game_dir: pathlib.Path, max_lines: int = 20) -> str:
	logs_dir = game_dir / "logs"
	if not logs_dir.is_dir():
		return ""
	logs = sorted(logs_dir.glob("*.log"), key=lambda p: p.stat().st_mtime, reverse=True)
	if not logs:
		return ""
	try:
		lines = logs[0].read_text(encoding="utf-8", errors="replace").splitlines()
		return "\n".join(lines[-max_lines:])
	except OSError:
		return ""


def rewrite_latest_md() -> None:
	records = sgi.load_jsonl(ISSUES_JSONL)
	open_items = [r for r in records if r.get("status", "open") == "open"]
	order = {"CRITICAL": 0, "HIGH": 1, "MEDIUM": 2}
	open_items.sort(
		key=lambda r: (order.get(str(r.get("severity", "HIGH")).upper(), 9), -int(r.get("timestamp_unix_secs") or 0))
	)
	lines = [
		"# Runtime Issues Triage (Local Only)",
		"",
		f"Open issues: **{len(open_items)}** (total recorded: {len(records)})",
		"",
	]
	if not open_items:
		lines.append("No open runtime crashes or performance issues.")
	else:
		lines.append("| Severity | Category | Game | Summary | Metrics | Details |")
		lines.append("| --- | --- | --- | --- | --- | --- |")
		for item in open_items[:50]:
			exit_c = item.get("exit_code")
			metrics = f"exit={exit_c} (0x{(exit_c & 0xFFFFFFFF):08X})" if isinstance(exit_c, int) else "-"
			det = sgi.scrub_host_paths(str(item.get("details", ""))).replace("\n", " | ").replace("|", "/")[:220]
			lines.append(
				f"| {item.get('severity', 'CRITICAL')} | {str(item.get('category', 'crash')).upper()} | "
				f"{item.get('game_title', 'unknown')} | {sgi.scrub_host_paths(str(item.get('summary', '')))} | "
				f"{metrics} | {det} |"
			)
	ISSUES_DIR.mkdir(parents=True, exist_ok=True)
	LATEST_MD.write_text("\n".join(lines) + "\n", encoding="utf-8")


def record_crash(title: str, exit_code: int, backend: str, elapsed_s: float, stderr_text: str, log_tail: str) -> None:
	ISSUES_DIR.mkdir(parents=True, exist_ok=True)
	combined = "\n".join(part for part in (stderr_text.strip(), log_tail.strip()) if part)
	issue = {
		"timestamp_unix_secs": int(time.time()),
		"severity": "CRITICAL",
		"category": "crash",
		"game_title": title,
		"summary": f"Game crashed on {backend} backend (exit 0x{(exit_code & 0xFFFFFFFF):08X} after {elapsed_s:.1f}s)",
		"details": sgi.scrub_host_paths(combined[-1500:] if combined else f"Abnormal process termination (exit={exit_code})"),
		"fps": None,
		"frame_ms": None,
		"pc": None,
		"steps": None,
		"exit_code": exit_code,
		"status": "open",
		"os": platform.system().lower(),
		"arch": platform.machine().lower(),
	}
	issue["fingerprint"] = sgi.compute_fingerprint(issue)
	with open(ISSUES_JSONL, "a", encoding="utf-8") as fh:
		fh.write(json.dumps(issue, ensure_ascii=False) + "\n")
	rewrite_latest_md()
	sgi.sync_issues(ISSUES_JSONL, sgi.DEFAULT_REPO)


def run_once(exe: pathlib.Path, cwd: pathlib.Path, game_args: list[str], title: str, backend: str, scale: str) -> tuple[int, float, str]:
	env = os.environ.copy()
	env["PS2_GPU_BACKEND"] = backend
	env["PS2_SCALE"] = scale
	env["PS2_WINDOW_TITLE"] = title
	env["REFORGEON_ISSUES_DIR"] = str(ISSUES_DIR)
	started = time.monotonic()
	proc = subprocess.Popen(
		[str(exe), *game_args],
		cwd=str(cwd),
		env=env,
		stderr=subprocess.PIPE,
		text=True,
		encoding="utf-8",
		errors="replace",
	)
	_, stderr_text = proc.communicate()
	return proc.returncode, time.monotonic() - started, stderr_text or ""


def main(argv: list[str] | None = None) -> int:
	parser = argparse.ArgumentParser(description="Supervise native game execution with crash telemetry and backend fallback.")
	parser.add_argument("--title", required=True)
	parser.add_argument("--exe", required=True, type=pathlib.Path)
	parser.add_argument("--cwd", required=True, type=pathlib.Path)
	parser.add_argument("--backend", default="vulkan")
	parser.add_argument("--scale", default="1")
	parser.add_argument("game_args", nargs=argparse.REMAINDER)
	args = parser.parse_args(argv)

	game_args = list(args.game_args)
	if game_args and game_args[0] == "--":
		game_args = game_args[1:]

	code, elapsed, stderr_text = run_once(args.exe, args.cwd, game_args, args.title, args.backend, args.scale)
	if code == 0:
		return 0

	log_tail = latest_game_log_tail(args.cwd)
	record_crash(args.title, code, args.backend, elapsed, stderr_text, log_tail)

	# Automatic DX12 fallback if Vulkan failed early or reported a graphics/surface fault
	gpu_hint = any(k in (stderr_text + "\n" + log_tail).lower() for k in ("vulkan", "wgpu", "surface", "device lost", "swapchain"))
	if args.backend.lower() == "vulkan" and (elapsed < 20.0 or gpu_hint):
		code2, elapsed2, stderr2 = run_once(args.exe, args.cwd, game_args, args.title, "dx12", args.scale)
		if code2 != 0:
			record_crash(args.title, code2, "dx12", elapsed2, stderr2, latest_game_log_tail(args.cwd))
		return code2
	return code


if __name__ == "__main__":
	sys.exit(main())
