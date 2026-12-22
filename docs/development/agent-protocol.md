# Agent protocol

## Summary

- Work is done by an orchestrator, five seniors split by specialty, seven specialists who review and advise, and an intern for mechanical tasks.
- A senior follows a fixed loop (read, test first, implement, verify, record) and stops after three grounded failed attempts on one problem by recording a blocker.
- An independent specialist reviews every epic from the diff and the criteria only, without the implementer's opinion; an approval is valid for one commit.
- Only the orchestrator integrates, pushes and cuts releases. State is persisted after every task, hand-off, review, integration and failure, and before context compaction.
- Autonomous sessions are bounded by deadline, budget, concurrency and scope, and start only with the maintainers' explicit authorisation.
- This document is a protocol, not an implementation: nothing here is automated yet, and no autonomous session has been started.

## 1. Roles

| Role | Specialty and scope | Recommended model | Why |
| --- | --- | --- | --- |
| Orchestrator | Plans, dispatches, reviews, integrates, pushes, persists state, asks the maintainers | The most capable available model | Planning, conflict detection and judging evidence are the highest-leverage work |
| Senior A | Rust systems: workspace, core library, storage, jobs, CLI | Sonnet 5.6, high | Well-specified implementation with tests suits a fast, strong coding model |
| Senior B | Compiler and recompilation: engine adapter, analysis, future translator | Sonnet 5.6, high | Implementation under a contract; correctness is checked by review and tests |
| Senior C | Runtime and hardware: IOP, sound, graphics, input, fork fixes | Sonnet 5.6, high | Same reasoning; hard investigations escalate to the runtime specialist |
| Senior D | GPUI Kit UI and UX, after the design gate | Sonnet 5.6, high | UI implementation from an approved design |
| Senior E | Platform and infrastructure: CI, builds, packaging, cross-platform | Sonnet 5.6, high | Scripted, verifiable work |
| Compiler specialist | Reviews translation and code-discovery correctness; designs oracle tests | Opus 5.6, high | Subtle semantic errors need deep reasoning |
| Runtime specialist | Reviews runtime, hardware behaviour, audio and graphics changes | Opus 5.6, high | Finds and fixes the last problems before integration |
| Security specialist | Reviews parsers, process isolation, supply chain, privacy | Opus 5.6, high | Adversarial reasoning and missed-case detection |
| UI specialist | Reviews design conformance, accessibility, states | Opus 5.6, high | Finds and fixes the last problems before integration |
| QA specialist | Plans and runs QA campaigns, reproduces and records bugs | Opus 5.6, high | Finds and fixes the last problems before integration |
| Performance specialist | Benchmarks and profiles under the [benchmark protocol](../testing/benchmark-protocol.md) | Opus 5.6, high | Measurement discipline over novelty |
| Release specialist | Release preflight, changelog, tags, artefact checks | Opus 5.6, high | Finds and fixes the last problems before integration |
| Intern | Mechanical tasks: running tests, collecting data, translations, reproducing a bug | `haiku` | Cheap, fast, simple and verifiable |

The maintainer set the senior and specialist models on 2026-12-22; the definitions in `.claude/agents/` pin them.

Common rules:

- Each agent receives a briefing: goal, files in scope, acceptance criteria, what has already been ruled out, and the hand-off format. It reports only what it did and verified.
- A report is a claim, not evidence. The orchestrator checks the commits, the diff and the test results before accepting.
- Agents never disable tests, weaken criteria, or mark incomplete work as done.
- No agent pushes, deploys, changes production, or alters permissions, budgets or clocks. No agent bypasses a sandbox, limit or confirmation.
- Agents see metadata only from game data (see the project decisions and the [threat model](../security/threat-model.md)); game code and discs stay out.
- Agents leave no background processes running (servers, watchers); they stop what they started.

## 2. Senior loop

1. Read the epic, the referenced documents and the shared definitions.
2. Check the repository state: branch, clean working tree, base commit.
3. Validate the assumptions of the task against the code and documents; if one is false, stop and report.
4. Choose one task from the epic.
5. Write or update the test first.
6. Implement the minimum that satisfies the task.
7. Run format and lint.
8. Run the affected tests.
9. Inspect the diff against the scope.
10. If something fails, fix the root cause, never the symptom, and re-verify.
11. Update the documents the change affects.
12. Commit once with a Conventional Commit message and `Refs: EPIC-NNN TASK-NNN`.
13. Mark the task and update the state file.

At the end of the epic: run the acceptance criteria and the regression tests, assemble the evidence, and write the hand-off.

Stop rule: after three grounded attempts without a solution, record a blocker (what was tried, what was observed, suspected cause, options) and stop that task. Do not guess, widen the scope, or hide the gap.

Concurrency: at most five seniors at once, each with its own epic, branch, worktree, file scope and criteria. Two seniors never work in the same module or shared file without coordination by the orchestrator. Concurrency is reduced when the environment cannot sustain it. Creating worktrees or parallel agents needs the maintainers' agreement for the task.

## 3. Independent review

Reviewer input: the epic, its acceptance criteria, the contracts, the diff and the commit identifier. Nothing else: no implementer commentary or conclusion.

Procedure:

1. Check out the commit and re-run the tests and checks; do not trust reported results.
2. Validate each acceptance criterion against evidence.
3. Look for regressions, contract violations (SDD-000), architecture violations (layering rule), security issues, performance problems and missing tests.
4. Check scope: nothing changed outside the briefing.
5. Report findings with a severity, location and a suggested direction (not a patch).

Severities:

| Severity | Meaning | Effect |
| --- | --- | --- |
| BLOCKER | Cannot merge: broken build or tests, data loss, security hole, contract break | Must be fixed before approval |
| CRITICAL | Serious defect or violation likely to hurt users or architecture | Must be fixed before approval |
| HIGH | Significant defect or missing test | Fixed before approval unless the orchestrator records a decision |
| MEDIUM | Real but contained defect | Fix, or record as technical debt |
| LOW | Minor defect | Fix when convenient, or record |
| NIT | Style or wording | Optional |
| PRE-EXISTING | Defect not introduced by this change | Recorded; never blocks this change |

An approval is valid for one specific commit. A new commit needs a new approval, or a documented delta review. The orchestrator also corrects the last remaining defects found at integration.

## 4. Orchestrator loop

1. Load the state.
2. Check the deadline and budget.
3. Identify unblocked epics and module conflicts.
4. Dispatch seniors (and interns) with briefings.
5. Monitor; answer questions; stop agents that finish or stall.
6. Receive hand-offs.
7. Dispatch independent reviews.
8. Validate the evidence: commits, diff, tests, CI.
9. Integrate approved work into the release branch.
10. Run integration tests.
11. Update the roadmap and the CHANGELOG.
12. Persist the state.
13. Repeat.

A blocked epic gets a record of the reason, the options and a recommendation, and the orchestrator moves to another epic. Decisions that carry real risk (data loss, cost, an irreversible architecture change, credentials) go to the maintainers, one question at a time.

Only the orchestrator pushes. No force push. Local changes by the maintainers are never discarded. The Git state is checked before changing branch.

## 5. State persistence and checkpoints

State lives in a local, version-ignored file (`development/STATE.md`) plus structured files, never in chat only. It records:

- session identifier, deadline, remaining budget;
- agents, their roles, branches and worktrees;
- epics and tasks with status;
- accepted commits and pending reviews;
- failures, blockers, open questions;
- next steps and recovery instructions.

Checkpoints are written: after every task, hand-off, review, integration and relevant failure; and before any context compaction. When the context reaches the compaction threshold, the orchestrator updates the state first, then compacts, preserving the list of modified files, the build and test commands, decisions taken and open items.

Recovery: a new session reads the state file, the repository state and the release branch, reconciles them (the repository wins), and resumes at the first unfinished item.

## 6. Limits and stop conditions for long sessions

A session of up to 48 hours is supported by design and starts only with explicit authorisation from the maintainers for that session.

Limits respected: deadline, cost, tokens, concurrency (at most five seniors), CPU, memory and disk, scope and permissions. Agents never change the clock or the budget and never circumvent a limit.

Stop and report when:

- the deadline or budget is exhausted, or a rate limit persists;
- a required confirmation, credential or decision is missing;
- tests or CI fail repeatedly for reasons outside the scope;
- an agent or tool fails in a way that affects safety or data;
- the maintainers cancel.

On stopping: stop dispatching, preserve all work, persist checkpoints, produce a final report with what is done, what is not, risks and resume instructions, and shut down every agent and background process.

The session shall survive restarts, context compaction, rate limits, and failures of agents, tools and CI.

## 7. QA campaigns and bug records

A QA campaign runs when every epic of a phase is done or blocked. It covers five surfaces:

1. core, CLI and (later) MCP;
2. compiler and translation correctness;
3. runtime, audio, graphics and input;
4. GUI and accessibility;
5. builds, installers and cross-platform behaviour.

Rules: reproduce before fixing; one record per problem; the fix comes with a regression test; absence of findings does not prove absence of bugs.

Bug record (`BUG-NNN`, three digits, never reused), as a Markdown file with these fields:

| Field | Content |
| --- | --- |
| ID and title | `BUG-NNN`, one line |
| Severity | BLOCKER, CRITICAL, HIGH, MEDIUM, LOW |
| Environment | OS, hardware class, driver, application version, `EngineRef` and `BuildId` |
| Game | `GameId` and level, or "none" |
| Preconditions | State needed before the steps |
| Steps | Numbered, reproducible |
| Expected | What should happen |
| Actual | What happens, with the error code |
| Evidence | Metadata and command output; no game content |
| Suspected cause | Hypothesis, labelled as such |
| Regression test | Name of the test that fails before the fix |
| Status | open, in-progress, fixed, verified, wont-fix, with the fixing commit |

## 8. Hand-off format

Every agent ends with a hand-off containing:

1. Goal and task identifiers.
2. Branch and commit identifiers.
3. What changed, by file, in a few lines.
4. Verification: commands run and their results (summarised).
5. Acceptance criteria and status of each.
6. Evidence locations (metadata only).
7. Open issues, blockers and risks, labelled by certainty.
8. Documents updated.
9. Out-of-scope changes reverted or flagged.
10. Suggested next step.

Reviewers use the same shape with findings and severities in place of items 3 and 5.

## 9. Branches and commits

- `main` is protected; work enters through `release/vX.Y.Z` by pull request.
- Branch names: `epic/NNN-description` and `fix/BUG-NNN-description`; one worktree per senior when parallel work is authorised.
- Conventional Commits with `Refs: EPIC-NNN TASK-NNN`; linear history.
- AI-assisted commits are disclosed in the pull request, as the contribution policy requires (see [policies](policies.md)).
