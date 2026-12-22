# CLAUDE.md

Read `AGENTS.md` first; it is the source of truth. This file only adds what is specific to Claude Code.

## Mandatory session-start skills

At the start of every session, load `.agents/skills/rust-best-practices/SKILL.md` and `.agents/skills/rust-review/SKILL.md` (see `.agents/workflows/rust-session.md`), check `development/runtime-issues/LATEST_ISSUES.md` (see `.agents/workflows/runtime-triage.md`) for open crashes or performance issues, and apply them throughout all Rust development and review work.

## Agent types

Project agents live in `.claude/agents/` and are dispatched by their exact name, never a generic type.

| Agent | Model | Effort | Role |
| --- | --- | --- | --- |
| `senior-a` | Sonnet 5.6 | high | Rust systems |
| `senior-b` | Sonnet 5.6 | high | Compiler and recompilation |
| `senior-c` | Sonnet 5.6 | high | Runtime and hardware |
| `senior-d` | Sonnet 5.6 | high | GPUI Kit UI/UX |
| `senior-e` | Sonnet 5.6 | high | Platform and infrastructure |
| `specialist-compiler`, `specialist-security`, `specialist-runtime`, `specialist-ui`, `specialist-qa`, `specialist-performance`, `specialist-release` | Opus 5.6 | high | Independent review that also fixes what it finds |
| `intern` | haiku | default | Mechanical, verifiable tasks |

Seniors implement; specialists review and fix the final problems (maintainer, 2026-12-22).

The main session is the orchestrator (`.agents/rules/orchestration.md`).

For PS2 runtime work (`crates/reforgeon-ps2`), also load `.agents/skills/ps2-bringup/SKILL.md`; for parallel seniors, follow `.agents/workflows/ps2-parallel-bringup.md`.

## Direction

- The order of work and the active queue come from `docs/plans/00-roadmap.md` and ADR-0015: PlayStation 2 on Windows first, then Linux and macOS, then Android as a build target, then PlayStation Portable. Do not dispatch an epic that the roadmap marks `DEFERRED`.
- `senior-b` and `specialist-compiler` cover the whole MIPS family; `senior-c` and `specialist-runtime` cover both console runtimes; `senior-e` covers cross-compilation and packaging for every target.
- A briefing names the guest console and the target system of the work. A task that would copy or translate third-party code is refused; other PS2 projects are reference only (ADR-0021).

## Worktrees

- One worktree per senior under `worktrees/`, branch `epic/NNN-description` or `fix/BUG-NNN-description`.
- A senior works only inside its own worktree and file scope. Check `git status` before switching branches.
- Do not start autonomous sessions or parallel agents without the maintainer's explicit authorisation.

## Reporting

- Reports are claims, not evidence: attach commands run and their results.
- Hand-off format is defined in each agent file. After every hand-off, run `git diff --stat` and revert anything outside the briefing's scope.
- Persist state to the local state file after every hand-off, review and integration.
- Do not leave background processes running when finished.
