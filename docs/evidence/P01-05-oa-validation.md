# P01-05 organization-sheet import and validation — 2026-12-04

## Source and independent expectations

- Source pin: commit `c8769224721feb252cef530a2099cb44efbd6f28`, tree `56bfb4f6a5a89e1452e89a640347029765749c4a`. The verified vendor tree is checked in `vendor/cna`; CI's source-tree verifier confirms it before running this catalog.
- The frozen independent fixture is `docs/evidence/P01-05-oa-golden.json`. It records SHA-256 for the three nation OA sheets and five validation tables, all 1,024 sorted unit IDs, formation and per-nation counts, special-record IDs, null-code IDs, arrival categories, and relationship totals. The hashes are independently cross-checked against `docs/evidence/P00-02-source-file-hashes.csv`.
- Generated catalog: `docs/data/oa-manifest.json`, 1,355,629 bytes, SHA-256 `ea043c77e040cf1c7f82f8eabda7104322246732637f5f23e4f2198f5b4aacfe`. The frozen source fixture is 32,660 bytes, SHA-256 `844f81efa21cba7e34c81ff7dd6539af55e090f62f6aecaf6cc9d09b5b6855d6`.
- Source totals: 88 formations and 1,024 records (CW 438, DE 150, IT 436). The records contain 688 parent references, 4 replacement references, 2 assignment references and 25 shift records.
- The catalog preserves each unit payload exactly as written, sorts the output by stable unit ID, keeps formation and source citations, and records validation-table file hashes. It does not apply defaults. The output explicitly says `runtime_consumer: null`; this is a validated source catalog, not a game runtime or a rules implementation.

## Arrivals and exceptional records

Every required OA `arrives` field is preserved in its original form and validated by the pinned `oa.schema.json`/`common.schema.json` contract: `deployed`, an in-range game-turn/operations-stage pair, or `null` when the sheet prints no arrival. Frozen counts are CW 66 deployed / 367 scheduled / 5 not printed; DE 0 / 142 / 8; IT 217 / 218 / 1. These are OA-sheet values. Schedule discrepancies are explicitly recorded in the pinned reinforcement schedule and are not silently reconciled by this importer; schedule integration is P01-07.

The five special records remain distinct from ordinary TOE units: commander `unit:de:rommel`, raiders `unit:cw:lrdg-1`, `unit:cw:lrdg-2`, `unit:de:dsa`, and blockship `unit:it:the-san-giorgio`. Fourteen null ID codes are preserved verbatim and enumerated in the golden fixture; the five special records have separate schema shapes, and the other absent printed codes are not guessed. The one non-weapon TOE string, Italian `vv` on `unit:it:recam-hq`, is retained as a documented non-weapon ID code with the exact note from `weapon-systems.json`; no weapon mapping is invented.

Parent, assignment, replacement, shift and attached-unit references must resolve. Fill and partial-fill slots must exist in the formation organization tables; organization and attachment parent keys must exist for that nation; characteristics and weapon aliases must resolve to their source rows. The data files are not modified.

## Reproducible checks

From `vendor/cna` after the locked upstream environment is installed:

```sh
uv run --locked --all-groups python ../../scripts/oa_manifest.py --check
uv run --locked --all-groups python -m pytest ../../scripts/test_oa_manifest.py -q -p no:cacheprovider
uv run --locked --all-groups python ../../scripts/table_manifest.py --check
uv run --locked --all-groups python -m pytest ../../scripts/test_table_manifest.py -q -p no:cacheprovider
```

The OA tests compare the generated catalog against the frozen IDs, source hashes, table hashes, source relationships, arrivals and special records. Invalid arrivals, duplicate or wrong-nation IDs, unknown characteristics/fill/weapon values, dangling references, malformed shifts, conflicting replacement targets, changed `vv`, unknown schema fields and a missing nation file fail. Failure tests seed an existing output and verify it remains byte-for-byte unchanged; missing input does not create a catalog. Repeated generation is byte-identical and `--check` rejects a stale artifact.

Local cloud checks on the pinned source: `tools/check_data.py` returned `check_data: OK (0 errors)`; the table manifest check passed for all 78 tables; the OA manifest check returned `oa-manifest --check: OK`; OA tests **15 passed**; table-manifest tests **4 passed**; all three map check entry points returned success; and the root CI-selected suite passed **59 tests**. Ruff lint passed; formatting was corrected and rechecked before commit.

CI runs the catalog check and tests only after `uv sync --locked --all-groups`; it also verifies the pinned source tree and runs the upstream data validator first. Implementation commit `c14994980cae0fa36601abb87cf7e8dd2fded269` passed exact-SHA [Actions run 47281245135](https://github.com/Thomas-Austad/cna-main/actions/runs/47281245135) on Ubuntu and Windows. Both jobs passed source verification, Python lint/format, root tests, upstream data validation, the 78-table catalog tests, the OA catalog check and 15 OA tests, map/coverage/tamper checks, upstream tests and the UI build. Evidence follow-up commit `2555166443bd20719ded2bd20f052cf05a47910d` passed exact-SHA [Actions run 47281888399](https://github.com/Thomas-Austad/cna-main/actions/runs/47281888399) on both platforms; issues #11 and #12 were closed after its pass.

## Limits and status

- The catalog does not yet feed the runtime; runtime consumption is a later implementation task.
- The source-documented `vv` value is not an unresolved weapon reference: it is explicitly identified in the source table note as an ID code in a weapon field. No other unknown TOE name is accepted.
- The output does not decide game rules, historical interpretation, rights/title, or external distribution. P00-05 (#5) remains the mandatory human pre-release rights/title/distribution gate. The owner-deferred target-PC benchmark remains unverified and is not a private-development prerequisite.
