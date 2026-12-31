# Skills

Reusable procedures for agents working on this repository. Each skill is `<name>/SKILL.md` with `name` and `description` frontmatter, then when to use, steps, verification and stop conditions.

## Available

| Skill | Purpose |
| --- | --- |
| `rust-best-practices` | **Mandatory (BeautifulRust, MIT):** idiomatic, robust, maintainable Rust guidelines & 6 reference digests; load at session start and apply continuously |
| `rust-review` | **Mandatory (BeautifulRust, MIT):** structured Rust code/diff review with cited rules and concrete fixes; load at session start and run before every hand-off |
| `rust-port` | **(BeautifulRust, MIT):** port C/C++/Python/Go/JS to idiomatic Rust with test parity (subject to the provenance rule of ADR-0021) |
| `epic-loop` | Senior loop for one epic, task by task, to a verified hand-off |
| `orchestrator-loop` | Dispatch, review, integration and checkpoint loop of the orchestrator |
| `integrate-agent-work` | Verify and integrate an approved branch with linear history |
| `specialist-review` | Independent, severity-graded review of a specific commit |
| `rust-development` | Writing Rust under the project's safety, error and testing rules |
| `verify` | Collect real evidence and state what was not verified |
| `ci-preflight` | Run locally what CI will run |
| `dependency-review` | Check a dependency change against the allow-list and licensing |
| `compatibility-testing` | Local compatibility level assessment with evidence |
| `ps2-bringup` | Find why a title stops in `reforgeon-ps2`, fix it and prove the fix |
| `reverse-engineering` | Headless Ghidra analysis with metadata-only outputs |

## Planned (not yet written)

| Skill | Purpose |
| --- | --- |
| `deep-research` | Multi-source research with the evidence classification |
| `brainstorming` | Structured product and design discovery |
| `architecture-review` | Review a design against layering, contracts and ADRs |
| `epic-planning` | Turn requirements into epics and atomic tasks |
| `compiler-correctness` | Verify instruction semantics and translation correctness |
| `differential-testing` | Compare state against an authorised oracle |
| `cpp-interop` | Work on the engine fork or an approved FFI boundary |
| `gpui-kit-development` | Build GPUI Kit components from the design system |
| `figcraft-design` | Produce and export designs and tokens with FigCraft |
| `security-review` | Threat-model and audit parsers, plugins and downloads |
| `performance-profiling` | Measure and profile against the performance budget |
| `cross-platform-build` | Build and test on Windows, Linux and macOS |
| `android-export` | Cross-compile for the Android target on a desktop host, package, sign and check alignment (ADR-0018) |
| `provenance-record` | Write and check the provenance record of an approved port pilot (ADR-0013) |
| `real-target-test` | Run and record the real test that makes a guest and target pair "supported" (ADR-0015) |
| `qa-campaign` | Run a QA campaign and record `BUG-NNN` entries |
| `release-pr` | Prepare the release branch, changelog and PR |
