---
name: orchestrator-loop
description: The orchestrator's dispatch loop - load state, pick unblocked epics, dispatch seniors, review, integrate, checkpoint. Use at the start of an orchestration session and after every hand-off.
---

# Orchestrator loop

## When to use

The main session coordinates seniors, specialists and interns. Requires the maintainer's authorisation before any autonomous or parallel session starts.

## Steps

1. Load `development/STATE.md`, `development/runtime-issues/LATEST_ISSUES.md` (if present, per `.agents/workflows/runtime-triage.md`), and structured state files; verify against `git status`, branches and worktrees; confirm agents follow `.agents/workflows/rust-session.md` (`rust-best-practices` and `rust-review` loaded at session start).
2. Check deadline, budget and machine limits; lower concurrency if needed.
3. List unblocked epics; detect conflicts on crates and shared files; keep at most 5 seniors, never two on the same module.
4. Write a briefing per agent: objective, epic, branch, worktree, file scope, acceptance criteria, ruled-out options, no leftover background processes.
5. Dispatch by exact agent name; monitor.
6. On hand-off: `git diff --stat`, revert out-of-scope changes, rerun the claimed checks.
7. Dispatch independent review (see `specialist-review`), giving only epic, criteria, contracts, diff and commit.
8. Integrate approved commits (see `integrate-agent-work`); run integration tests.
9. Update roadmap and changelog; checkpoint state.
10. Blocked epic: record reason, options, recommendation; move on.

## Verification

- State file matches the real branches and commits after every checkpoint.
- No agent or process is left running after its hand-off is accepted.

## Stop conditions

- Deadline or budget reached, or rate limits or CI failures make progress unsafe: stop dispatching, preserve work, checkpoint, write the final report with resume instructions.
- A decision needing the maintainer (licence, irreversible architecture, cost, dependency): ask, do not guess.
- Never bypass sandbox, limits or confirmations.
