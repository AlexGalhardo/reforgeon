---
name: epic-loop
description: Senior loop for implementing one epic task by task, from reading the epic to a verified hand-off. Use when a senior is assigned an epic, branch and worktree by the orchestrator.
---

# Epic loop

## When to use

A senior has an assigned epic, branch, worktree, file scope and acceptance criteria.

## Steps

1. Read the epic, the linked requirements, ADRs and SDDs, `AGENTS.md`, `.agents/workflows/rust-session.md`, `.agents/workflows/runtime-triage.md`, `.agents/skills/rust-best-practices/SKILL.md`, `.agents/skills/rust-review/SKILL.md` and the relevant `.agents/rules/`. Check `development/runtime-issues/LATEST_ISSUES.md` for open crashes or perf issues.
2. Check repository state: current branch, clean tree, base commit, worktree path.
3. Validate premises: do the referenced files, names and contracts exist? If not, stop and report.
4. Pick the next unblocked task.
5. Write or update the test first.
6. Implement the smallest complete change within the file scope following `rust-best-practices`.
7. Run `cargo fmt --all --check` and clippy; then the affected tests.
8. Inspect the diff with `rust-review`; fix the root cause of any failure or `Must fix` / `Should fix` finding; reverify.
9. Update docs and `CHANGELOG.md` `[Unreleased]` if behaviour or contracts changed.
10. Commit (Conventional Commit, `Refs: EPIC-NNN TASK-NNN`); mark the task.
11. Repeat for the next task.
12. At the end run all acceptance criteria and the three workspace commands, collect evidence, write the hand-off.

## Verification

- Every criterion has a command and a recorded output.
- `git diff --stat` shows only in-scope files.

## Stop conditions

- Three reasoned attempts without a solution: record a blocker (reason, attempts, options) and stop that task.
- Needs a new dependency, `unsafe`, a public contract change or a decision outside the epic: stop and report.
- A needed file is outside the scope or owned by another agent: stop and report.
- Never disable tests, weaken criteria or mark incomplete work done.
