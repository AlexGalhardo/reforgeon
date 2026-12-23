# ADR-0020: The launcher interface is built with GPUI Kit

## Summary

- `reforgeon-app` is built with GPUI Kit (`gpui-kit` 1.0.0, Apache-2.0). It replaces the earlier launcher toolkit, which is no longer a dependency.
- The approved screens and tokens of model B (Shelf) stay the design reference; the parts of the design documents that specify components of the earlier toolkit are historical.
- The crate needs no `unsafe_code` exception and uses the workspace's `forbid`.
- The licence of the application is set by [ADR-0021](0021-agpl-licence-and-own-rust-engine.md): `AGPL-3.0-or-later`.

## Status

**Accepted** on 2026-12-22 (maintainer). The interface was rebuilt on 2026-12-18 and shipped in `v0.8.0`; this record was written afterwards.

**Deciders:** the maintainers.

This ADR supersedes the earlier launcher toolkit wherever an earlier document assumes it, and the `unsafe_code` exception that was recorded for that toolkit (the number ADR-0010 is not used any more).

## Context

- Earlier ADRs, plans and design documents assume another toolkit.
- The launcher in the repository uses GPUI Kit, and the lock file holds no package of the earlier toolkit.
- The dependency licence exceptions that GPUI Kit's transitive crates need are recorded one by one in `deny.toml`.

## Decision

GPUI Kit is the user interface toolkit of the launcher. New screens and components are written with it.

## Consequences

- Design documents keep their screens, copy, focus order and tokens. Their implementation notes about the earlier toolkit are not instructions.
- Gamepad navigation and accessibility have to be verified against GPUI Kit; results recorded for the earlier toolkit do not carry over.

## References

- [ADR-0001](0001-project-license.md), [ADR-0013](0013-gpl-licence-and-native-engine.md), [ADR-0021](0021-agpl-licence-and-own-rust-engine.md)
- [`../design/README.md`](../design/README.md)
