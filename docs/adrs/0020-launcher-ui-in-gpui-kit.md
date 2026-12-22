# ADR-0020: The launcher interface is built with GPUI Kit

## Summary

- `reforgeon-app` is built with GPUI Kit (`gpui-kit` 1.0.0, Apache-2.0). Slint is no longer a dependency.
- The approved screens and tokens of model B (Shelf) stay the design reference; the parts of the design documents that specify Slint components are historical.
- The crate no longer needs the `unsafe_code` exception of ADR-0010 and uses the workspace's `forbid`.
- The reason ADR-0001 gives for distributing the application under GPL-3.0 (Slint) no longer applies. **The licence of the application has not been changed**, and changing it is not decided here.

## Status

**Accepted** on 2026-12-22 (maintainer). The interface was rebuilt on 2026-12-18 and shipped in `v0.8.0`; this record was written afterwards.

**Deciders:** the maintainers.

This ADR supersedes [ADR-0010](0010-slint-generated-unsafe.md), and Slint as the toolkit wherever an earlier document names it.

## Context

- Earlier ADRs, plans and design documents assume a Slint interface.
- The launcher in the repository uses GPUI Kit, and the lock file holds no Slint package.
- The dependency licence exceptions that GPUI Kit's transitive crates need are recorded one by one in `deny.toml`.

## Decision

GPUI Kit is the user interface toolkit of the launcher. New screens and components are written with it.

## Consequences

- Design documents keep their screens, copy, focus order and tokens. Their Slint implementation notes are not instructions.
- Gamepad navigation and accessibility have to be verified against GPUI Kit; results recorded for Slint do not carry over.
- Still to be brought in line by a maintainer decision on the application's licence: `LICENSE.md`, the Slint section of `THIRD_PARTY_NOTICES.md`, ADR-0001 rule 2 and the `reforgeon-app` variant in ADR-0013. This is not legal advice.

## References

- [ADR-0001](0001-project-license.md), [ADR-0010](0010-slint-generated-unsafe.md), [ADR-0013](0013-gpl-licence-and-native-engine.md)
- [`../design/README.md`](../design/README.md)
