# P00-05 rights and asset inventory

- Issue: https://github.com/Thomas-Austad/cna-main/issues/5
- Audit date: 2026-11-26
- Baseline commit: `c250682084b64e57627da13747b52f00482c8756`
- Status: source provenance and the technical rights inventory are now verified from the pinned archive; issue #5 remains open for human rights/title review and the unresolved notice for 14 WOFF2 files seen in an earlier separate build. Project CI is configured; see the archive-backed and source-import follow-ups below. No legal clearance or distribution approval is claimed.

The initial observations below describe the 2026-11-26 audit state. The dated 2026-12-04 follow-ups supersede its missing-archive and scratch-only status.

## Expected result

The roadmap requires a per-component record for source text, data, code, generated art, fonts, sound, libraries, documentation, trademarks and future dependencies. The current inventory contains 24 unique component records (the initial audit recorded 21). Media-path validation must reject an unclassified proposed file and scan source-art formats and files under named asset directories, in addition to common image, font, audio and video extensions.

The repository working title is recorded as the private codename `CNA`; public title/trademark clearance is not claimed. The project remains private and noncommercial. No project-wide code or documentation license has been selected.

## Observed components and limits

- The verified source snapshot in workspace scratch retains `LICENSE`, `LICENSE-CODE`, `LICENSE-DATA`, `LICENSE-TEXT`, and `ATTRIBUTION.md`. Its README states CC-BY-SA-4.0 for rules/rulings/text, CC0-1.0 for data, and MIT for tools/site/tests. These are recorded source statements, not independent legal clearance.
- The verified `cna-main.zip` matches the manifest SHA-256 and contains the exact source commit `c8769224721feb252cef530a2099cb44efbd6f28`; every file matches that commit's Git tree. The verified source extraction remains in workspace scratch, not remote `vendor/cna`. The print ZIP also matches its manifest SHA-256 and remains reference-only.
- The exact source archive contains six public SVG map sheets and one golden SVG; it has no built dist copies or font files. A separate earlier local build reported 14 Inter WOFF2 files. Their provenance and font-specific license remain unresolved; none was present in the verified ZIP.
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
