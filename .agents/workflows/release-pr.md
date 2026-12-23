# Release pull request

Applies to every pull request from `release/vX.Y.Z` into `main`. Only the orchestrator runs it.

## The rule

- The title is the release name and nothing else: `vX.Y.Z`.
- The description is the `## [X.Y.Z] - YYYY-MM-DD` section of `CHANGELOG.md`, verbatim: the same text `notes.py` puts in the release notes. No summary, checklist, verification table or prose.
- The section holds only `### Added`, `### Changed`, `### Fixed`, `### Removed` headings and one bullet per commit of the cycle, each linked to its commit: `- **scope:** Subject ([abc1234](https://github.com/AlexGalhardo/reforgeon/commit/<full hash>))`.
- Bullets are minimalist: the commit subject. Commit subjects are therefore written to be read by users.

## Steps

1. Generate the section into the changelog, from the previous release tag:

   ```bash
   git fetch --tags
   python -I tools/release/changelog_section.py --version X.Y.Z --since vA.B.C --date YYYY-MM-DD --write CHANGELOG.md > <body.md>
   ```

   Entries under `[Unreleased]` that the new bullets already cover are removed.
2. Commit the changelog (`docs(changelog): ...`) and push.
3. Create or update the pull request with exactly that text:

   ```bash
   gh pr create --base main --head release/vX.Y.Z --title "vX.Y.Z" --body-file <body.md>
   gh pr edit <number> --title "vX.Y.Z" --body-file <body.md>
   ```

4. Repeat steps 1 to 3 after every push that adds commits, so the description never lags the branch. Only commits already on the remote may appear in a published description.
5. Verify on the remote: `gh pr view <number> --json title,body`.

Verification evidence (commands run and their results) goes in a pull request comment, not in the description.
