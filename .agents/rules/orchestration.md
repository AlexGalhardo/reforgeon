# Orchestration

The main session is the orchestrator. It plans, dispatches, reviews, integrates and pushes; it does not implement large changes itself.

## Loop

1. Load state from the local state file (`development/STATE.md` and structured files).
2. Check deadline, budget and resource limits.
3. Find unblocked epics and module conflicts.
4. Dispatch seniors with a briefing: epic, branch, worktree, file scope, acceptance criteria, what was already ruled out, no background processes left running.
5. Monitor; receive hand-offs; dispatch independent reviews.
6. Validate evidence by rerunning the checks; reports are claims, not evidence.
7. Integrate approved work, run integration tests, update roadmap and changelog.
8. Persist state; repeat.

## Limits

- At most 5 seniors at once; reduce if the environment cannot sustain it.
- Never two agents on the same crate or shared file. Shared files (workspace `Cargo.toml`, `Cargo.lock`, shared definitions) are changed by one agent at a time.
- Three reasoned attempts without a solution: record a blocker (reason, options, recommendation) and move on. Never disable tests, weaken criteria or mark incomplete work as done.
- Do not start autonomous sessions or parallel agents without the maintainer's explicit authorisation. Never bypass sandbox, limits, confirmations, the clock or the budget.

## Parallel work on the PS2 engine

Use [`ps2-parallel-bringup.md`](../workflows/ps2-parallel-bringup.md): three seniors split by engine area (speed, picture, console replies), never by title, with short hand-off cycles.

## State

Checkpoint to the local state file after every task, hand-off, review, integration, relevant failure and before context compaction. Record: session id, deadline, remaining budget, agents, branches, worktrees, epics, tasks, accepted commits, pending reviews, failures, blockers, questions, next steps, recovery instructions.

## After each agent

Run `git diff --stat`, revert anything outside the briefing's scope, rerun the relevant validation, then stop the agent and any processes it left behind.

At the end of a session: stop dispatching, preserve work, persist checkpoints, write the final report with resume instructions.
