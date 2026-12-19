# P07-01 conditional opening reserve candidate

Issue: https://github.com/Thomas-Austad/cna-main/issues/86

## Baseline and source

- Baseline: public `main` `e9ada93332d2a0e9ac2741e718a001896a2c7d5e`.
- The verified selected source is the pinned `scenario:grazianis-offensive`, `land-only` bundle. Its directly authored Axis special row for §60.31 declares two Autoblinda 40 recce TOE points and both alternatives: attaching one point to each of two different units regardless of normal composition limits, or placing both at Tobruk as trained, fuelled replacement points.
- The producer requires exactly one matching source row and exact supported form, verifies the scenario bytes against the content-bundle ledger, and resolves the single named Tobruk cell through the bundle-bound place and map catalogs. Scenario, place and map provenance are carried in the candidate. The map cell is separately returned by `verify-hotseat --resolve-map-cells`.
- No recipient-unit branch was inferred. The attachment branch remains unresolved because the current verified opening unit state does not establish two eligible recipient identities.

## Delivered behavior

The source-bound hotseat producer emits schema v7 with a typed `conditional_opening_reserve_candidates` entry for this eligible selection. It records the owner, recce class, point count, named place and resolved map cell, trained/fuelled flags, both source alternatives, and source pointers and digests. It is `conditional`, `unresolved`, and inactive; no branch is selected. It is not an initial supply unit or available stock. The contract remains partial and Start-ineligible.

The compiled runtime re-runs the source verifier, checks the map cell and terrain against the verified map result, persists the candidate in the immutable session policy, and compares it against the contract on open. The authorized Axis side view shows the candidate and alternatives; the Commonwealth side view does not contain its identity, location, equipment or source details. The client parser accepts only the versioned v3 shape and rejects another side or malformed state.

Contract v6 remains accepted without the new candidate field; the existing v5 and earlier compatibility paths remain covered. No migration changes prior save contents.

## Verification

- `python3 scripts/setup_contract.py produce-hotseat --scenario scenario:grazianis-offensive --mode land-only --out /tmp/cna-reserve-contract.json` — produced the source-bound candidate.
- `python3 scripts/setup_contract.py verify-hotseat --scenario scenario:grazianis-offensive --mode land-only --contract /tmp/cna-reserve-contract.json --resolve-map-cells --json` — verified the candidate and map cell.
- A reconstructed v6 contract verified through the compatibility path; the current producer/verifier and test suite cover v6 shape without candidate data.
- `cargo test --manifest-path runtime/Cargo.toml --locked --offline --test source_bound_session compiled_hotseat_records_both_sides_under_one_scenario_mode_and_bundle -- --exact --nocapture` — 1 passed using the compiled runtime entry point and separate process opens.
- `cargo test --manifest-path runtime/Cargo.toml --locked --offline` — 28 passed, including source-bound contract, replay, privacy and migration tests.
- `.venv/bin/python -m pytest -q scripts/test_setup_contract.py` — 25 passed.
- `node --test client/test/hotseatSideView.test.mjs` — 7 passed.
- `cargo fmt --manifest-path runtime/Cargo.toml --all -- --check`, `cargo clippy --manifest-path runtime/Cargo.toml --locked --offline --all-targets -- -D warnings`, and `git diff --check` — passed.
- The production client build was not run locally. Exact-SHA Actions run `50478925077` exposed a Ruff-format failure on Windows for `scripts/setup_contract.py`; pinned Ruff `0.17.3` formatting was applied and the setup-contract tests and Ruff checks passed locally. Ubuntu was still running at this evidence revision. The formatting follow-up requires a fresh exact-SHA Windows/Ubuntu run.

The compiled regression rejects altered owner, count, trained/fuelled/active flags, selected branch, location, source digest and removed alternative, and verifies save bytes remain unchanged. It confirms the candidate is not inserted into initial supply, the other side sees no candidate details, and Start remains blocked.

## Limits

This is source-derived conditional setup state, not execution of §60.31. Neither alternative can yet be selected. The attachment recipient identities are unresolved, and the Tobruk reserve has not been activated as a spendable replacement pool. The work does not implement replacement training, attachment effects, a complete initial roster, Start, a full scenario, or playability. §60.31 remains unassessed in the rule traceability register.
