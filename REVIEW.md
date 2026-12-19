# Review protocol

## Summary

Every change is reviewed independently before it is integrated. The reviewer works from the epic, the acceptance criteria, the contracts, the diff and the commit, without the implementer's opinion. An approval applies to one specific commit.

## Inputs

The reviewer receives only:

- The epic or bug record and its acceptance criteria.
- The relevant contracts (ADRs, SDDs, interfaces).
- The diff and the exact commit hash.

## Procedure

1. Load `.agents/skills/rust-review/SKILL.md` and `.agents/skills/rust-best-practices/SKILL.md` (BeautifulRust) for every Rust diff.
2. Check out the commit and run the verification commands from [`CONTRIBUTING.md`](CONTRIBUTING.md); do not trust reported results.
3. Check each acceptance criterion against evidence, not against claims.
4. Look for regressions, missing tests, and tests that cannot fail.
5. Check architecture and layering, idiomatic Rust design (`rust-review`), error handling, `unsafe` justification, and security.
6. Check provenance: no code derived from copyleft sources, no game data, dependencies listed with their licence ([ADR-0001](docs/adrs/0001-project-license.md)).
7. Check documentation and changelog updates.
8. Report findings with a severity, a location, the cited rule and a suggested direction.

## Severities

| Severity | Meaning | Effect |
| --- | --- | --- |
| BLOCKER | Cannot be integrated: breaks the build, violates the licence or provenance rule, leaks game data or secrets | Must be fixed |
| CRITICAL | Data loss, security flaw or wrong behaviour in the main path | Must be fixed |
| HIGH | Significant defect, or missing test for important logic | Must be fixed |
| MEDIUM | Real defect with limited impact, or a maintainability problem | Fix, or record a follow-up with justification |
| LOW | Minor defect or small improvement | Optional |
| NIT | Style or preference | Optional |
| PRE-EXISTING | Problem that existed before the change | Recorded separately; does not block |

## Approval

- Approval names the commit hash it applies to. Any new commit on the branch voids it and requires a new review of the changes.
- A change is approved only with no open BLOCKER, CRITICAL or HIGH finding.
- Missing evidence counts as a finding. The absence of findings is not proof of correctness.
- Authors do not review their own work.
