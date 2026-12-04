# P00-05 rights and asset inventory

- Issue: https://github.com/Thomas-Austad/cna-main/issues/5
- Audit date: 2026-11-26
- Baseline commit: `c250682084b64e57627da13747b52f00482c8756`
- Status: source provenance and the technical rights inventory are verified from the pinned archive. The 14 WOFF2 files from an earlier site build are traced to the pinned VitePress package and to Inter v4.0 version-level license evidence; exact font-binary identity and human rights/title review remain pending. Issue #5 remains open. No legal clearance or distribution approval is claimed.

The initial observations below describe the 2026-11-26 audit state. The dated 2026-12-04 follow-ups supersede its missing-archive and scratch-only status.

## Expected result

The roadmap requires a per-component record for source text, data, code, generated art, fonts, sound, libraries, documentation, trademarks and future dependencies. The current inventory contains 24 unique component records (the initial audit recorded 21). Media-path validation must reject an unclassified proposed file and scan source-art formats and files under named asset directories, in addition to common image, font, audio and video extensions.

The repository working title is recorded as the private codename `CNA`; public title/trademark clearance is not claimed. The project remains private and noncommercial. No project-wide code or documentation license has been selected.

## Observed components and limits

- The verified source snapshot in workspace scratch retains `LICENSE`, `LICENSE-CODE`, `LICENSE-DATA`, `LICENSE-TEXT`, and `ATTRIBUTION.md`. Its README states CC-BY-SA-4.0 for rules/rulings/text, CC0-1.0 for data, and MIT for tools/site/tests. These are recorded source statements, not independent legal clearance.
- The verified `cna-main.zip` matches the manifest SHA-256 and contains the exact source commit `c8769224721feb252cef530a2099cb44efbd6f28`; every file matches that commit's Git tree. The verified source extraction remains in workspace scratch, not remote `vendor/cna`. The print ZIP also matches its manifest SHA-256 and remains reference-only.
- The exact source archive contains six public SVG map sheets and one golden SVG; it has no built dist copies or font files. The 14 Inter WOFF2 files reported by an earlier local site build are present in the pinned VitePress 1.6.4 npm package used by the upstream documentation site. They are not tracked in this project, and the current repository CI does not build or package that site.
- The exact source archive has no raster images, counter art, logo, audio, video, or PDF files. It has seven SVG map renders, tracked separately in the inventory. The tracked-media scanner on the project baseline found zero media files. These observations do not establish rights to the title, source-derived planning notes, or future assets.
- The verified source archive's npm lock has 183 records including its root package (182 dependencies), all with license identifiers: 174 MIT, 1 CC0-1.0, 2 ISC, 2 BSD-2-Clause, 1 PSF-2.0, and 2 BSD-3-Clause. Its `uv.lock` has 16 records including the local project and artifact hashes but no package license fields. These locks cover upstream development/site tools, not the game runtime; metadata is not a notice audit.
- `basmith7/cna-engine` is an unadopted MIT-licensed candidate; its locked dependencies and separate `vendor/cna` data gitlink still need their own license and source-pin review if selected. `cna-agent-sim` has no tracked license or copying notice at the audited revision; its code and assets were not copied or executed.
- Existing project planning/traceability files contain source IDs and concise source-derived notes. Archive verification does not clear those materials, assets, or the project title for distribution; human review remains required.

## Validation design

`docs/planning/Rights_Inventory.csv` records each component's paths, source/owner, version or digest, license status, attribution, current use, distribution status and next action. `scripts/rights_inventory.py` enforces nonempty fields and unique component IDs, checks every tracked media/asset path against manifest patterns, and accepts proposed paths via `--asset`. The tests cover current tracked media, known upstream map/font paths, unknown-art rejection, and common source/generated art and audio formats.

## Commands and outcomes

Results do not replace source-archive verification, a license audit or human review. The first validation run exposed malformed CSV rows where commas were not quoted and several records lacked an attribution field. Those rows were corrected; the loader now reports malformed rows as actionable errors.

- `python -m pytest scripts/` — passed, 22 tests.
- `python scripts/rights_inventory.py validate` — passed, 21 component records and 0 currently tracked/proposed media assets reviewed.
- `python scripts/cna_backlog.py validate` — passed, 145 detailed issue drafts structurally valid.
- `git diff --cached --check` — passed with no whitespace errors during staged-diff review.

## Repository verification follow-up (2026-11-27)

The inventory began with 21 components at commit `67445372ba774f1b414db106d1954d653325cf53`. P00-06 subsequently recorded the CI actions and developer tools, bringing `docs/planning/Rights_Inventory.csv` to 24 component records. The current validator reports 24 components and 0 tracked/proposed assets reviewed; this count does not establish that untracked source files are complete or rights-cleared.

Project CI is now active. Exact-SHA run [46015520426](https://github.com/Thomas-Austad/cna-main/actions/runs/46015520426) passed both Windows and Ubuntu on `83a7f92a752169bbd17244318e4e6e4ac482ec84`, including rights-inventory validation and rights tests. The P00-05 evidence follow-up's exact commit and run will be recorded in the issue comment after its run completes.

Current local checks passed: `python scripts/rights_inventory.py validate` (24 components) and standalone `python -m pytest scripts/test_rights_inventory.py` (10 passed). A combined validator/test shell invocation first produced Windows `WinError 6` when pytest spawned `git ls-files`; the standalone rerun passed, and the exact-SHA remote CI run above also passed these checks.

The issue remains open: both expected source archives are absent, so the extracted vendor licenses and assets are not verified against the expected snapshot. Rights/title review, font notice review, and source license-text preservation remain pending. Do not treat this inventory as rights clearance or distribution approval.

## Remaining work (as of 2026-11-27; historical checkpoint)

1. Restore the authorized source archives and verify their SHA-256 values before pinning vendor files or their license notices.
2. Confirm third-party font and dependency notices before any distribution; retain applicable notices if a component is ever shipped.
3. Complete human rights/title review before any public-facing package or site.
4. Keep source archive/hash verification, font and dependency notice checks, and human rights/title review open. Record the exact-SHA CI result for the current inventory and do not treat it as rights clearance.


## Archive-backed technical inventory update (2026-12-04)

This checkpoint supersedes the earlier missing-archive status for current source verification; the dated 2026-11-27 findings above remain historical records of the state at that time.

- Both exact Library archives were found by filename and their bytes match `Audit_Manifest.json`: source ZIP SHA-256 `f0a25bd6f2f5228184ecfe3571e914daeae97a33708199a9bc57722c6a6c931e`; print ZIP SHA-256 `395f02643aac28e1973946356000829e695a2d749adf9b70baef3617c764a10e`. The source ZIP's 1,587 files match upstream commit `c8769224721feb252cef530a2099cb44efbd6f28` (tree `56bfb4f6a5a89e1452e89a640347029765749c4a`) by Git blob ID, file size and executable mode. No unverified source file was copied into the project.
- The exact source snapshot contains seven SVG map render files (six public sheets and one golden test render), and no fonts, raster images, audio/video, or print PDFs. Its package lock declares license identifiers for all 182 dependencies (174 MIT, 1 CC0-1.0, 2 ISC, 2 BSD-2-Clause, 1 PSF-2.0, 2 BSD-3-Clause); its uv lock has 16 package records and no license fields. These are technical metadata observations, not clearance.
- The retained source notices state CC-BY-SA-4.0 for rules/rulings/text, CC0-1.0 for data, and MIT for tools/site/tests. SHA-256 values for `LICENSE`, `LICENSE-CODE`, `LICENSE-DATA`, `LICENSE-TEXT`, `ATTRIBUTION.md`, and `data/README.md` are recorded in the P00-02 source evidence. The print ZIP was unpacked only into a separate workspace reference directory; all 23 members are PDFs, and no page content was copied into Git.
- The existing 24-component inventory covers all seven source SVG paths when checked with the project validator's `--asset` inputs. Its technical records are updated in `docs/planning/Rights_Inventory.csv`. The exact per-file SHA-256 ledger is `docs/evidence/P00-02-source-file-hashes.csv`.

### Still pending at the time of that earlier checkpoint

- The source tree is preserved in workspace scratch but has not been added to remote `vendor/cna`; fresh-machine import and source-dependent checks remain unverified. P00-02 (#2) stays open.
- The font license for 14 WOFF2 files seen in a separate previous local build remains unresolved; none is present in the exact source ZIP. Human rights/title review remains required before public-facing use. P00-05 (#5) stays open. This inventory does not determine legal rights or approve distribution.

## Technical inventory after source import (2026-12-04)

- The pinned upstream snapshot is now imported unchanged in this workspace at `vendor/cna`: 1,587 files / 10,021,050 bytes, source commit `c8769224721feb252cef530a2099cb44efbd6f28`, Git tree SHA-1 `56bfb4f6a5a89e1452e89a640347029765749c4a`. `scripts/cna_backlog.py verify-source` checks the complete tree against the manifest and per-file ledger. The archive ZIPs and print PDFs remain outside Git.
- `docs/planning/Rights_Inventory.csv` now maps the imported rule/ruling text, docs/specs, data, tools/site/tests, dependency manifests and seven SVGs to their upstream paths and notices. The recorded upstream license statements and hashes are provenance facts only; no legal determination is made.
- `scripts/rights_inventory.py validate` passed with 24 component records and 7 tracked SVG assets. The 14 WOFF2 files observed in a separate previous build are absent from this source archive; their license/notice remains unresolved.
- Human rights/title review is still required before public-facing use or distribution. P00-05 (#5) remains open; this source inventory is not clearance or approval.

## VitePress and Inter font trace (2026-12-04)

- Recomputed SHA-256 for both Library archive copies in /workspace/scratch/cna-source-archives against docs/planning/Audit_Manifest.json: cna-main.zip is f0a25bd6f2f5228184ecfe3571e914daeae97a33708199a9bc57722c6a6c931e; Campaign_for_North_Africa_Print_and_Play.zip is 395f02643aac28e1973946356000829e695a2d749adf9b70baef3617c764a10e. No re-extraction or Git copy was needed.
- vendor/cna/package-lock.json pins vitepress 1.6.4 as a dev dependency, from https://registry.npmjs.org/vitepress/-/vitepress-1.6.4.tgz, with SRI sha512-+2ym1/+0VVrbhNyRoFFesVvBvHAVMZMK0rw60E3X/5349M1GuVdKeazuksqopEdvkKwKGs21Q729jX81/bkBJg==. The inspected tarball SHA-256 is 37f38a64e1e8ea1e9db68ad201488327c8df1303d3cdb2ceb0e3754259d65114; its computed SHA-512 matches the lockfile SRI. Its theme contains the 14 inter-italic/inter-roman WOFF2 subsets across Cyrillic, Greek, Latin and Vietnamese and styles/fonts.css. The tarball LICENSE is MIT and it contains no Inter-specific license file.
- fc-scan reads the VitePress Latin WOFF2 as Inter Variable, font version 4.0 (fontversion=262144). The official Inter v4.0 release (https://github.com/rsms/inter/releases/tag/v4.0) contains LICENSE.txt (SHA-256 262481e844521b326f5ecd053e59b98c8b2da78c8ee1bdbb6e8174305e54935a) stating SIL Open Font License 1.1; see the license at tag v4.0 (https://github.com/rsms/inter/blob/v4.0/LICENSE.txt). The family/version metadata and release notice are consistent, but the subset files were not proven byte-identical to files in that release, so this is not a complete per-file provenance determination or legal clearance.
- git ls-files contains no WOFF/WOFF2/TTF/OTF files. The upstream vendor/cna/package.json exposes site:build for its VitePress reference site; vendor/cna/.gitignore excludes node_modules and site/.vitepress/dist. The project root .github/workflows/ci.yml runs Python inventory/source checks and tests only; it does not build, deploy, or package the upstream site. The project has no selected game UI/runtime that consumes these fonts.
- Recommended private-only treatment: retain the upstream lockfile and notices unchanged; keep generated VitePress site output and font files out of Git and any game package. The upstream site may use the lockfile-pinned fonts for private reference-site builds. Before distributing that site or any package containing the fonts, verify exact subset-to-source identity, preserve the applicable Inter OFL notice as well as VitePress's MIT notice, and obtain human rights/title review. Do not treat VitePress's MIT package license as the font license.
- Exact human decision still required: a project owner/rights reviewer must decide whether any external site or application distribution is permitted, whether the Inter subset provenance/notice is sufficient for that use, and what attribution/title conditions apply. Keep #5 open; this inventory does not answer those legal questions.

## Owner-approved private-only treatment (2026-12-04)

- The project owner approved the private, noncommercial engineering baseline in the P00-01 brief revision 5a375a62ca2f8823155f1fc7276c535479ee9e77. The approved scope excludes the disputed reference-site font files from game packages.
- The technical inventory, pinned source tree and retained upstream notices support continued private-only planning and implementation within AGENTS.md. Do not copy font binaries into game source or package generated reference-site output with the game.
- This does not clear title/trademark use, source-derived material, font binary/license identity, an external reference site, or any other external distribution. Keep P00-05 (#5) open for human rights/title review; do not mark G0 passed or begin G1 work until the roadmap gate is independently satisfied.
- Private-development readiness: yes, internal planning and technical implementation can continue within AGENTS.md using the verified source/notices and excluding the disputed fonts from game packages. This does not satisfy P00-05 external-use review or any mandatory G0 gate.

## Owner decision: private work and pre-release review (2026-12-04)

The owner selected “Continue privately; require review before release” at 2026-12-04 02:42:40 UTC in response to the explicit title/distribution-review timing question. The exact chat evidence and limits are recorded in [P00-05 owner gate decision](P00-05-owner-gate-decision.md).

- **Private readiness checks:** P00-01 owner-approved scope is recorded; P00-02 source archive/tree verification is implemented and checked in root CI; P00-03 and P00-04 reuse assessments are complete; this 25-component inventory records provenance/notices and seven map assets; unresolved reference-site fonts and generated site output are excluded from game packages; the repository remains private and noncommercial. These facts support bounded private preparation, not a pass of G0 or any product behavior gate.
- **External release gate:** human rights/title review and distribution authorization remain mandatory before any external release. No legal determination, trademark clearance, package authorization, font-identity finding, or playtest approval is made. Keep P00-05 (#5) open for those human questions.
- **Assets:** preserve upstream license/attribution files. Keep the 14 WOFF2 files out of game packages; exact subset-to-source identity remains unverified. Do not include generated VitePress reference-site output in a game package. Any future external package must have its exact components, provenance and required notices reviewed.
- **P00-07 dependency treatment at that time:** the P00-05 issue remained open, but its documented private-readiness evidence was a prerequisite for private architecture/prototype work; external release review was not an engineering-start prerequisite. The benchmark condition in this historical note is superseded by the later owner deferral below.

Automated project-gate regression tests check that private work fails closed if any applicable readiness condition is missing and that release stays blocked unless package evidence and human clearances are complete. They exercise the decision policy only; they do not provide or infer a human clearance.

The isolated P00-07 renderer prototype is separately recorded as a project-authored, dependency-free component in `docs/planning/Rights_Inventory.csv`. It uses only procedural neutral hex geometry and system-provided browser APIs; it includes no source map, title/logo asset, font file, external library, or generated VitePress output. The inventory had 25 components and seven source map assets at that checkpoint; two private P02 clock/dependency entries were added below, bringing it to 27 components.
- Historical conclusion before the benchmark deferral: private-only development was allowed, but #7 was held until the unresolved human review. That blocker is superseded by the owner's benchmark deferral below. Current status: the documented technical private-readiness evidence supports bounded G1 engineering after its closed task prerequisites are rechecked. Issue #5 remains open for human pre-release review; formal G0 sign-off is not inferred. No target-PC measurement is established by this inventory.

## Owner decision: performance benchmark deferred from private work (2026-12-04)

Thomas directed “Bypass the benchmark and resume the autonomous development of this game.” The exact verified private-message reference and applied scope are recorded in [`P00-07-owner-benchmark-deferral.md`](P00-07-owner-benchmark-deferral.md). The deferred target-PC renderer/performance-budget requirement no longer blocks private implementation; it remains unverified and tracked for P11-10/G11. The existing technical private-readiness record still applies. P00-05 (#5) remains open for human rights/title/distribution review before release. This decision does not constitute legal clearance, a formal G0 sign-off, or a target-performance result.

## Private P02 clock dependency inventory (2026-12-04)

- Added the project-authored `cna-clock` 0.1.0 crate under `engine/`, built with the pinned Rust 1.100.1 toolchain. The toolchain used for this cloud verification was installed only in `/tmp`; it is not in the repository or runtime package.
- Direct dependencies are `serde` 1.0.229 with derive support and `serde_json` 1.0.154. The active build graph locks 11 registry packages, including `itoa`, `memchr`, `serde_core`, `zmij` and the compile-time derive crates. `engine/licenses/THIRD_PARTY.md` records each package version, declared license ID, lock checksum and retained notice path. Exact notice files are kept under `engine/licenses/<crate>-<version>/`.
- This inventory records package provenance and declared notices for private development. It is not legal clearance, does not authorize external distribution and does not resolve the human rights/title review. P00-05 (#5) remains open for the mandatory pre-release review.
