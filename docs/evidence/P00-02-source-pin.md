# P00-02 source archive verification checkpoint

- Issue: https://github.com/Thomas-Austad/cna-main/issues/2
- Verification date: 2026-12-04
- Remote baseline: `Thomas-Austad/cna-main` private repository, default branch `main`, SHA `eaedbe1092c87313722003b42015b89540120aa7`.
- Source repository: [basmith7/cna commit c8769224721feb252cef530a2099cb44efbd6f28](https://github.com/basmith7/cna/commit/c8769224721feb252cef530a2099cb44efbd6f28), tree `56bfb4f6a5a89e1452e89a640347029765749c4a`.

## Verified

| Archive | Library file | Size | Observed SHA-256 | Manifest result |
|---|---|---:|---|---|
| `cna-main.zip` | `libfile_47aade37cad081918da913779259140d` | 2,246,159 bytes | `f0a25bd6f2f5228184ecfe3571e914daeae97a33708199a9bc57722c6a6c931e` | Match |
| `Campaign_for_North_Africa_Print_and_Play.zip` | `libfile_5d2b713646c081919623d965e3925f88` | 3,922,754 bytes | `395f02643aac28e1973946356000829e695a2d749adf9b70baef3617c764a10e` | Match |

- `python scripts/cna_backlog.py check-inputs /workspace/scratch/cna-source-archives` passed for both archives.
- Both ZIP CRCs passed. Safe extraction rejected absolute/traversal paths, duplicate paths and symlinks before writing. `cna-main.zip` was extracted as a source candidate to workspace scratch at `scratch/cna-source-extract/vendor/cna`; the print ZIP was extracted only to the separate reference directory `scratch/cna-print-reference`. Its 23 members are all PDFs; none was copied into Git or used as a source for the technical inventory.
- The source archive contains 1,587 files / 10,021,050 uncompressed bytes. Every path and file matches the pinned upstream commit's Git blob ID, size and executable mode; there are no missing or extra files. The per-file ledger is `docs/evidence/P00-02-source-file-hashes.csv` (1,587 entries; SHA-256 `8baab6d6a31d4a5dfe7bfa501813272e8f1ba5a364436768d3ba2e266a41f786`). It contains only paths, sizes, content hashes and Git blob metadata, not source file contents.
- License and attribution notices were preserved in the scratch extraction. Recorded SHA-256 values: `LICENSE` `900050e4240245928c9fde2485fcede079ea200caf21e7009e5d2e14368ceca3`; `LICENSE-CODE` `72c41765c148989b39ea13198f67dd67931192668bc672a37326351817843d20`; `LICENSE-DATA` `a2010f343487d3f7618affe54f789f5487602331c0a8d03f49e9a7c547cf0499`; `LICENSE-TEXT` `28a9529c7d0bb4dc51f4bf5c116a3d16ef247a052f7591466768ddf563fd1cf5`; `ATTRIBUTION.md` `2c29bd6a66e91986f054415b293fa4398f3c1d6d846ebc59a53b6b876ce80e42`; `data/README.md` `9c39555eea74fc4a9464c4b982ebbb3d41473bd78ab7fc99ee09a15cbf41888a8`.

## Prior checkpoint status (superseded below)

- The verified source tree remains in workspace scratch and is not yet present in remote `vendor/cna`. This pass did not add the 1,587-file / 10 MB upstream tree to main. A fresh-checkout import and source-dependent upstream checks have not been run, so issue #2 remains open.
- Next action: review and import the verified vendor snapshot and per-file ledger in a separately reviewed change, preserve all upstream notices, then run the documented source checks and exact-SHA CI before considering closure.
- At that earlier checkpoint the source tree was still only in scratch. The print archive remains reference-only; no print-page content or PDF was copied into Git. No legal clearance or distribution approval is claimed.

## Reproducible import implementation (2026-12-04)

- Implementation baseline: clean clone of private `Thomas-Austad/cna-main` at remote `main` SHA `62988154abe9286c84666825f932080d1c1f1dfa`. The source and print ZIPs were freshly materialized from the recorded Library IDs and independently re-hashed against the manifest before use.
- `python scripts/cna_backlog.py import-source /workspace/source-import/inputs` imported 1,587 files / 10,021,050 bytes to `vendor/cna`, pinned to upstream commit `c8769224721feb252cef530a2099cb44efbd6f28` and Git tree `56bfb4f6a5a89e1452e89a640347029765749c4a`. The import verifies both archive hashes, the print ZIP's 23 PDF-only members and CRCs without extracting it, the ledger SHA-256, each source file SHA-256 and Git blob, the Git tree hash, safe paths, required notice files, and exact pinned file/directory sets. Verification ignores only standard Python, pytest and Ruff cache artifacts and does not remove them. Existing content is verified and left unchanged; mismatched content fails safely. `.gitattributes` disables line-ending conversion for `vendor/cna/**` so clean checkouts retain the verified bytes.
- `python scripts/cna_backlog.py verify-source` passed against the imported tree. A second `import-source` invocation returned “already present and verified” without changing files.
- Safe failure checks through the same CLI: missing source ZIP exited 1 before creating `vendor/`; a one-byte-tampered source ZIP exited 1 with the SHA mismatch before creating `vendor/`; a one-byte-tampered print ZIP also fails before creating `vendor/`. Fixture tests also cover missing print input, archive-member tampering despite a changed archive pin, traversal members, an existing unrelated `vendor/cna`, and preservation of an altered existing source file.
- Root checks passed: full `scripts/` pytest suite 41 passed; the exact CI test selection passed 36 tests; focused source-import tests passed 10. The pinned upstream source suite passed 408 tests with one skip because the VASSAL cache is absent. Upstream `check_data.py` passed with 0 errors; coverage passed 1,736/1,736 (1,572 primary, 164 omitted, 0 uncovered); `map_build.py --check`, `map_render.py --check`, and `rights_inventory.py validate` passed. The inventory validator reports 24 components and 7 tracked SVG assets; this is technical classification only, not rights clearance. Root lint and format checks passed.
- The source ZIP contains no PDFs, raster images, fonts, audio or video. The print ZIP remains outside the checkout and reference-only. No archive or print PDF was staged.
- `git diff --cached --check` reports whitespace already present in the exact upstream snapshot (`vendor/cna/LICENSE-TEXT`, `vendor/cna/data/README.md`, two upstream documentation files). Those source bytes were preserved unchanged to keep the pinned tree exact; the project-owned staged diff passes `git diff --cached --check -- . ':!vendor/cna/**'`.
- Exact-SHA Actions run [47245256497](https://github.com/Thomas-Austad/cna-main/actions/runs/47245256497) on implementation commit `77c155fc45d421507ed9c7eb4cccb824daf74e30` passed Ubuntu and exposed a Windows checkout line-ending conversion in the pinned hash ledger. `.gitattributes` now preserves the ledger bytes, and follow-up commit `1cc621c9605ceecc1a042efc4f54e30ef21bedca` passed both Ubuntu and Windows in exact-SHA run [47245503255](https://github.com/Thomas-Austad/cna-main/actions/runs/47245503255).

Validation commands and results:

- `python -m pytest scripts/` — 41 passed. The CI-selected subset (`scripts/test_cna_backlog.py`, `scripts/test_cna_source_import.py`, `scripts/test_issue_traceability.py`, `scripts/test_rights_inventory.py`, `scripts/test_ci_configuration.py`) — 36 passed.
- `python scripts/traceability.py validate`, `python scripts/rights_inventory.py validate`, `python scripts/cna_backlog.py validate`, and `python scripts/cna_backlog.py verify-source` — all passed.
- Root `ruff check --isolated` and `ruff format --isolated --check` over the workflow's listed scripts — passed.
- In `vendor/cna`: `python tools/check_data.py` (0 errors); `python tools/check_coverage.py --sections 1-65` (1,736/1,736); `python tools/map_build.py --check`; `python tools/map_seams.py --check`; `python tools/map_render.py --check`; `python -m pytest tests` (408 passed, 1 skipped: VASSAL cache absent). The upstream test dependencies were installed in a temporary venv from the hashes and versions in `uv.lock`.

### Verified

- Both source inputs match the manifest hashes and the source archive payload matches the pinned Git tree and per-file ledger.
- The import command, safe failure paths, upstream source checks, and retained notices passed locally on Linux.

### Pending

- This evidence checkpoint commit's exact-SHA Actions run must pass before closing #2; the implementation and Windows line-ending fix already passed on `1cc621c9605ceecc1a042efc4f54e30ef21bedca` in run [47245503255](https://github.com/Thomas-Austad/cna-main/actions/runs/47245503255).
- No human rights/title determination or distribution approval is claimed; issue #5 remains open for that review and the separately observed 14-WOFF2 font notice.
