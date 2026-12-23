# Security policy

## Summary

Report vulnerabilities privately through GitHub Security Advisories. Do not open a public issue for a vulnerability. The project is at an early stage and has no stable release; handling is best effort.

## Reporting

Use the "Report a vulnerability" button on the repository's Security tab (GitHub Security Advisories). Include:

- What is affected (crate, command, file format) and the commit or version.
- Steps to reproduce, and the impact you expect.
- Proof-of-concept inputs only if they contain no game content. Never attach disc images, BIOS or game data.

## Scope

In scope:

- Memory-safety or logic flaws in the project's crates, including parsers for disc images and executables.
- Path traversal, unsafe file handling or command execution when a game is built or run.
- Weaknesses in the CI workflows or release process that could compromise the repository.

Out of scope:

- Vulnerabilities in third-party libraries, toolchains or emulators themselves; report those to their maintainers.
- Findings that need a malicious local administrator.
- Problems in the games or in the PS2 software.
- Questions about the legality of recompilation; see the legal notice in [`README.md`](README.md).

## Handling

Maintainers acknowledge and assess reports on a best-effort basis. No response or fix times are promised. Reporters are credited in the advisory unless they ask otherwise. Please keep details private until a fix or mitigation is available.

## Supported versions

There are no released versions yet. Fixes are made on the active release branch.
