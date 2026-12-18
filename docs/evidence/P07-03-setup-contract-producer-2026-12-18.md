# Partial setup-contract producer — 2026-12-18

## Scope

This is a source-neutral producer and verifier for contract schema v1, an
incremental support slice for P07-03/#88 and issue #86. The current version
accepts one directly authored deployment row containing exactly one typed unit
reference and exactly one fixed hex. It derives the requirement from the
validated scenario catalog and the selected row's original source bytes, then
binds the result to the current validated content bundle and source pin.

The contract is intentionally marked `complete: false` and
`start_eligible: false`. It does not validate the scenario's entire roster,
player choices, terrain, stacking, timing, game rules, or any runtime save. It
does not unlock Start or satisfy #86/#88 acceptance.

## Validation boundary

Production commands first verify the pinned source tree, current content-bundle
ledger and immutable manifest, scenario catalog and generated-catalog freshness.
They then cross-check the selected scenario's catalog source hash and exact
ledger path/size/hash, require matching scenario and bundle source pins, and
compare the directly authored deployment row with its resolved catalog row.
Contract verification regenerates the entire canonical result from explicit
scenario, side and deployment-index arguments; it does not trust embedded
requirements, source digests, or a caller-provided readiness value. Unsupported
or inherited rows fail closed. Contract output is written outside the checkout
and is not committed.

## Synthetic tests

`scripts/test_setup_contract.py` uses invented scenario, unit, hex and source
fixture values only. It covers deterministic production, exact recomputation,
edited requirements even when resealed, mismatched selection, changed source
bytes, a substituted source path, a missing ledger row, a tampered ledger hash,
source-pin mismatch, inherited rows, unsupported multi-unit/multi-hex/alternate-
placement shapes, attempted Start promotion, and duplicate JSON keys. A
synthetic-only test also drives the CLI `produce` and `verify` commands and
confirms a forged requirement is rejected.

Run the source-bound CLI from the pinned upstream environment, substituting an
explicit validated scenario ID, side and zero-based deployment index, and a
destination outside the checkout:

```sh
cd vendor/cna
uv run --locked --all-groups python ../../scripts/setup_contract.py produce \
  --scenario <validated-scenario-id> --side <axis-or-cw> \
  --deployment-index <zero-based-index> --out <outside-checkout-path>
uv run --locked --all-groups python ../../scripts/setup_contract.py verify \
  --scenario <same-validated-scenario-id> --side <same-side> \
  --deployment-index <same-zero-based-index> --contract <contract-path>
```

## Local verification

- `uv run --with-requirements requirements-ci.txt python -m pytest scripts/test_setup_contract.py scripts/test_ci_configuration.py -q -p no:cacheprovider` — **27 passed**.
- The exact root CI-selected Python test list in `.github/workflows/ci.yml`, including `scripts/test_setup_contract.py` — **107 passed**.
- Ruff lint passed for the full CI audit-script set; Ruff format check passed for all **33** listed audit scripts and tests. Focused Ruff lint/format also passed after the final test change.
- `python scripts/cna_backlog.py verify-source`, `python scripts/traceability.py validate`, `python scripts/spi_trace_audit.py --check`, `python scripts/scenario_manifest.py --check`, `python scripts/content_bundle.py --check`, `python scripts/rights_inventory.py validate`, and `python scripts/cna_backlog.py validate` passed. Content migration and compatibility test commands reported no registered cases. `git diff --check` passed.
- A supplemental disposable CLI smoke against the current validated catalog
  produced, verified, and rejected a tampered contract. It printed no selected
  row and removed the source-derived contract and tampered control afterward.

Exact-SHA Windows/Ubuntu CI is required after publication. No result for that
commit is claimed until observed.

## Limitations

This is a producer/validator, not the runtime setup-contract adapter. The
existing session path still does not consume this contract or source-bind a
real scenario. Synthetic tests establish the contract rules but not a playable
scenario, legal placement, G2, or full issue acceptance. #86 remains open.
