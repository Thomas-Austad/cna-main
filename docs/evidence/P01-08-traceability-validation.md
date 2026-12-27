# P01-08 SPI coverage and traceability audit

- Issue: https://github.com/Thomas-Austad/cna-main/issues/15
- Source snapshot: `vendor/cna` at `c8769224721feb252cef530a2099cb44efbd6f28`, tree `56bfb4f6a5a89e1452e89a640347029765749c4a`.
- Independent fixture: [`P01-08-spi-golden.json`](P01-08-spi-golden.json), SHA-256 `4af0f5a960514882e8a85428eb22764eb37ec013972df8a8a223cc244c28b898` after the 2026-12-27 trace-register metadata refresh.
- The fixture fingerprints normalized parsed register rows so Windows CRLF checkout conversion does not change the result.

## Verified source coverage

The source-derived case list contains 1,736 IDs. The upstream coverage checker and the independent golden fixture show 1,572 cases with a primary `::: spi` badge, 164 omitted cases with reasons, 39 valid `::: spi-ref` tokens across 36 IDs, zero duplicate primary badges and zero uncovered cases. Ten IDs have both a primary and an omission badge; primary coverage takes precedence in the register, while the omitted badge and reason remain represented by the upstream source and badge-input hash.

Every trace row matches its selected source badge location. The register has one unique row for each case and now includes `module`, `requirement_kind`, and `rule_version`, in addition to its implementation status, tests, ruling/errata and evidence columns. `module` names the source domain (`core`, `air`, `logistics`, or `scenarios`), not a selected runtime owner. `rule_version` is the exact pinned vendor source snapshot. `implementation_status` remains `unassessed` for all cases; this audit does not claim any rule behavior is implemented.

The register fingerprint uses canonical parsed rows rather than checkout bytes, so Windows CRLF conversion does not alter the audit. A regression test rereads identical rows from a CRLF CSV.

## Individual omission review

All 164 omission rows have a reason tied to a source path and line and an explicit content-level category:

| Category | Cases | Treatment |
|---|---:|---|
| Covered elsewhere | 135 | The omitted source text points to material restated in another section. This is not evidence that the behavior has been implemented in software. |
| Documentary | 14 | Editorial context, commentary, terminology, headings, or inventory material that does not describe a new game action. |
| Digital UI or reporting | 14 | Source descriptions of physical components or role-based record sheets that need an appropriate digital presentation or report. |
| Source data blocked | 1 | Case `20.67`: the Axis Replacement Point Type Limitations Chart is missing from the pinned source scan. Its values remain unfilled. |

These labels classify source content and identify follow-up work. They do not sign off on game behavior, resolve any rights question, or waive a source-data blocker.

## Commands and results

From the repository root:

```text
python scripts/spi_trace_audit.py --check
  PASS: 1736 cases; 1572 primary; 164 classified omissions; 39 references; 0 unclassified.
python scripts/traceability.py validate
  PASS: 145 task/issue links; 1736 source cases (1572 restated, 164 omitted).
python scripts/rights_inventory.py validate
  PASS: 25 components; 7 tracked/proposed assets reviewed. This check does not grant rights.
python scripts/cna_backlog.py verify-source
  PASS: 1587 source files / 10021050 bytes match the pinned commit and tree.
```

From `vendor/cna` using the locked environment:

```text
UV_PROJECT_ENVIRONMENT=/tmp/cna-upstream-venv UV_CACHE_DIR=/tmp/cna-uv-cache uv run --locked --all-groups python -m pytest ../../scripts -q -p no:cacheprovider
  PASS: 115 passed
UV_PROJECT_ENVIRONMENT=/tmp/cna-upstream-venv UV_CACHE_DIR=/tmp/cna-uv-cache uv run --locked --all-groups python tools/check_coverage.py --sections 1-65
  PASS: 1736 / 1736 (1572 primary, 164 omitted, 0 uncovered)
```

Ruff lint and formatting passed for the changed audit and schedule scripts. The root CI workflow now runs the frozen badge audit on both Windows and Ubuntu and includes the audit's positive and negative tests.

### 2026-12-27 trace-register metadata refresh

The `normalized_trace_register_rows` input digest was refreshed after adding
the exact pre-Matruh v10 replay test and evidence path to the 59.2 and 60.31
trace rows. The audit's source pin, badges, source case count and coverage
summary are unchanged: 1,736 cases, 1,572 primary, 164 omitted, 39 references,
and zero unclassified cases. The current audit passes against the refreshed
golden.

## Status and limits

- This audit satisfies the traceability inventory slice and is reproducible from a clean checkout. It does not implement or test game rules.
- P01-07 (#14) remains open. Its schedule catalog is a source-only import; exactly-once runtime execution is pending clock/phase/transaction work in P02-05 (#22), P02-07 (#24), and P02-10 (#27).
- P00-07 target-PC measurements and budgets remain deferred and unverified. No target computer was accessed or benchmarked.
- P00-05 (#5) remains a human pre-release rights/title/distribution gate. No legal clearance or external-release authorization is claimed.
- Initial exact-SHA [Actions run 47293260057](https://github.com/Thomas-Austad/cna-main/actions/runs/47293260057) passed on Ubuntu but failed on Windows because the first version fingerprinted raw CSV bytes. The code now fingerprints normalized parsed rows and includes the CRLF regression test. Corrective commit `b18af7429f1db3f36b742e8c19c225811904e377` passed exact-SHA [Actions run 47293987809](https://github.com/Thomas-Austad/cna-main/actions/runs/47293987809) on Ubuntu and Windows; issue #15 was closed after the run.
