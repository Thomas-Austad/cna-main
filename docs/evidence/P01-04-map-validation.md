# P01-04 map source and generated output audit

Issue: https://github.com/Thomas-Austad/cna-main/issues/11

Baseline: private `main` at `24edbe2291999cc9efdbfd5b403a73ceb3071d41`, after P01-03 (#10) closed with exact-SHA cross-platform CI.

Pinned source: `c8769224721feb252cef530a2099cb44efbd6f28`, tree `56bfb4f6a5a89e1452e89a640347029765749c4a`. `docs/planning/Audit_Manifest.json` supplies this source pin. The six `data/map/raw/<sheet>.json` inputs cite `vassal:CNAv2.1.0`; each correction records a `scan:p<page>` in its `seen` evidence. The source data README describes the generated `hexes.json` and `hexsides.json` pipeline and the corrections' raw-record precondition. No print PDF was read or copied.

## Frozen input and output evidence

`docs/evidence/P01-04-map-golden.json` freezes source-derived input manifest digests, record counts and generated output text digests before the rebuild tests. The digests are canonical UTF-8 text hashes for outputs so Windows newline conversion does not create a false difference. Input file manifests hash exact bytes.

- Six raw sheets contain 7,073 hex records and 3,987 hexside records. Per-sheet counts are in the golden.
- The correction set is sequential `M-001` through `M-936`: 936 active records, zero superseded, 966 RFC 6902 operations (29 hex and 907 hexside corrections). Each correction has source scan evidence.
- Generated baseline contains 7,073 hexes, 4,365 hexsides and 359 cross-sheet seam pairs across A–B, B–C, C–D and D–E.
- The golden covers generated `hexes.json`, `hexsides.json`, `seams.json`, six map SVGs and `site/map.md`.

## Rebuild and failure checks

`scripts/test_map_pipeline.py` copies only the required map inputs, pinned generation scripts and current generated map outputs into a temporary tree. It invokes the actual upstream entry points in order: `map_build.py`, `map_seams.py`, `map_render.py`. The checked-in `vendor/cna` tree is not written.

The four root tests verify:

1. The current pinned raw/correction manifests and generated outputs match the frozen independent golden.
2. The clean-copy `--check` commands pass; a full ordered rebuild matches all frozen output hashes; a second rebuild is byte-stable after text newline normalization; and all three `--check` commands pass again.
3. Corrupting only the temporary generated hex outputs and rebuilding restores the pinned golden from raw inputs, proving generated JSON is not used as the correction base.
4. A stale `M-001.before` fails with the correction ID and `before does not match raw` diagnostic while leaving both prior generated JSON outputs unchanged.

The task concerns map data generation and provenance only. Rule implementation status remains `unassessed`; the upstream source and generated map assets were not modified. This is not a rights/title determination or release approval. External rights/title/distribution review remains mandatory before any release. Target-PC performance remains deferred and unverified.

## Local verification

The pinned CI tools `pytest==9.1.1` and `ruff==0.17.3` were installed in `/tmp/cna-map-ci-venv`; no system packages or vendor source files were installed or changed.

```text
/tmp/cna-map-ci-venv/bin/python -m pytest scripts/test_map_pipeline.py -q -p no:cacheprovider
  PASS: 4 passed in 3.41s

/tmp/cna-map-ci-venv/bin/python -m pytest scripts/test_cna_backlog.py scripts/test_cna_source_import.py scripts/test_engine_reuse_audit.py scripts/test_issue_traceability.py scripts/test_rights_inventory.py scripts/test_ci_configuration.py scripts/test_product_scope.py scripts/test_project_gates.py scripts/test_run_upstream_tests.py scripts/test_map_pipeline.py -q -p no:cacheprovider
  PASS: 58 passed in 4.23s

/tmp/cna-map-ci-venv/bin/python -m ruff check --isolated scripts/test_map_pipeline.py scripts/test_ci_configuration.py
  PASS: all checks passed
/tmp/cna-map-ci-venv/bin/python -m ruff format --isolated --check scripts/test_map_pipeline.py scripts/test_ci_configuration.py
  PASS: 2 files already formatted

python3 scripts/traceability.py validate
python3 scripts/rights_inventory.py validate
python3 scripts/cna_backlog.py validate
python3 scripts/cna_backlog.py verify-source
  PASS: 145 tasks; 1,736 cases; rights inventory valid; 1,587 source files / 10,021,050 bytes match the pinned tree

python3 vendor/cna/tools/map_build.py --check vendor/cna/data
python3 vendor/cna/tools/map_seams.py --check
python3 vendor/cna/tools/map_render.py --check
  PASS: all three commands exited 0
```

`scripts/test_map_pipeline.py` is included in root CI lint, format, and repository-test selections. Exact-SHA Actions run `47277358437` on commit `88554eb5beb5588175ab5c23b7797a65d0c4addd` failed on both platforms in the table-manifest test step: the traceability regression expected the P01-02-only annotation for case 8.37 and did not yet allow the P01-04 map-data provenance annotation. This was a test expectation mismatch, not a source-data or map-build failure. The regression expectation now checks the complete P01-04 provenance row. The repair and P01-05 implementation are in commit `c14994980cae0fa36601abb87cf7e8dd2fded269`; exact-SHA [Actions run 47281245135](https://github.com/Thomas-Austad/cna-main/actions/runs/47281245135) passed on Ubuntu and Windows, including the table-manifest step, root tests, pinned-source checks, upstream suite and UI build. Evidence follow-up `2555166443bd20719ded2bd20f052cf05a47910d` passed exact-SHA [Actions run 47281888399](https://github.com/Thomas-Austad/cna-main/actions/runs/47281888399) on both platforms; issue #11 was then closed.
