# Reviews

- **Mandatory Rust review skill:** For any diff touching Rust code, load and apply `.agents/skills/rust-review/SKILL.md` alongside `.agents/skills/rust-best-practices/SKILL.md` so correctness, soundness, error handling, API design, idioms, docs and tests are checked systematically.
- Review is independent: the reviewer receives only the epic, acceptance criteria, contracts, the diff and the commit. It does not receive the implementer's opinion or conclusions.
- The reviewer reruns tests, validates every criterion, and looks for regressions and violations of architecture, security, licensing and performance rules.
- Severities: BLOCKER, CRITICAL, HIGH, MEDIUM, LOW, NIT, PRE-EXISTING (a problem that predates the diff; report it, do not block on it).
- BLOCKER, CRITICAL and HIGH must be fixed before integration; MEDIUM is fixed or recorded with a reason; LOW and NIT are optional.
- Each finding has: severity, location, what is wrong, evidence (command or test), and a suggested fix.
- Approval is for one specific commit hash. Any new commit requires a new review of the delta at least.
- Check list: criteria met with evidence, tests meaningful and not weakened, no stubs or silenced errors, no new `unsafe` or dependency without approval, no game data or local paths, docs and changelog updated, provenance respected.
- The orchestrator fixes the last small bugs itself; large findings go back to the senior.
- The reviewing specialist fixes what it finds on the reviewed branch and finalizes the task (owner decision D-043); findings are never handed back to the senior. Fix commits carry `Reviewed-and-fixed-by: specialist-<name>`, and the orchestrator still checks the diff and the gates before integrating.
