# P01-03 errata overlays and effective table preview

Issue: https://github.com/Thomas-Austad/cna-main/issues/10

Implementation baseline: `6fd352bd6017a1c4b0dffe3cd857c5639b45685e`

Pinned source: `c8769224721feb252cef530a2099cb44efbd6f28`, tree `56bfb4f6a5a89e1452e89a640347029765749c4a`
Verified source archive SHA-256: `cna-main.zip` `f0a25bd6f2f5228184ecfe3571e914daeae97a33708199a9bc57722c6a6c931e`. The print/reference archive (`395f02643aac28e1973946356000829e695a2d749adf9b70baef3617c764a10e`) remains outside Git and was not extracted or used for implementation.

## Scope and provenance

The overlay path reads the pinned `vendor/cna/data/tables/` and `data/errata/E-*.json` only. The upstream data README marks its data as CC0. It keeps source tables byte-for-byte unchanged and writes a derived, deterministic preview artifact to `client/src/data/effective-tables.json`; the artifact identifies the source commit/tree, base and effective canonical SHA-256 values, errata IDs, paraphrases, and source references. The preview contains the seven tables affected by seven errata entries (16 RFC 6902 `add`, `remove`, or `replace` operations). No archive, print PDF, font, artwork, or unverified asset is included.

The loader requires a schema-validated pristine `ValidatedTable`, works on a deep copy, rejects duplicate errata IDs and overlapping/contradictory JSON Pointer targets, validates the effective document against the same pinned schema, and leaves the original source untouched. The project schema currently permits only the three RFC 6902 operation kinds present in the pinned errata set; unsupported operations fail closed.

The independent golden at `docs/evidence/P01-03-overlay-golden.json` records base-byte hashes, source pin, exact errata IDs, and effective canonical hashes. The test oracle separately reads the pristine source and patches and implements the current operation subset without calling production overlay code; it compares full documents and frozen hashes for every affected table. The source-case register links the seven relevant cases (4.43, 8.37, 15.79, 20.3, 20.66, 29.6, 54.17) to this evidence while leaving all 1,736 rule cases `unassessed`; this is data provenance and does not claim rules implementation.

## Implementation and tests

- `scripts/errata_overlays.py`: deterministic overlay application, schema validation, effective artifact generation and `--check` freshness verification.
- `scripts/test_errata_overlays.py`: independent full-value oracle and frozen-hash checks; pristine-source preservation; duplicate/reapplication, missing pointer, contradictory target, missing artifact, and tampered artifact rejection.
- `scripts/table_manifest.py`: reusable validation for already-parsed table documents.
- `client/src/TableViewer.tsx`, `client/src/GameShell.tsx`, `client/src/style.css`: local-only selector and display of effective JSON and source/base/effective hashes.
- `.github/workflows/ci.yml`: Linux/Windows CI now checks the generated artifact and runs overlay tests, with repository lint/format coverage.
- `scripts/test_ci_configuration.py`: verifies the new CI command wiring.

Cloud browser smoke at `http://127.0.0.1:5173/`: the client loaded seven bundled effective tables; the neutral procedural Canvas grid was present; changing the table selector from `axis-replacement-pool · E-014` to `close-assault-results · E-008` updated the displayed effective JSON and SHA-256 (`5f0809350a0bccb3c4100c8ac7397f221cf9a0d400913f8d8d2fca2f135dcb20`). The page remained labeled local/offline and stated that the rules engine is not connected. A repository gate and source inspection confirm client code has no runtime `fetch` or external URL; data is bundled at build time.

## Local verification

Commands run from the repository root unless noted:

```text
python scripts/traceability.py validate
python scripts/rights_inventory.py validate
python scripts/cna_backlog.py verify-source
python scripts/cna_backlog.py validate
  PASS: 145 tasks; 1,736 cases (1,572 restated, 164 omitted); rights inventory valid;
        1,587 source files / 10,021,050 bytes, source tree verified
(cd vendor/cna && /tmp/cna-vendor-venv/bin/python tools/check_data.py)
  PASS: 0 errors
(cd vendor/cna && /tmp/cna-vendor-venv/bin/python ../../scripts/table_manifest.py --check)
  PASS: 78 validated tables
(cd vendor/cna && /tmp/cna-vendor-venv/bin/python ../../scripts/errata_overlays.py --check)
  PASS: 7 effective tables / 7 errata
(cd vendor/cna && python tools/map_build.py --check && python tools/map_seams.py --check && python tools/map_render.py --check)
  PASS: all map checks exited 0
(cd vendor/cna && python tools/check_coverage.py --sections 1-65)
  PASS: 1,736 / 1,736 (1,572 primary, 164 omitted, 0 uncovered)
/tmp/cna-vendor-venv/bin/python -m pytest \
  scripts/test_cna_backlog.py scripts/test_cna_source_import.py \
  scripts/test_engine_reuse_audit.py scripts/test_issue_traceability.py \
  scripts/test_rights_inventory.py scripts/test_ci_configuration.py \
  scripts/test_product_scope.py scripts/test_project_gates.py \
  scripts/test_upstream_data_gate.py scripts/test_run_upstream_tests.py \
  scripts/test_table_manifest.py scripts/test_errata_overlays.py \
  -q -p no:cacheprovider
  PASS: 66 passed
/tmp/cna-vendor-venv/bin/python -m pytest scripts/test_table_manifest.py -q -p no:cacheprovider
  PASS: 4 passed (included in the root total)
/tmp/cna-vendor-venv/bin/python -m pytest scripts/test_errata_overlays.py -q -p no:cacheprovider
  PASS: 7 passed (included in the root total)
/tmp/cna-ci-venv/bin/python -m ruff check --isolated \
  scripts/cna_source_import.py scripts/test_cna_source_import.py \
  scripts/test_engine_reuse_audit.py scripts/rights_inventory.py \
  scripts/test_rights_inventory.py scripts/traceability.py \
  scripts/test_issue_traceability.py scripts/test_ci_configuration.py \
  scripts/test_product_scope.py scripts/project_gates.py \
  scripts/test_project_gates.py scripts/test_upstream_data_gate.py \
  scripts/run_upstream_tests.py scripts/test_run_upstream_tests.py \
  scripts/table_manifest.py scripts/test_table_manifest.py \
  scripts/errata_overlays.py scripts/test_errata_overlays.py
  PASS: all checks passed
/tmp/cna-ci-venv/bin/python -m ruff format --isolated --check \
  scripts/cna_source_import.py scripts/test_cna_source_import.py \
  scripts/test_engine_reuse_audit.py scripts/rights_inventory.py \
  scripts/test_rights_inventory.py scripts/traceability.py \
  scripts/test_issue_traceability.py scripts/test_ci_configuration.py \
  scripts/test_product_scope.py scripts/project_gates.py \
  scripts/test_project_gates.py scripts/test_upstream_data_gate.py \
  scripts/run_upstream_tests.py scripts/test_run_upstream_tests.py \
  scripts/table_manifest.py scripts/test_table_manifest.py \
  scripts/errata_overlays.py scripts/test_errata_overlays.py
  PASS: 18 files already formatted
(cd vendor/cna && /tmp/cna-vendor-venv/bin/python tools/check_data.py)
  PASS: 0 errors
(cd vendor/cna && /tmp/cna-vendor-venv/bin/python ../../scripts/table_manifest.py --check)
  PASS: 78 validated tables
(cd vendor/cna && /tmp/cna-vendor-venv/bin/python ../../scripts/errata_overlays.py --check)
  PASS: 7 effective tables / 7 errata
(cd vendor/cna && python tools/map_build.py --check && python tools/map_seams.py --check && python tools/map_render.py --check)
  PASS: all map checks exited 0
(cd vendor/cna && python tools/check_coverage.py --sections 1-65)
  PASS: 1,736 / 1,736 (1,572 primary, 164 omitted, 0 uncovered)
(cd vendor/cna && /tmp/cna-vendor-venv/bin/python ../../scripts/run_upstream_tests.py)
  PASS: 408 passed, 1 skipped (optional VASSAL cache unavailable)
(cd client && PATH=/tmp/node-v26.14.0-linux-x64/bin:$PATH npm run build)
  PASS: TypeScript check; Vite production build (310.38 kB JS, 87.20 kB gzip)
git diff --check
  PASS
```

All listed local checks are complete. Initial [Actions run 47274474299](https://github.com/Thomas-Austad/cna-main/actions/runs/47274474299) on `0338f7226b69f5c1302fee1abaf9b4504d53b3b4` failed on both OSes while collecting the overlay test from the generic root-test step: `jsonschema` is installed by the later upstream `uv sync`, so it was unavailable at collection time. The test now runs after that pinned dependency install, and the CI configuration test asserts the order.

Corrective commit `002a5485619976b08b540fd1c227bbb411fa8e1c` passed exact-SHA [Actions run 47274791458](https://github.com/Thomas-Austad/cna-main/actions/runs/47274791458) on Ubuntu and Windows. Both jobs passed source traceability/rights checks, 54 repository tests, lint/format, the pinned vendor source/data checks, 78-table manifest and strict reader tests, seven overlay tests and artifact validation, map and coverage checks, malformed-input rejection, upstream tests (408 passed, 1 optional VASSAL-cache skip), and production UI build. The evidence follow-up commit still needs its own exact-SHA CI before issue #10 is closed.

## Limits and gates

This is an auditable source-data preview only, not a rules engine or proof of rules fidelity. Rule traceability statuses remain unassessed. No legal or rights clearance is made. Human external title, rights and distribution review remains mandatory before any release; the repository remains private and the work noncommercial. Target-PC benchmarks and performance-budget measurements remain deferred to P11-10/G11 and unverified. Only the cloud browser was used.
