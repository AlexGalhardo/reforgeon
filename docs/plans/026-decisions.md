# Decisions for the maintainer: native engine and GPL

The direction is already decided: the engine becomes native project code, the project moves to GPL-3.0, and parts of PCSX2 may be ported. These questions are still open. This is not legal advice.

**Note of 2026-12-22:** this file records the state before [ADR-0021](../adrs/0021-agpl-licence-and-own-rust-engine.md), which sets the licence (`AGPL-3.0-or-later`), ends the external engine and allows no copying of PCSX2 code. The questions below about those points are closed.

**Only decisions 1 to 3 block Delivery 1.** Delivery 1 adds no PCSX2 code and does not change the project's licence. Today's engine and EPIC-025 keep working. The other decisions can wait until their step.

## Answers of 2026-11-28

The maintainer answered these in the planning interview of 2026-11-28. The questions below stay as the record of what was asked.

| Id | Answer |
| --- | --- |
| 1 | **Yes.** The staged plan of ADR-0014 is accepted. |
| 2 | **C: one import commit** that credits every author and links to the fork's history. |
| 3 | Not applicable: option C needs no exception to linear history. |
| 5 | **GPL-3.0-or-later** for project code, **GPL-3.0-only** for the app. |
| 6 | **Move them all.** |
| 8 | Reimplementation stays the default. A port of GPL code is allowed only as an approved pilot, one named unit per task (ADR-0013, status section). No pilot is approved yet. |
| 4, 7, 9, 10 | Open. Each is asked before its own step. |

The checks that must pass before any engine code is imported are unchanged: the credits merged in the fork, the libchdr credit fixed, and the source of the memory-card code cleared.

## Needed for Delivery 1

| Id | Question | Recommendation |
| --- | --- | --- |
| 1 | Do you accept the staged plan in ADR-0014? It imports the C++ engine first and keeps it in a separate process. Rust modules and PCSX2 ports come later, one at a time, and each can be stopped. | **Yes.** Today's engine keeps working, and you do not commit to a full rewrite. This approves Delivery 1 only. It does not approve the licence switch, PCSX2 ports or prebuilt libraries. |
| 2 | How should we keep the engine's history? **A:** use `git filter-branch`, which comes with git, in a throwaway copy. **B:** use `git filter-repo` there. It is the replacement git recommends, but it is an extra tool that needs your approval. **C:** add one import commit that credits all authors, and keep the full history in the fork. A and B keep authors, dates and line-by-line history here, but change commit IDs and drop 22 commit signatures. Both can leave out an old game patch file. C is simplest, but the detailed history stays only in the fork. | **A.** It adds no tool, and it passed small tests on made-up repositories. It must still pass the full checks on the engine. If it does not, choose B or C. If the memory-card code has to be replaced because its source cannot be cleared, use **C**, because A and B would normally still bring in the old code. The original fork stays unchanged with any option. |
| 3 | If you choose A or B, may we make one exception to the linear-history rule? The history would enter `main` through its own pull request with a merge commit, between releases. A rebase merge would not work: this history has over 300 commits, and the project records GitHub's limit as 100. | **Yes, once only.** Do not use this exception for other work. If the answer is no, choose C. |

Some checks must pass whichever option you choose. Before any engine code is imported, the credits must be merged in the fork, the missing libchdr credit must be fixed, and the source of the memory-card code must be cleared. An unclear source is a reason to stop, not something to waive.

## Can wait

| Id | Question | Needed before | Recommendation |
| --- | --- | --- | --- |
| 4 | After Delivery 1, may engine snapshots be published as pre-releases in the main repository? They would never be marked as the latest release, because the launcher uses that one for updates. | Delivery 2 (shipping the engine from this repository) | **Yes**, after the notices and release checks pass. Older versions continue to use the fork's file. |
| 5 | Which GPL version should project code use? **GPL-3.0-or-later** also lets people use our code under a later GPL version. **GPL-3.0-only** keeps our code on version 3. The app must stay on version 3 while it uses the GPL option of its toolkit. | Licence switch | **GPL-3.0-or-later** for project code, and **GPL-3.0-only** for the app. This also fits most of the PCSX2 file headers we checked. A few files have different terms. |
| 6 | Should every project crate move to the GPL, including `extensions/gh3`, or should crates without GPL code stay permissive? | Licence switch | **Move them all.** The rule is simpler, but other projects will have to follow the GPL to reuse new versions. Older versions keep their licences. |
| 7 | When should the licence change, and will you pay for legal advice first? If not, would you record which legal risks you accept? | Licence switch | **Get advice and answer the B questions first**, then set a date. Accepting a risk never clears material that is unlicensed or known to be incompatible. |
| 8 | May agents read selected PCSX2 code in order to port it, and may the first pilot start? | First PCSX2 port | **Decide after the switch and after each file's terms have been checked.** Answer the P questions first. Approve one small pilot, limited to named files at a fixed version, with a clear test and a possible no-go. Do not expect PCSX2's compatibility. |
| 9 | If tests show a clear benefit, may releases include a prebuilt engine library? | Any release that includes one | **Wait for the measurements and the legal review.** Players may still need the compiler, and the release would need the correct source and notices. |
| 10 | Should we freeze the fork, meaning no new changes, or archive it, meaning GitHub makes it read-only? | Either change to the fork | **Freeze it** once two releases have shipped with the new engine file and older versions can still download theirs. **Archive it later, with separate approval.** Keep its name, owner, tags, releases and public access. |
