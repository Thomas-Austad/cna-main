# P01-02 table catalog and schema reader — 2026-12-04

## Source and method

- Repository: private `Thomas-Austad/cna-main`, default `main`; this work started from `4bfc37a39a02433f65f22f0931c8ed926c109fed` after P01-01 (#8) closed on exact-SHA CI.
- Source bundle: commit `c8769224721feb252cef530a2099cb44efbd6f28`, tree `56bfb4f6a5a89e1452e89a640347029765749c4a`. `docs/evidence/P00-02-source-file-hashes.csv` is the independently recorded source hash inventory. No source, print ZIP, PDF, or asset bytes were changed.
- `scripts/table_manifest.py` validates each table using its paired Draft 2020-12 schema and the pinned local schema-reference registry. The loader returns a `ValidatedTable` record with a recursive JSON value type, exact table/schema paths and SHA-256. Unknown enum values, extra properties, wrong types, missing required fields, absent files, and path-like table IDs fail with the table filename and JSON-pointer/key diagnostics. It does not coerce or mutate source data.
- `docs/data/table-manifest.json` is deterministic output from `python scripts/table_manifest.py --write`; `--check` rebuilds and compares it. Each of 78 entries records source and schema hashes/paths, schema ID/title, top-level and required keys, flattened type/enum contracts, observed JSON types, counts for every array path, recursive source references, and errata overlay targets and JSON pointers.
- The manifest names `scripts/table_manifest.py::load_table` and `vendor/cna/tools/check_data.py` as current catalog/validation consumers. No game runtime module consumes a table yet; each entry explicitly records this as a non-runtime disposition rather than inventing a future runtime binding.
- 119 unique `CNA1979` source cases from the tables are linked to their table IDs, loader and test in `docs/planning/Rule_Traceability_Register.csv`. Every trace row remains `unassessed`; this is source-catalog evidence, not a claim that any game rule is implemented.

## Local validation

- `python scripts/table_manifest.py --write`: wrote 78 validated tables.
- `python scripts/table_manifest.py --check`: `table_manifest: OK (78 validated tables)`.
- `python -m pytest scripts/test_table_manifest.py -q -p no:cacheprovider`: **4 passed**. The independent inventory test checks all 78 source/schema paths and hashes against the pinned file-hash CSV, independently walks key/type/array counts and nested source refs, and compares all errata targets. The strict-reader test loads every valid table and rejects a missing required field, extra field and wrong type for each of the 78. Unknown enum rejection is checked for every table with an enum reachable in its source document (55 tables); 23 tables have no reachable enum value and are explicitly listed as not applicable. The traceability test verifies all 119 table-source links and preserves `unassessed` for all 1,736 rule cases.
- Root CI tests: **53 passed**. Ruff check and format check passed for the changed tools. The P01-01 exact-SHA upstream suite and app build passed immediately before this work; the full current CI is required on the P01-02 commit.

## Status and limits

- This phase creates a strict source-data catalog and reader, not the game rules engine or runtime consumer modules. Table-to-game behavior and runtime integration remain future work.
- P01-02 commit `336438cebbef4b5e1c0a21c6dca8eadb2b46d46b` passed exact-SHA [Actions run 47269572414](https://github.com/Thomas-Austad/cna-main/actions/runs/47269572414) on Ubuntu and Windows. Both jobs passed the 78-table manifest check, four focused reader/traceability tests, 53 root tests, source/data/map/coverage/tamper checks, upstream pytest (408 passed, 1 skipped) and the production UI build. The prior upstream skip for the missing VASSAL cache is documented in `P01-01-clean-validation.md`; it remains an external-data limitation. This evidence update must itself pass exact-SHA CI before issue #9 is closed.
- Human rights/title/distribution review remains mandatory before release (#5). Target-PC benchmark/performance evidence remains owner-deferred and unverified (#7). Neither is treated as a private engineering result or clearance.
