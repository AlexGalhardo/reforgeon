# Release engineering: signing, packaging and updates

Sources: research notes consulted 2026-11-28. Nothing was installed or run. Eligibility statements are inferences from published lists, not legal advice.

Evidence classes: verified fact / developer claim / inference / hypothesis. "Background knowledge" = not re-verified.

## Summary

- Windows, Azure Artifact Signing (formerly Trusted Signing): organisations only in a listed set of countries (US, Canada, EU, UK, Australia, New Zealand, Japan, South Korea, Singapore, Switzerland, Norway, Israel); individuals only in the US or Canada; requires a paid Azure subscription (verified fact; high). Maintainers outside those lists would not qualify (inference).
- Free alternative: SignPath Foundation, only for OSI-licensed projects with no commercial dual-licensing and no proprietary components; acceptance at their discretion, no appeal (verified fact; page marked draft). A part under a royalty-free or proprietary licence may disqualify; GPL/MIT-only likely qualifies (inference).
- macOS: Developer ID certificate, hardened runtime and `notarytool`; the roughly 99 USD/year Apple Developer Program fee is background knowledge, not verified.
- Linux: AppImage, Flatpak 1.19.4, deb; FigCraft ships all of these plus rpm/Arch and is a packaging-script reference.
- Rust release tooling, versions verified: cargo-dist 0.34.0, release-plz 0.4.3, git-cliff 2.14.2, cargo-release 1.1.7, cargo-auditable 0.7.8, cargo-cyclonedx 0.5.10, velopack 1.3.39-g8d2844f.
- Offline-first-compatible updates: opt-in manual check of a signed manifest over HTTPS, no background phone-home (inference).
- GitHub limits (verified): 250 commits listed in PR/compare views, 100 commits for rebase-and-merge, 300 files in a single diff.
- Not verified: Azure pricing, Apple fee, GitHub attestation details.

## 1. Code signing per OS

### 1.1 Windows: Azure Artifact Signing

- Claim: eligibility constraints of Azure Artifact Signing.
  Class: verified fact (pricing not retrieved) | Confidence: high
  Source: <https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart> (updated 2026-11-20) and FAQ; consulted 2026-11-28
  Evidence: Public Trust certificates for organisations in the US, Canada, EU, UK, Australia, New Zealand, Japan, South Korea, Singapore, Switzerland, Norway and Israel. "Individual developers must be located in the United States or Canada." Requires a paid Azure subscription (free, trial and sponsored are not supported); identity validation takes 1 to 30 business days; the individual path uses Verified ID with a government ID and the billing account must be of type Individual; Basic tier 5,000 signatures/month, Premium 100,000; no EV certificates; SmartScreen reputation "builds up automatically" from file-hash download history; short-lived certificates held in the service; FIPS 140-3 Level 3.
  Limits: pricing numbers not retrieved (page showed placeholders). Exclusion of countries outside the lists is inference from the lists.

### 1.2 Windows: SignPath Foundation

- Claim: conditions for free open-source signing.
  Class: verified fact (page marked draft) | Confidence: medium-high
  Source: <https://signpath.org/terms>; consulted 2026-11-28
  Evidence: no malware/PUP; all components under an OSI-approved licence with "no commercial dual-licensing"; no proprietary (non-open-source) components; actively maintained and already released; functionality documented on the download page; only own binaries built from own source; MFA for all team members; author/reviewer/approver roles with approval for each signing request; a "Code signing policy" section on the website with attribution; may be revoked; acceptance at their discretion without appeal.
  Limits: draft page. Inference: a project that dual-licenses or ships proprietary pieces (for example a component under a royalty-free licence) may not qualify; GPL/MIT-only should.

### 1.3 macOS: notarisation

- Developer ID certificate, hardened runtime (`codesign --options runtime`) and `notarytool`; JIT entitlements as in `security.md`. Apple Developer Program fee (about 99 USD/year): background knowledge, not verified.

### 1.4 Linux

- No equivalent code-signing requirement is recorded in the notes. Formats: AppImage (appimagetool repository, "continuous" release channel), Flatpak 1.19.4, deb. FigCraft ships AppImage/deb/rpm/Flatpak/Arch/tar (developer claim) and can serve as a reference.

## 2. Packaging and Rust release tooling

Versions and dates verified 2026-11-28.

| Tool | Licence | Version / date | Role |
| --- | --- | --- | --- |
| cargo-dist (axodotdev/cargo-dist) | Apache-2.0 | v0.34.0, 2026-11-02 (pushed 2026-11-24) | Binary build and distribution |
| release-plz | Apache-2.0 | release-plz-v0.4.3, 2026-11-02 (pushed 2026-11-25) | Release and changelog automation |
| git-cliff | not recorded | v2.14.2, 2026-09-18 | Changelog generation |
| cargo-release | not recorded | v1.1.7, 2026-10-21 | Version bump and tag |
| cargo-auditable | not recorded | v0.7.8, 2026-11-25 | Embeds dependency list in the binary |
| cargo-cyclonedx | not recorded | 0.5.10, 2026-11-10 | CycloneDX SBOM |
| velopack | MIT | 1.3.39-g8d2844f, 2026-10-17 | Auto-update framework |
| tauri-action | n/a | not recorded | Noted as "not directly relevant" |

The final tool choice is a later decision (inference).

## 3. SBOM and attestations

- `cargo-cyclonedx` produces a CycloneDX SBOM; `cargo-auditable` embeds dependency lists in the binary (REA can read this from binaries) (verified in the notes).
- GitHub artifact attestations (`actions/attest-build-provenance`): not re-verified.

## 4. Offline-first-compatible updates

- Opt-in manual "check for updates" (HTTPS GET of a signed manifest), no background phone-home; Velopack is one option (inference).

## 5. GitHub pull-request limits

- Claim: commit and file limits.
  Class: verified fact | Confidence: high
  Source: <https://docs.github.com/en/repositories/creating-and-managing-repositories/repository-limits>; consulted 2026-11-28
  Evidence: "The compare view and pull requests pages display a list of commits ... limited to 250 commits"; "Merging a pull request using the 'Rebase and merge' option is limited to 100 commits"; "The maximum number of files in a single diff is limited to 300".
  Limits: a hard limit for other merge methods is not documented on that page.

## Open inconsistencies

- velopack version `1.3.39-g8d2844f` carries a commit suffix (build format, not plain semver); check before pinning.
- `tauri-action` is listed with no version or rationale beyond "not directly relevant".
- The SignPath page is marked draft; conditions may change.
- Exclusion of countries outside the Azure lists is inference from the lists; confirm with Microsoft.

## Not verified

- Azure Artifact Signing pricing (placeholders on the page).
- Apple Developer Program fee (background knowledge).
- GitHub attestation details (`actions/attest-build-provenance`).
- Practical sandbox costs (see `security.md`).
- Licences of git-cliff, cargo-release, cargo-auditable, cargo-cyclonedx and tauri-action (not recorded in the notes).
