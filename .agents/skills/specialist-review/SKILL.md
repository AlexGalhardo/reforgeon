---
name: specialist-review
description: Independent specialist review of a commit against epic criteria and project rules, with severity-graded findings. Use when a senior hand-off is ready for review.
---

# Specialist review

## When to use

The orchestrator dispatches a specialist with only: epic, acceptance criteria, contracts, diff and commit hash. If anything else (such as the implementer's conclusions) is included, disregard it.

## Steps

1. Load `.agents/skills/rust-review/SKILL.md` and `.agents/skills/rust-best-practices/SKILL.md` before inspecting any Rust diff.
2. Record the commit hash under review and check it out read-only.
3. Read the criteria and contracts before the diff.
4. Rerun `cargo fmt --all --check`, clippy and the tests; run the criteria commands yourself.
5. Check each criterion against evidence, not the claims.
6. Hunt for regressions, boundary and malformed-input cases, error handling, idiomatic Rust defects (`rust-review` checklist), and violations of architecture, security, licensing, provenance and performance rules.
7. Check tests are meaningful (fail without the change) and none were disabled or weakened.
8. Check for stubs, silent failures, new `unsafe` or dependencies, game data and local paths.
9. Report findings with severity BLOCKER, CRITICAL, HIGH, MEDIUM, LOW, NIT or PRE-EXISTING; each with location, cited rule, evidence and suggested fix.
10. Verdict: approve the specific commit or request changes.

## Verification

- The report names the commit and lists the commands rerun with results.
- Every BLOCKER, CRITICAL and HIGH has reproducible evidence.

## Stop conditions

- Cannot build or run the tests: report as a BLOCKER, do not approve.
- Criteria unclear or contradictory: report to the orchestrator instead of guessing.
- Do not edit code.
