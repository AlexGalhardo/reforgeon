# ADR-0001: Project licence and code provenance

- **Status:** Accepted on 2026-11-28. The project owner approved the research recommendation; no licence file is added to the repository until the repository foundation stage.
- **Deciders:** project owner.
- **Note of 2026-12-22:** [ADR-0021](0021-agpl-licence-and-own-rust-engine.md) replaces the licence decisions below (rules 1, 2, 3 and 5). The project is now licensed `AGPL-3.0-or-later`. Versions published before that date keep `MIT OR Apache-2.0` (crates) and GPL-3.0 (launcher). The launcher toolkit this record assumes is no longer used ([ADR-0020](0020-launcher-ui-in-gpui-kit.md)).
- **Not legal advice.** The compatibility statements below are engineering inferences from the licence texts cited in [`../research/licensing.md`](../research/licensing.md). They need review by counsel before the project is announced publicly.

## Context

Three facts constrain the licence of this project:

1. The GUI toolkit chosen at the time is offered under three licences at the user's choice: a royalty-free licence, GPLv3 and a commercial licence. Under GPLv3 the distributed product is GPL as a whole, while the project's own files may stay permissively licensed. The royalty-free licence requires attribution, excludes embedded use and forbids distributing an application that exposes the toolkit's APIs.
2. Most mature PS2 code is GPL-3.0-or-later (PCSX2, PS2Recomp and its forks). Linking any of it makes the combined work GPL. Translating it to another language is a derivative work.
3. A recompiled game contains a translation of proprietary game code. Comparable projects never distribute it: recompilation happens on the user's machine from the user's own copy.

The research found no technical reason to link a GPL component: the emulator used as a test oracle runs as a separate program, and the first recompiler to be driven as an external tool is MIT-licensed.

## Decision

1. **The project's own crates are licensed `MIT OR Apache-2.0`.**
2. **The desktop application is distributed under GPL-3.0**, because it links the GUI toolkit under that toolkit's GPLv3 option.
3. **No third-party GPL, LGPL or AGPL code is linked into or copied into the project's crates.** Copyleft programs may be used only as separate processes (test oracle, external tool) or read under rule 5.
4. **Everything the translator emits or includes in generated code is the project's own, permissively licensed text.** Generated game code is produced locally and is never distributed by the project.
5. **Provenance rule.** People and agents implementing permissively licensed crates work from hardware specifications and permissively licensed sources. Copyleft source may be read only for testing, oracle and audit work, and what that work produces is observations of behaviour, not code.
6. **Nothing proprietary is ever distributed:** no disc images, BIOS, firmware, keys, game assets or recompiled game binaries.

## Decision drivers

- Keep the expensive parts (translator, runtime, modding SDK) reusable by others.
- Keep every licence option of the toolkit open for the future.
- Avoid a licence obligation created by accident, through reading or porting copyleft code.
- Bring-your-own-disc distribution model.

## Alternatives considered

| Option | Why not chosen |
| --- | --- |
| Everything GPL-3.0-or-later | Maximum reuse of existing PS2 code, but the modding SDK and every extension inherit the GPL, and the research recommends no GPL dependency anyway |
| Permissive crates with the toolkit's royalty-free licence | Most flexible for forks, but restricts a UI plugin API and may affect eligibility for free open-source code signing |
| MPL-2.0 | File-level copyleft; uncommon in the Rust ecosystem; no advantage identified |

## Consequences

- The project cannot copy or port code from PCSX2, PS2Recomp or their forks. Hardware behaviour must be implemented from specifications and permissively licensed references (see [`../references.md`](../references.md)).
- Forks that want to distribute the application under other terms must obtain the toolkit under a different licence option. Forks of the crates alone are unrestricted.
- Reference sources are kept in two separate local trees, permissive and copyleft, so that the provenance rule can be checked mechanically.
- Test fixtures built with ps2sdk (AFL-2.0) are kept as separate test artefacts with their own licence notice.
- Third-party components that are distributed with the application are listed in `THIRD_PARTY_NOTICES.md`.

## Risks

- The permissive recompilers named in the research were checked for copyleft code by search only. A provenance audit of the exact commit is required before any reuse.
- The compatibility of the toolkit's royalty-free licence with other licences in one binary was not analysed formally; it is not needed for this decision.
- Legal questions outside licensing (anti-circumvention law for PS2 discs, trademarks in the project name) are open and are scheduled before the public-platform phase.

## Validation

- `cargo-deny` licence checks in CI once the workspace exists, with an allow-list that matches this ADR.
- A provenance checklist in code review: no file derived from a copyleft reference; new dependencies listed with licence.
- The two-tree layout of local references, with copyleft sources excluded from the reading scope of implementation work.

## Conditions for reconsidering

- A component that cannot reasonably be reimplemented is available only under the GPL, and measurement shows it is needed.
- The GUI toolkit changes its licence options.
- Legal review contradicts an inference this ADR relies on.

## References

- [`../research/licensing.md`](../research/licensing.md)
- [`../research/compiler-architecture.md`](../research/compiler-architecture.md)
