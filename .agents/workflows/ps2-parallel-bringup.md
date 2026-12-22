# Parallel PS2 bring-up: three seniors by engine area

The maintainer chose this way of working on 2026-12-22 to speed up `crates/reforgeon-ps2`. Starting it still needs the authorisation that [`orchestration.md`](../rules/orchestration.md) requires for parallel agents.

## Areas and file scopes

Split by engine area, never by title: titles share the engine, so agents split by title meet the same bug and edit the same file.

| Area | Agent | Worktree and branch | Files under `crates/reforgeon-ps2/` |
| --- | --- | --- | --- |
| Speed | `senior-b` | `worktrees/ps2-speed`, `fix/sdd060-speed` | `src/{ee,events,hw,recompiler,r5900,mmi}.rs`, `examples/bench_boot.rs` |
| Picture | `senior-c` | `worktrees/ps2-video`, `fix/sdd060-video` | `src/{gs,vif,vu,dmac,video}.rs` |
| Console replies (IOP, SIF) | `senior-a` | `worktrees/ps2-iop`, `fix/sdd060-iop` | `src/{sif,sched,spu2}.rs`, `examples/trace_boot.rs` |

`ee.rs` also holds the syscalls. Only the speed agent edits it; the others describe the change they need in their hand-off and the orchestrator applies it.

## Before dispatching

1. Commit the base: the worktrees start from it.
2. Check free disk. A full workspace `target/` was 45 GB, so worktrees build only `-p reforgeon-ps2`.
3. Start one triage run and give the agents its output file, instead of three agents running the same titles.

```bash
for area in speed video iop; do git worktree add -b fix/sdd060-$area worktrees/ps2-$area HEAD; done
python tools/ps2/triage.py <games-dir> --seconds 30 --jobs 3 > <local-file>
```

## Briefing checklist

Guest console and target system; worktree, branch and file scope; the triage file; what was already ruled out; acceptance with a failing test and before/after numbers; clean-room and game-data rules; build only `-p reforgeon-ps2`; at most two emulator processes; no push, no `CHANGELOG.md` edit, no background process left running.

## Short cycles

An agent hands off after three fixes or three failed attempts. One fix often unblocks other titles, so merge early: review the diff against the file scope, integrate with linear history ([`integrate-agent-work`](../skills/integrate-agent-work/SKILL.md)), rerun the tests and the triage, then dispatch again from the new base.

## Closing

1. Stop each agent and the processes it left. Remove a worktree only when its work is integrated.
2. Run an independent review (Opus, high effort) that may fix what it finds, before the push (maintainer, 2026-12-22).
3. Regenerate the changelog section and the pull request description ([`release-pr.md`](release-pr.md)).
