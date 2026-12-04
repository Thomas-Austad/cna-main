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

## Pending

- The verified source tree remains in workspace scratch and is not yet present in remote `vendor/cna`. This pass did not add the 1,587-file / 10 MB upstream tree to main. A fresh-checkout import and source-dependent upstream checks have not been run, so issue #2 remains open.
- Next action: review and import the verified vendor snapshot and per-file ledger in a separately reviewed change, preserve all upstream notices, then run the documented source checks and exact-SHA CI before considering closure.
- The print archive remains reference-only. No source text, scans, map art, or print PDFs were copied into the root project. No legal clearance or distribution approval is claimed.
