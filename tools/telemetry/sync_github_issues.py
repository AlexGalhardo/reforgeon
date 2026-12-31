"""Sync local REFORGEON runtime telemetry issues to GitHub Issues (offline-safe, deduplicated).

Usage:
  python -I tools/telemetry/sync_github_issues.py --sync [--repo AlexGalhardo/reforgeon] [--dry-run]
  python -I tools/telemetry/sync_github_issues.py --list-open [--repo AlexGalhardo/reforgeon]
  python -I tools/telemetry/sync_github_issues.py --close-resolved [--repo AlexGalhardo/reforgeon]

Privacy & Safety (AGENTS.md / .agents/rules/game-data.md):
- Never uploads disc images, BIOS, keys, local user paths, or proprietary game files.
- Scrubs absolute host paths (`C:\\Users\\...`, `/home/...`) from summaries and details before
  formatting GitHub Issue bodies.
- Deduplicates by deterministic SHA-256 fingerprint (`category | normalized_summary | pc | exit_code`)
  so repeated gameplay runs append a concise occurrence comment instead of opening duplicate issues.
- Fails soft (exit 0 with status message) when offline or when `gh` is not authenticated so local
  issues stay safely queued in `development/runtime-issues/issues.jsonl` until online.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import platform
import re
import socket
import subprocess
import sys
import tomllib
from datetime import datetime, timezone

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
DEFAULT_ISSUES_FILE = REPO_ROOT / "development" / "runtime-issues" / "issues.jsonl"
DEFAULT_REPO = "AlexGalhardo/reforgeon"
FINGERPRINT_TAG_RE = re.compile(r"<!--\s*reforgeon-fingerprint:([0-9a-f]{16})\s*-->")
WIN_PATH_RE = re.compile(r"[A-Za-z]:\\(?:[^\\/:*?\"<>|\r\n]+\\)*[^\\/:*?\"<>|\r\n]*")
UNIX_HOME_RE = re.compile(r"/(?:Users|home)/[^\s'\"]+")


def workspace_version(root: pathlib.Path = REPO_ROOT) -> str:
	cargo = root / "Cargo.toml"
	if not cargo.is_file():
		return "unknown"
	try:
		data = tomllib.loads(cargo.read_text(encoding="utf-8"))
		return str(data.get("workspace", {}).get("package", {}).get("version", "unknown"))
	except (OSError, tomllib.TOMLDecodeError):
		return "unknown"


def scrub_host_paths(text: str) -> str:
	"""Replaces local filesystem paths with neutral placeholders before publishing to GitHub."""
	cleaned = WIN_PATH_RE.sub("<host-path>", text)
	cleaned = UNIX_HOME_RE.sub("<host-path>", cleaned)
	return cleaned.strip()


def compute_fingerprint(issue: dict) -> str:
	"""Deterministic 16-hex fingerprint used to deduplicate identical runtime defects."""
	existing = issue.get("fingerprint")
	if isinstance(existing, str) and re.fullmatch(r"[0-9a-f]{16}", existing):
		return existing
	category = str(issue.get("category", "unknown")).lower()
	summary = re.sub(r"[0-9]+(?:\.[0-9]+)?", "#", scrub_host_paths(str(issue.get("summary", ""))))
	pc = issue.get("pc")
	if category in ("perf_drop", "frame_spike"):
		pc_hex = "perf"
	else:
		pc_hex = f"0x{pc:08X}" if isinstance(pc, int) else "none"
	exit_code = issue.get("exit_code")
	raw = f"{category}|{summary}|{pc_hex}|{exit_code}"
	return hashlib.sha256(raw.encode("utf-8")).hexdigest()[:16]


def labels_for_issue(issue: dict) -> list[str]:
	category = str(issue.get("category", "")).lower()
	severity = str(issue.get("severity", "")).upper()
	labels = ["runtime-issue"]
	if category in ("crash", "panic", "exit_nonzero", "load_error"):
		labels.append("bug")
		labels.append("crash")
	elif category in ("perf_drop", "frame_spike"):
		labels.append("performance")
	if severity == "CRITICAL":
		labels.append("priority:critical")
	elif severity == "HIGH":
		labels.append("priority:high")
	return labels


def format_issue_title(issue: dict) -> str:
	category = str(issue.get("category", "runtime")).upper()
	summary = scrub_host_paths(str(issue.get("summary", "Runtime issue")))
	title = f"[runtime][{category}] {summary}"
	return title[:120]


def format_issue_body(issue: dict, fingerprint: str, version: str) -> str:
	ts = issue.get("timestamp_unix_secs")
	if isinstance(ts, int) and ts > 0:
		ts_iso = datetime.fromtimestamp(ts, tz=timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
	else:
		ts_iso = "unknown"

	category = str(issue.get("category", "unknown")).upper()
	severity = str(issue.get("severity", "HIGH")).upper()
	game = scrub_host_paths(str(issue.get("game_title", "unknown")))
	summary = scrub_host_paths(str(issue.get("summary", "")))
	details = scrub_host_paths(str(issue.get("details", "")))
	fps = f"{issue['fps']:.2f} FPS" if isinstance(issue.get("fps"), (int, float)) else "n/a"
	frame_ms = f"{issue['frame_ms']:.2f} ms" if isinstance(issue.get("frame_ms"), (int, float)) else "n/a"
	pc = f"`0x{issue['pc']:08X}`" if isinstance(issue.get("pc"), int) else "n/a"
	steps = f"{issue['steps']:,}" if isinstance(issue.get("steps"), int) else "n/a"
	exit_code = issue.get("exit_code")
	exit_str = f"`{exit_code}` (`0x{(exit_code & 0xFFFFFFFF):08X}`)" if isinstance(exit_code, int) else "n/a"
	host_os = str(issue.get("os") or platform.system())
	host_arch = str(issue.get("arch") or platform.machine())

	return "\n".join(
		[
			f"<!-- reforgeon-fingerprint:{fingerprint} -->",
			"## Runtime Telemetry Report (Auto-Captured)",
			"",
			"Metadata-only runtime diagnostic captured during local gameplay testing (no disc data, BIOS, or host paths included).",
			"",
			"### Classification",
			"",
			"| Field | Value |",
			"| --- | --- |",
			f"| Severity | **{severity}** |",
			f"| Category | `{category}` |",
			f"| Fingerprint | `{fingerprint}` |",
			f"| Title (user label) | {game} |",
			f"| REFORGEON Version | `{version}` |",
			f"| Host Environment | `{host_os}` / `{host_arch}` |",
			f"| Captured At (UTC) | `{ts_iso}` |",
			"",
			"### Technical Telemetry",
			"",
			"| Metric | Observed Value |",
			"| --- | --- |",
			f"| Guest PC | {pc} |",
			f"| R5900 Steps Executed | {steps} |",
			f"| Measured FPS | {fps} |",
			f"| Frame Time | {frame_ms} |",
			f"| Process Exit Code | {exit_str} |",
			"",
			"### Summary",
			"",
			summary,
			"",
			"### Diagnostic Details",
			"",
			"```text",
			details,
			"```",
			"",
			"### Agent Triage Checklist",
			"",
			"- [ ] Reproduce defect or write a failing regression test in the responsible crate (`reforgeon-ps2`, `reforgeon-input`, `reforgeon-core`, or `reforgeon-app`)",
			"- [ ] Apply idiomatic fix following `.agents/workflows/rust-session.md` (`rust-best-practices` + `rust-review`)",
			"- [ ] Pass `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`",
			"- [ ] Re-verify live gameplay produces zero recurrence in `development/runtime-issues/LATEST_ISSUES.md`",
			"",
		]
	)


def format_occurrence_comment(issue: dict, version: str) -> str:
	fps = f"{issue['fps']:.2f} FPS" if isinstance(issue.get("fps"), (int, float)) else "n/a"
	frame_ms = f"{issue['frame_ms']:.2f} ms" if isinstance(issue.get("frame_ms"), (int, float)) else "n/a"
	pc = f"`0x{issue['pc']:08X}`" if isinstance(issue.get("pc"), int) else "n/a"
	details = scrub_host_paths(str(issue.get("details", "")))
	return (
		f"### Additional Gameplay Occurrence (`v{version}`)\n\n"
		f"- **Guest PC:** {pc} | **FPS:** {fps} | **Frame Time:** {frame_ms}\n"
		f"- **Details:** `{details}`\n"
	)


def has_internet(host: str = "api.github.com", port: int = 443, timeout: float = 3.0) -> bool:
	try:
		with socket.create_connection((host, port), timeout=timeout):
			return True
	except OSError:
		return False


def run_gh(args: list[str], run=subprocess.run) -> tuple[int, str, str]:
	res = run(
		["gh", *args],
		capture_output=True,
		text=True,
		encoding="utf-8",
		check=False,
	)
	return res.returncode, res.stdout.strip(), res.stderr.strip()


def gh_authenticated(run=subprocess.run) -> bool:
	code, _, _ = run_gh(["auth", "status"], run=run)
	return code == 0


def ensure_labels(repo: str, labels: set[str], run=subprocess.run) -> None:
	colors = {
		"runtime-issue": "FF6A1A",
		"crash": "D93F0B",
		"performance": "FBCA04",
		"priority:critical": "B60205",
		"priority:high": "E99695",
		"bug": "D73A4A",
	}
	for label in sorted(labels):
		color = colors.get(label, "5319E7")
		run_gh(
			["label", "create", label, "--repo", repo, "--color", color, "--force"],
			run=run,
		)


def fetch_open_runtime_issues(repo: str, run=subprocess.run) -> list[dict]:
	code, out, err = run_gh(
		[
			"issue",
			"list",
			"--repo",
			repo,
			"--label",
			"runtime-issue",
			"--state",
			"open",
			"--limit",
			"100",
			"--json",
			"number,title,url,body,labels",
		],
		run=run,
	)
	if code != 0 or not out:
		if err:
			print(f"telemetry-sync: warning: could not list GitHub issues: {err}", file=sys.stderr)
		return []
	try:
		data = json.loads(out)
		return data if isinstance(data, list) else []
	except json.JSONDecodeError:
		return []


def index_existing_fingerprints(gh_issues: list[dict]) -> dict[str, dict]:
	index: dict[str, dict] = {}
	for item in gh_issues:
		body = str(item.get("body") or "")
		match = FINGERPRINT_TAG_RE.search(body)
		if match:
			index[match.group(1)] = item
	return index


def load_jsonl(path: pathlib.Path) -> list[dict]:
	if not path.is_file():
		return []
	records = []
	for line in path.read_text(encoding="utf-8").splitlines():
		line = line.strip()
		if not line:
			continue
		try:
			obj = json.loads(line)
			if isinstance(obj, dict):
				records.append(obj)
		except json.JSONDecodeError:
			continue
	return records


def save_jsonl(path: pathlib.Path, records: list[dict]) -> None:
	path.parent.mkdir(parents=True, exist_ok=True)
	text = "\n".join(json.dumps(r, ensure_ascii=False) for r in records) + ("\n" if records else "")
	path.write_text(text, encoding="utf-8")


def sync_issues(
	issues_file: pathlib.Path,
	repo: str,
	dry_run: bool = False,
	check_net=has_internet,
	run=subprocess.run,
) -> dict[str, int]:
	records = load_jsonl(issues_file)
	stats = {"created": 0, "commented": 0, "skipped_synced": 0, "skipped_closed": 0, "offline": 0}
	pending = [r for r in records if r.get("status", "open") == "open" and not r.get("github_issue_url")]
	if not pending:
		return stats

	if not dry_run:
		if not check_net():
			stats["offline"] = len(pending)
			return stats
		if not gh_authenticated(run=run):
			stats["offline"] = len(pending)
			return stats

	version = workspace_version()
	existing = {} if dry_run else index_existing_fingerprints(fetch_open_runtime_issues(repo, run=run))
	needed_labels: set[str] = set()
	for rec in pending:
		needed_labels.update(labels_for_issue(rec))
	if not dry_run and needed_labels:
		ensure_labels(repo, needed_labels, run=run)

	changed = False
	for rec in records:
		if rec.get("status", "open") != "open":
			stats["skipped_closed"] += 1
			continue
		if rec.get("github_issue_url"):
			stats["skipped_synced"] += 1
			continue

		fp = compute_fingerprint(rec)
		rec["fingerprint"] = fp
		changed = True

		if fp in existing:
			gh_item = existing[fp]
			num = gh_item.get("number")
			url = gh_item.get("url")
			if not dry_run and num:
				comment = format_occurrence_comment(rec, version)
				code, _, _ = run_gh(
					["issue", "comment", str(num), "--repo", repo, "--body", comment],
					run=run,
				)
				if code == 0:
					rec["github_issue_number"] = num
					rec["github_issue_url"] = url
					stats["commented"] += 1
			else:
				stats["commented"] += 1
			continue

		title = format_issue_title(rec)
		body = format_issue_body(rec, fp, version)
		labels = labels_for_issue(rec)
		if dry_run:
			print(f"[dry-run] would open issue: {title} (fp={fp}, labels={labels})")
			stats["created"] += 1
			continue

		cmd = ["issue", "create", "--repo", repo, "--title", title, "--body", body]
		for lb in labels:
			cmd.extend(["--label", lb])
		code, out, err = run_gh(cmd, run=run)
		if code == 0 and out:
			url = out.splitlines()[-1].strip()
			m = re.search(r"/issues/([0-9]+)$", url)
			num = int(m.group(1)) if m else None
			rec["github_issue_url"] = url
			if num is not None:
				rec["github_issue_number"] = num
			existing[fp] = {"number": num, "url": url, "body": body}
			stats["created"] += 1
		else:
			print(f"telemetry-sync: failed to create issue for {fp}: {err}", file=sys.stderr)

	if changed and not dry_run:
		save_jsonl(issues_file, records)
	return stats


def close_resolved_issues(
	issues_file: pathlib.Path,
	repo: str,
	check_net=has_internet,
	run=subprocess.run,
) -> int:
	records = load_jsonl(issues_file)
	if not records or not check_net() or not gh_authenticated(run=run):
		return 0
	closed = 0
	changed = False
	closed_nums: set[int] = set()
	for rec in records:
		if rec.get("status") == "resolved" and rec.get("github_issue_number") and not rec.get("github_issue_closed"):
			num = int(rec["github_issue_number"])
			if num in closed_nums:
				rec["github_issue_closed"] = True
				changed = True
				continue
			code, _, _ = run_gh(
				[
					"issue",
					"close",
					str(num),
					"--repo",
					repo,
					"--comment",
					"Resolved and verified in local runtime triage (`LATEST_ISSUES.md` clean).",
				],
				run=run,
			)
			if code == 0:
				rec["github_issue_closed"] = True
				closed_nums.add(num)
				closed += 1
				changed = True
	if changed:
		save_jsonl(issues_file, records)
	return closed


def main(argv: list[str] | None = None) -> int:
	parser = argparse.ArgumentParser(description="Sync local REFORGEON runtime telemetry to GitHub Issues.")
	parser.add_argument("--issues-file", type=pathlib.Path, default=DEFAULT_ISSUES_FILE)
	parser.add_argument("--repo", default=DEFAULT_REPO)
	parser.add_argument("--sync", action="store_true", help="Upload unsynced open local issues to GitHub")
	parser.add_argument("--list-open", action="store_true", help="Print open runtime-issue GitHub Issues for agent triage")
	parser.add_argument("--close-resolved", action="store_true", help="Close GitHub Issues marked status=resolved locally")
	parser.add_argument("--dry-run", action="store_true", help="Preview issues without touching GitHub")
	args = parser.parse_args(argv)

	if not (args.sync or args.list_open or args.close_resolved):
		args.sync = True

	if args.sync:
		stats = sync_issues(args.issues_file, args.repo, dry_run=args.dry_run)
		if stats["offline"]:
			print(
				f"telemetry-sync: offline or unauthenticated; {stats['offline']} open issue(s) remain queued locally."
			)
		else:
			print(
				f"telemetry-sync: created={stats['created']} commented={stats['commented']} "
				f"already_synced={stats['skipped_synced']}"
			)

	if args.close_resolved:
		closed = close_resolved_issues(args.issues_file, args.repo)
		print(f"telemetry-sync: closed={closed}")

	if args.list_open:
		if not has_internet() or not gh_authenticated():
			print("telemetry-sync: offline or unauthenticated; using local development/runtime-issues/LATEST_ISSUES.md only.")
			return 0
		open_issues = fetch_open_runtime_issues(args.repo)
		if not open_issues:
			print("telemetry-sync: 0 open runtime-issue GitHub issues.")
		else:
			print(f"telemetry-sync: {len(open_issues)} open runtime-issue GitHub issue(s):")
			for item in open_issues:
				print(f"  #{item.get('number')}: {item.get('title')} ({item.get('url')})")
	return 0


if __name__ == "__main__":
	sys.exit(main())
