# P01-07 schedule source catalog

Issue: https://github.com/Thomas-Austad/cna-main/issues/14

## Source pin and independent expected values

- The catalog reads the verified `vendor/cna` snapshot at commit `c8769224721feb252cef530a2099cb44efbd6f28`, tree `56bfb4f6a5a89e1452e89a640347029765749c4a`. It checks the source and schema SHA-256 values against `docs/evidence/P00-02-source-file-hashes.csv` and the existing 78-table manifest before writing.
- Selected tables are `reinforcement-schedule`, both air reinforcement schedules, `calendar`, `pilot-arrival`, `cw-production`, `axis-replacement-pool`, and the reference `aircraft-characteristics` table. The OA catalogs provide the land-unit reference set.
- Independent counts and source-table hashes were frozen in `docs/evidence/P01-07-schedule-golden.json` before catalog verification. Fixture SHA-256: `42474da469c00a8e3118c63ef54b747c776f731c99c22303919ab17f0c183efb`.
- Timing interpretations are pinned to `rules/20-sequence-of-play.md`, `rules/70-organisation.md`, `rules/90-special.md`, `rules/air/10-aircraft-and-sgsus.md`, rulings R-100 and R-115, R-154–R-157, and erratum E-014. The unchanged vendor files remain the authority; no source table was edited.

## Normalization and cross-reference contract

- Calendar: all 111 turns are contiguous four-week sequences from GT 1 (September III, 1940) through GT 111 (January I, 1943). Each turn keeps the source row and adds the same year/month/week as normalized date fields.
- Land schedule: 278 rows (245 arrivals, 33 withdrawals; 165 Commonwealth and 113 Axis). Each row preserves original Game-Turn/OpStage, normalized calendar date, side, nation codes from unit IDs, and its stable source-row ID. All 432 `units`, 15 `less`, and five `hq_only` references resolve against the pinned OA records. The 11 `transport_from` stage references across eight rows each resolve to an earlier withdrawal event. `pick.fills` remains a source selection label, not an invented unit ID.
- Aircraft schedule: 56 period rows contain 299 Commonwealth arrivals, 23 Commonwealth withdrawals and 286 Axis arrivals. Every supplied `aircraft_id` resolves to the pinned aircraft table. The side remains `cw` or `axis`; an explicit source nation (`german`/`italian`) is retained beside its normalized `de`/`it` code. Where no nation or OpStage is printed, the catalog records it as missing rather than inferring one.
- Pilot tables: Commonwealth and Italian month ranges run from 1940-11 through 1942-10; the German range runs from 1941-03 through 1942-10. Each preserves its 11 two-dice result rows; the fixed Marseille entry remains at GT 29. Month ranges are joined to the pinned calendar.
- Production: the full source tables are retained in the generated catalog: 41 Commonwealth entries (6 truck, 11 infantry, 24 chart) and 46 Axis entries (3 truck, 23 German, 20 Italian). They are chart data, not resolved production actions.
- Exactly-once execution is not claimed. Stable catalog event IDs prepare for a runtime ledger, while phase execution and transactional deduplication remain pending P02-05 (#22), P02-07 (#24), and P02-10 (#27). The catalog is not consumed by a game runtime.

## Changed files

- `scripts/schedule_manifest.py`: source hash and schema validation, cross-table references, calendar normalization, schedule event IDs, explicit phase/source timing, deterministic and atomic generation.
- `scripts/test_schedule_manifest.py`: independent golden comparison; 111-turn calendar boundaries; positive land/air/pilot/production catalog checks; unknown unit and aircraft references; invalid transport back-reference; missing and tampered source failure; atomic output preservation; deterministic generation/check.
- `docs/data/schedule-manifest.json`: generated data artifact, SHA-256 `064a044e76c423212c385b9e704aace5bedffc3df4764b465eae672668be9345` (794,944 bytes).
- `.github/workflows/ci.yml` and `scripts/test_ci_configuration.py`: schedule catalog check and tests run after the locked source dependencies are installed on both Ubuntu and Windows.
- `docs/planning/Rule_Traceability_Register.csv`: relevant schedule/calendar/pilot/production case rows link to the import and evidence, while every rule remains `unassessed`.
- `docs/agent/PROGRESS.md`: exact #13 CI/closure and current partial #14 state.

## Local verification

Commands run in the isolated locked `vendor/cna` environment; its virtualenv was placed under `/tmp` to keep `vendor/cna` byte-for-byte pinned:

```text
python scripts/cna_backlog.py verify-source
  PASS: 1,587 files / 10,021,050 bytes match the pinned commit and tree
uv run --locked --all-groups python -m pytest ../../scripts/test_schedule_manifest.py -q -p no:cacheprovider
  PASS: 6 passed
UV_PROJECT_ENVIRONMENT=/tmp/cna-upstream-venv UV_CACHE_DIR=/tmp/cna-uv-cache uv run --locked --all-groups python -m pytest ../../scripts -q -p no:cacheprovider
  PASS: 115 passed in the combined P01-07/P01-08 checkpoint
python ../../scripts/schedule_manifest.py --check
  PASS: schedule-manifest --check: OK
uv run --locked --all-groups python tools/check_data.py
  PASS: 0 errors
uv run --locked --all-groups python ../../scripts/table_manifest.py --check
  PASS: 78 validated tables
uv run --locked --all-groups python ../../scripts/errata_overlays.py --check
  PASS: 7 tables / 7 errata
uv run --locked --all-groups python ../../scripts/oa_manifest.py --check
  PASS
uv run --locked --all-groups python ../../scripts/scenario_manifest.py --check
  PASS
uv run --locked --all-groups python tools/map_build.py --check
uv run --locked --all-groups python tools/map_seams.py --check
uv run --locked --all-groups python tools/map_render.py --check
  PASS: all three map checks
uv run --locked --all-groups python tools/check_coverage.py --sections 1-65
  PASS: 1,736 / 1,736 (1,572 primary, 164 omitted, 0 uncovered)
UV_PROJECT_ENVIRONMENT=/tmp/cna-upstream-venv UV_CACHE_DIR=/tmp/cna-uv-cache uv run --project vendor/cna --locked --all-groups python -m ruff check --isolated scripts/schedule_manifest.py scripts/test_schedule_manifest.py scripts/test_ci_configuration.py scripts/test_table_manifest.py scripts/spi_trace_audit.py scripts/test_spi_trace_audit.py
  PASS: all checks passed
UV_PROJECT_ENVIRONMENT=/tmp/cna-upstream-venv UV_CACHE_DIR=/tmp/cna-uv-cache uv run --project vendor/cna --locked --all-groups python -m ruff format --isolated --check scripts/schedule_manifest.py scripts/test_schedule_manifest.py scripts/test_ci_configuration.py scripts/test_table_manifest.py scripts/spi_trace_audit.py scripts/test_spi_trace_audit.py
  PASS: all changed audit files formatted
```

## Pending and limits

- P01-07 is partially complete. The import and validation slice is reviewable; issue #14 remains open because event firing exactly once at each designated runtime phase has not been implemented or tested. The clock/phase engine and transaction ledger are required for that acceptance.
- The owner-approved P00-07 target-PC benchmark and performance-budget measurements remain deferred to P11-10/G11 and unverified. No PC access, script, benchmark or hardware result was used. The exact stack, private local-only shell, cloud build and cloud browser smoke are already recorded; #7 remains only a tracker for the deferred measurement and does not block private implementation.
- P00-05 (#5) remains open for human rights/title/distribution review before any external release; no legal clearance, title approval, asset approval or release authorization is claimed. Its pending pre-release review does not block private source-data engineering.
- Exact-SHA CI and the GitHub issue comment are pending for the new commit. Do not close #14 on this catalog-only checkpoint.
