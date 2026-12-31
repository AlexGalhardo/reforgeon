# Licensing and provenance

Source of truth: `docs/adrs/0021-agpl-licence-and-own-rust-engine.md`. Not legal advice.

- The project's own code is `AGPL-3.0-or-later`. Versions published before 2026-12-22 keep the licences they had.
- There is no external engine. PlayStation 2 is served by `crates/reforgeon-ps2`.
- Other PlayStation 2 projects, copyleft ones included (PCSX2 and others), may be read as reference for behaviour and design. Write our own code: no copying, no line-by-line translation, no linking. Name in the commit what informed the change. Copying code needs a new maintainer decision. Never port from memory.
- Hardware specifications stay the first source.
- Some sources are never a source of code: anything with no licence, licences that forbid derivatives or commercial use, proprietary or leaked code.
- Decryption keys, firmware and BIOS always come from the user (ADR-0016). The project stores, ships and downloads none.
- A new dependency needs a licence compatible with AGPL-3.0, accepted by `deny.toml`, and maintainer approval.
- Never distribute disc images, BIOS, firmware, keys, game assets, generated game code or recompiled binaries.
- Keep the reference trees local and ignored under `references/`.
- Update `THIRD_PARTY_NOTICES.md` whenever a third-party component is shipped.
- AI-assisted contributions are allowed with disclosure in the PR and human review.
