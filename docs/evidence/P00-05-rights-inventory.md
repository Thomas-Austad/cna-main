# P00-05 rights and asset inventory

- Issue: https://github.com/Thomas-Austad/cna-main/issues/5
- Audit date: 2026-11-26
- Baseline commit: `c250682084b64e57627da13747b52f00482c8756`
- Status: inventory artifact and local checks prepared; issue remains open pending verified source provenance and project CI.

## Expected result

The roadmap requires a per-component record for source text, data, code, generated art, fonts, sound, libraries, documentation, trademarks and future dependencies. The local inventory contains 21 unique component records. Media-path validation must reject an unclassified proposed file and scan source-art formats and files under named asset directories, in addition to common image, font, audio and video extensions.

The repository working title is recorded as the private codename `CNA`; public title/trademark clearance is not claimed. The project remains private and noncommercial. No project-wide code or documentation license has been selected.

## Observed components and limits

- The untracked `vendor/cna` extraction contains `LICENSE`, `LICENSE-CODE`, `LICENSE-DATA`, `LICENSE-TEXT`, and `ATTRIBUTION.md`. Its README describes rules/rulings as CC-BY-SA-4.0, data as CC0-1.0, and tools/site/tests as MIT. This is a record of the extracted tree's statements, not independent legal clearance.
- `docs/planning/Audit_Manifest.json` expects source commit `c8769224721feb252cef530a2099cb44efbd6f28` and hashes for two ZIP archives. Neither archive is present, so the local extraction and notices are not verified against the expected snapshot. Preserve `vendor/cna` as untracked; do not commit or import it as a verified source pin.
- In the extracted site tree, six public SVG map sheets, six built SVG map copies, one golden SVG, and 14 Inter WOFF2 files were observed (27 generated/bundled files total). The SVGs are described upstream as renders of factual CC0 map data using MIT site code, but their distribution status remains pending provenance and rights review. The Inter font license was not located in the inspected package tree; exclude it from any game package until verified.
- No raster artwork, original counter art, logo, audio or video was found in tracked project files. The tracked-media scanner currently finds zero files. This does not establish rights to the title, source-derived planning notes, or future assets.
- The upstream npm lock has 183 records including its root package (182 dependency records); all 182 dependency records declare license identifiers, with 174 MIT, 1 CC0-1.0, 2 ISC, 2 BSD-2-Clause, 1 PSF-2.0, and 2 BSD-3-Clause. The upstream `uv.lock` has 16 records including the local project (15 dependency records); it records artifact hashes but no package license identifiers. Both locks belong to the unverified upstream extraction and development/site tools, not the game runtime.
- `basmith7/cna-engine` is an unadopted MIT-licensed candidate; its locked dependencies and separate `vendor/cna` data gitlink still need their own license and source-pin review if selected. `cna-agent-sim` has no tracked license or copying notice at the audited revision; its code and assets were not copied or executed.
- Existing project planning/traceability files contain source IDs and concise source-derived notes. The inventory does not assert that the missing source archive or human rights review has cleared those materials for distribution.

## Validation design

`docs/planning/Rights_Inventory.csv` records each component's paths, source/owner, version or digest, license status, attribution, current use, distribution status and next action. `scripts/rights_inventory.py` enforces nonempty fields and unique component IDs, checks every tracked media/asset path against manifest patterns, and accepts proposed paths via `--asset`. The tests cover current tracked media, known upstream map/font paths, unknown-art rejection, and common source/generated art and audio formats.

## Commands and outcomes

Results do not replace source-archive verification, a license audit or human review. The first validation run exposed malformed CSV rows where commas were not quoted and several records lacked an attribution field. Those rows were corrected; the loader now reports malformed rows as actionable errors.

- `python -m pytest scripts/` — passed, 22 tests.
- `python scripts/rights_inventory.py validate` — passed, 21 component records and 0 currently tracked/proposed media assets reviewed.
- `python scripts/cna_backlog.py validate` — passed, 145 detailed issue drafts structurally valid.
- `git diff --cached --check` — passed with no whitespace errors during staged-diff review.

## Remaining work

1. Restore the authorized source archives and verify their SHA-256 values before pinning vendor files or their license notices.
2. Confirm third-party font and dependency notices before any distribution; retain applicable notices if a component is ever shipped.
3. Complete human rights/title review before any public-facing package or site.
4. Establish project CI under P00-06. Leave this issue open until its evidence is run on a pushed commit and any required human review is recorded.
