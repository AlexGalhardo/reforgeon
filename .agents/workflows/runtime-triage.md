---
description: Mandatory session-start and in-session workflow to inspect and fix captured runtime crashes, errors, and performance regressions
---

# Runtime Issues Triage Workflow (Mandatory)

REFORGEON automatically captures runtime errors, panics, non-zero exits (native crashes), frame-time spikes (`> 60 ms`), and sustained FPS drops (`< 80%` of target FPS) into local, git-ignored telemetry files:

- `development/runtime-issues/LATEST_ISSUES.md` — human/agent triage summary sorted by severity (`CRITICAL` first)
- `development/runtime-issues/issues.jsonl` — append-only structured JSON Lines log (`timestamp_unix_secs`, `severity`, `category`, `game_title`, `summary`, `details`, `fps`, `frame_ms`, `pc`, `steps`, `exit_code`, `status`)

> Privacy rule: `development/` is local-only and git-ignored. Never commit, push, or paste proprietary disc data from these files; reference only error categories, PCs, frame metrics, and root causes.

## 1. Session Start Check (Always Run First)

1. Check whether `development/runtime-issues/LATEST_ISSUES.md` exists and has any `open` entries.
2. Sync queued local gameplay telemetry to GitHub Issues (when online & authenticated) and list all open `runtime-issue` GitHub Issues:

   ```bash
   python -I tools/telemetry/sync_github_issues.py --sync --list-open
   ```

   - Offline-safe: if there is no internet connection, issues stay queued locally in `development/runtime-issues/issues.jsonl` until the next online session.
   - Deduplicated: identical defects (same fingerprint `category + normalized summary + PC + exit code`) add an occurrence comment instead of creating duplicate issues.
   - Metadata-only: host paths (`C:\Users\...`, `/home/...`) are scrubbed automatically; no disc data, BIOS, or assets are ever uploaded.
3. If open issues exist (locally or on GitHub), report them to the user and prioritize fixes in strict order:
   - **`CRITICAL`**: `CRASH`, `PANIC`, `EXIT_NONZERO`, `LOAD_ERROR`
   - **`HIGH`**: `PERF_DROP`, `FRAME_SPIKE`
   - **`MEDIUM`**: non-fatal runtime anomalies
4. Before writing a fix, follow `.agents/workflows/rust-session.md` (`rust-best-practices` + `rust-review`).

## 2. During the Session (After Any Game Launch or Smoke Test)

1. Whenever a recompiled native executable is launched or benchmarked (directly or via the launcher), inspect `development/runtime-issues/LATEST_ISSUES.md` afterwards to confirm zero new crashes or frame drops occurred.
2. Run `python -I tools/telemetry/sync_github_issues.py --sync` so any newly captured defects are filed as structured GitHub Issues with exact PCs, FPS/frame-time telemetry, and exit codes.
3. For every real issue found:
   - Reproduce or write a targeted regression test that fails before the fix.
   - Fix the root cause cleanly in the responsible crate (`reforgeon-ps2`, `reforgeon-input`, `reforgeon-core`, or `reforgeon-app`).
   - Re-run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`.
   - Mark the resolved entry's `"status": "resolved"` in `development/runtime-issues/issues.jsonl` and run `python -I tools/telemetry/sync_github_issues.py --close-resolved` so both `LATEST_ISSUES.md` and the linked GitHub Issue close cleanly.
