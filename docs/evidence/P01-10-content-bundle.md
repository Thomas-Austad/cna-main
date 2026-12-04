# P01-10 content bundle versioning

- Issue: https://github.com/Thomas-Austad/cna-main/issues/17
- Source pin: `c8769224721feb252cef530a2099cb44efbd6f28`, tree `56bfb4f6a5a89e1452e89a640347029765749c4a`.
- Current content hash: `ffe43fbac65069c24443b22c400346fd8990f3eaa90039db38e230be18abe0b0`.
- Current bundle ID: `sha256:1c9230e07de21acff25524fd2ec3dc2993bef44e900a55158bcd902be91c23b6`.
- The manifest hashes 1,358 files / 6,202,242 bytes across `vendor/cna/data`, `rules`, `rulings`, and the six required license, attribution and provenance notices.

## Contract

`scripts/content_bundle.py` computes a canonical SHA-256 over sorted relative paths, byte lengths and file SHA-256 values. The content hash is independent of directory enumeration order. The bundle ID additionally binds that content hash to the source commit/tree and the bundle-manifest schema version. The current schema is version 1.

Each bundle manifest is stored under its bundle ID in `docs/data/content-bundles/`; the history index is append-only, and attempting to replace an existing manifest with different bytes fails. The current pointer records the immediately previous bundle ID. `--write` generates a deterministic old/new report with exact added, removed and modified paths. `--check` verifies the source-derived current bundle, historical manifests, history index, current pointer and report.

If the manifest schema changes, every retained older manifest must have a directed migration path to the current schema. Migration records must name an in-repository implementation and at least one test file; a missing path causes the update check to fail before the current pointer or history is changed. CI runs every test path declared by that registry with `scripts/content_bundle.py --test-migrations`. The current migration registry is empty because the current schema is unchanged.

For content changes within the same manifest schema, `docs/data/content-bundle-compatibility.json` classifies exact retained-bundle → current-bundle pairs. Identical content hashes are safe without a decision; changed content with no exact decision is `unreviewed`, while an explicit `incompatible` decision remains blocked. Each status and its reason, evidence path and test paths are included in the generated update report. The CI `--check` command fails for any unreviewed or incompatible retained pair. A `compatible` decision must cite evidence and Python tests; CI runs those registered tests through `--test-compatibility` before the bundle check. The current registry is empty because the real history contains only the initial bundle, so this policy change does not alter the pinned manifest, pointer, history or update report.

For a future change, `--write` generates candidate bundle records and a machine-readable compatibility report. When the report is blocked, the command returns nonzero; after the exact pair is addressed in the registry, rerun `--write`, the registered compatibility tests and `--check`. This gate does not claim a runtime save loader or legal/rules compatibility beyond the cited evidence and test paths.

The CI check runs after source-pin verification, private rights-inventory validation, source-data validation, map checks, coverage checks and locally runnable upstream tests. The checked-in source snapshot and all applicable notices remain intact; this task adds no original ZIP, print PDF or unverified asset.

## Verification

```text
python scripts/content_bundle.py --write
  PASS: initial_snapshot; sha256:1c9230e07de21acff25524fd2ec3dc2993bef44e900a55158bcd902be91c23b6
python scripts/content_bundle.py --check
  PASS: same bundle and generated records
python scripts/content_bundle.py --test-migrations
  PASS: no schema migrations registered; no migration tests were required
python -m pytest scripts/test_content_bundle.py scripts/test_ci_configuration.py -q -p no:cacheprovider
  PASS: 24 tests
UV_PROJECT_ENVIRONMENT=/tmp/cna-upstream-venv UV_CACHE_DIR=/tmp/cna-uv-cache uv run --locked --all-groups python -m pytest ../../scripts -q -p no:cacheprovider
  PASS: 125 repository tests
ruff check --isolated scripts/content_bundle.py scripts/test_content_bundle.py scripts/test_ci_configuration.py
  PASS
ruff format --isolated --check scripts/content_bundle.py scripts/test_content_bundle.py scripts/test_ci_configuration.py
  PASS
```

Tests freeze an independent small-fixture hash, vary file creation order, reject source tampering and missing notices, exercise a one-file manifest diff, prove old manifests remain byte-identical after updates, fail a schema bump without a tested migration, verify registered migration test files are routed through the migration-test entry point, and verify failed updates leave current/history records untouched. Initial snapshots report that prior-manifest retention is not applicable.

Synthetic compatibility controls modify only `tmp_path` fixtures: the exact CI command `python scripts/content_bundle.py --check` returns exit 1 for a changed bundle pair classified incompatible, with the machine-readable report naming both bundle IDs and the disposition; after the same pair is classified compatible with evidence and a registered test, the exact command returns exit 0. An unreviewed pair is also blocked. The current pinned real bundle remains an initial snapshot with an empty compatibility registry.

Exact-SHA [Actions run 47300175271](https://github.com/Thomas-Austad/cna-main/actions/runs/47300175271) passed both Ubuntu and Windows on commit `6734e6949e5171b4a369fce472cb4540331350e0`. It includes the source, rights, data, map, trace, test, UI-build, bundle-check and migration-test gates. The repository reported `private`, default branch `main`, and unprotected `main`; the commit was a verified fast-forward from `b18af7429f1db3f36b742e8c19c225811904e377`.

## Limits

The repository does not yet implement a runtime save format or a loader that opens an older bundle. This checkpoint records stable bundle identities and retains manifests/provenance in Git history; it does not claim that existing game saves can be loaded or migrated. P01-10 remains open until the save/runtime integration defines and consumes the bundle ID. The migration report is a source/version inventory, not approval of a game-rule interpretation, license, title, or external distribution.
