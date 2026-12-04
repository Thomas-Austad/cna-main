# P01-06 scenario import and inheritance validation

Issue: https://github.com/Thomas-Austad/cna-main/issues/13

## Source and expected values

- Pinned upstream source: commit `c8769224721feb252cef530a2099cb44efbd6f28`, tree `56bfb4f6a5a89e1452e89a640347029765749c4a`. The clean-checkout CI gate verifies all 1,587 vendored files (10,021,050 bytes) against this pin before it runs the catalog.
- Scenario source files are `vendor/cna/data/scenarios/*.json`, validated with `scenario.schema.json` and `common.schema.json`. Reference IDs come from the pinned OA sheets, map hexes/hexsides/places, aircraft and fixed-air tables, Commonwealth off-map bases, and weapon table. The 17 hashed validation inputs are emitted with the catalog. The rule source `vendor/cna/rules/scenarios/00-reading-scenarios.md` has SHA-256 `a175c00bbbac25851bef07b6417444cb9136ff933a261191854585411bb4ffd0`.
- Independent expected values were frozen in `docs/evidence/P01-06-scenario-golden.json` before implementing the resolver. It enumerates all nine scenario IDs and parents, source file hashes, start/end/group values, provided blocks, inheritance chains, block provenance, resolved scenario hashes and deployment counts. Scenario and validation-input hashes are cross-checked against the P00-02 source-file ledger. Golden SHA-256: `55bb121a0bec9a6193160ad0f3115c1697c9ba3614cd6352d8e73341449d93cd`.

## Merge and validation contract

The catalog records the merge contract in its output:

- Each child retains its own metadata; parent `id`, `name`, `group`, `sources`, `start`, `end` and `notes` do not flow into the child.
- Missing top-level setup blocks inherit as whole values. An authored `initiative`, `construction`, `victory` or `abstractions` block replaces the parent block as a whole.
- `axis` and `cw` side maps inherit; each authored side-level block replaces the parent's complete block. Lists are never concatenated and nested dictionaries are never deep-merged.
- A normalized scenario must have the required core blocks, both sides and a deployment block on each side. Missing parents, cycles, incomplete setup, invalid time order, schema failures and unresolved references produce actionable errors. Generation validates before atomically replacing an output.

This is source normalization and reference validation only. The nine scenarios produce nine resolved setups (five derived; maximum inheritance depth one), with 703 deployment entries total. Italian Campaign inherits the Graziani setup. The Long Retreat inherits unaffected deployment blocks from The Last Chance and replaces its authored victory, reinforcement and Axis special blocks as wholes. The output records provenance for inherited and replaced blocks. No runtime consumes the catalog yet (`runtime_consumer: null`); no gameplay rules are implemented or declared covered.

## Changed files

- `scripts/scenario_manifest.py`: schema-validates the exact nine pinned scenario files, validates referenced source IDs, resolves inheritance deterministically, records input/source hashes and block provenance, and writes/checks the generated artifact atomically.
- `scripts/test_scenario_manifest.py`: independent golden and ledger comparisons; whole-block replacement fixtures; all-nine completeness; unknown unit, formation, place, hex, hexside, aircraft, facility and weapon references; unknown parent, cycle and time-order cases; missing core setup; CLI determinism, stale-output safety, and missing/tampered/malformed-input preservation.
- `docs/data/scenario-manifest.json`: deterministic 703,077-byte normalized catalog, SHA-256 `ebd8c21ab953848170df02ace93003a2107c42d66f4ec4db6ae865def1d68b46`.
- `.github/workflows/ci.yml` and `scripts/test_ci_configuration.py`: catalog freshness and tests run after locked upstream dependencies are installed, on both Ubuntu and Windows.
- `docs/planning/Rule_Traceability_Register.csv`: case 59.12 points to this source catalog and evidence while retaining `implementation_status=unassessed`; this is not gameplay or rule-fidelity coverage.

## Local verification

Commands run against the tracked vendor tree in the cloud workspace:

```text
python scripts/scenario_manifest.py --check
  PASS: scenario-manifest --check: OK
python -m pytest scripts/test_scenario_manifest.py -q -p no:cacheprovider
  PASS: 10 passed
python -m pytest scripts/test_ci_configuration.py -q -p no:cacheprovider
  PASS: 12 passed
python -m pytest scripts/test_cna_backlog.py scripts/test_cna_source_import.py scripts/test_engine_reuse_audit.py scripts/test_issue_traceability.py scripts/test_rights_inventory.py scripts/test_ci_configuration.py scripts/test_product_scope.py scripts/test_project_gates.py scripts/test_run_upstream_tests.py scripts/test_map_pipeline.py -q -p no:cacheprovider
  PASS: 60 passed
python scripts/cna_backlog.py verify-source
  PASS: 1,587 source files / 10,021,050 bytes match the pinned commit and tree
python -m ruff check --isolated <CI audit-tool file list>
  PASS: all checks passed
python -m ruff format --isolated --check <CI audit-tool file list>
  PASS: 23 files already formatted
vendor/cna: python tools/check_data.py
  PASS: check_data: OK (0 errors)
python scripts/table_manifest.py --check
  PASS: table_manifest: OK (78 validated tables)
python scripts/oa_manifest.py --check
  PASS: oa-manifest --check: OK
vendor/cna: tools/map_build.py --check data; tools/map_seams.py --check; tools/map_render.py --check
  PASS: all three checks exited 0
vendor/cna: tools/check_coverage.py --sections 1-65
  PASS: 1,736 / 1,736 cases (1,572 primary, 164 omitted, 0 uncovered)
python scripts/traceability.py validate; python scripts/rights_inventory.py validate; python scripts/cna_backlog.py validate
  PASS: 145 linked tasks / 1,736 cases; 25 rights components / 7 assets reviewed; 145 drafts valid
```

The focused tests copy the tracked source data to temporary directories for negative cases; they do not read the earlier scratch extraction. The CLI generation/check path succeeds on a full copied data tree. Missing, tampered and invalid UTF-8 inputs exit nonzero without a traceback or changing a seeded prior output.

## Pending and limits

- Implementation commit `79d7ea24f527d99089c07f363ea73e70c3a825eb` passed exact-SHA [Actions run 47285315266](https://github.com/Thomas-Austad/cna-main/actions/runs/47285315266), and evidence follow-up `2cdd97ff7dd6ea147d7feea0e4359c579d812680` passed exact-SHA [Actions run 47285906808](https://github.com/Thomas-Austad/cna-main/actions/runs/47285906808), each on Ubuntu and Windows. Issue #13 was closed after the evidence commit passed.
- The schedule importer is a later task; this catalog does not fire events. No runtime behavior, final phase-gate pass, rights/title clearance or external-use decision is claimed.
- P00-05 (#5) remains the mandatory human pre-release review. Target-PC performance measurement remains deferred to P11-10/G11 and unverified; no target-PC access, script or benchmark was used.
