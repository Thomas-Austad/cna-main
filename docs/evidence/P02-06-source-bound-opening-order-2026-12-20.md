# P02-06 — Source-bound opening order authority

## Scope and source

The source adapter now binds the first stage's initiative holder and the later first/second declaration to the verified scenario and module selection. It does not start the session or choose an order for a player.

- Graziani's Offensive scenario section §60.6 says the Italian side holds initiative for all of Game-Turn 1. The pinned `vendor/cna/data/scenarios/grazianis-offensive.json` directly declares `initiative.side=axis` through Game-Turn 1, OpStage 3, and its opening position is Game-Turn 1, OpStage 1.
- Land Rules §7.11–7.16 and the Land sequence outline §5.2 say the initiative holder chooses Player A (first) or Player B (second) at the start of each stage. Player A/B are stage positions, not permanent faction identities.
- The source resolver reads the selected scenario through the verified content-bundle ledger. It emits holder, opening stage, fixed-through stage and `/initiative` provenance bound to the exact scenario, mode, contract digest, source file digest and bundle ID. Unsupported or inherited declarations remain unverified.

## Runtime behavior

- `SessionPolicy::from_verified_setup_hotseat` derives its first-choice actor from the verified initiative holder. The saved source contract already binds scenario, mode, source digest and bundle; no save schema field or caller-supplied authority was added.
- `source-hotseat-choose-order` re-verifies the same source contract and calls the existing durable `apply_first_order_choice` path with the player's explicit actor and `first|second` selection.
- The source-bound setup remains partial and Start-ineligible. The choice command cannot record either order before Start. It does not advance the game or claim later-stage initiative handling.

## Verification and limits

- `cargo test --manifest-path runtime/Cargo.toml --locked --offline --test source_bound_session compiled_source_hotseat_binds_opening_initiative_but_keeps_order_choice_dormant -- --exact --nocapture` — passed (**1 passed**). The compiled real Graziani Land-only path reports Axis as holder at GT1/OS1 through GT1/OS3, preserves the unmade decision across a separate-process reopen, and rejects both first and second choices before Start plus a wrong-side attempt without changing save bytes.
- `cargo test --manifest-path runtime/Cargo.toml --locked --offline` — passed (**33 tests** across the runtime and integration suites; 0 failed).
- `cargo fmt --manifest-path runtime/Cargo.toml --all -- --check`, `cargo clippy --manifest-path runtime/Cargo.toml --locked --offline --all-targets -- -D warnings`, and `cargo run --manifest-path runtime/Cargo.toml --locked --offline --bin cna-headless -- --self-test` — passed. `python3 -m py_compile scripts/setup_contract.py scripts/test_setup_contract.py`, `python3 scripts/traceability.py validate`, `python3 scripts/spi_trace_audit.py --check`, `python3 scripts/rights_inventory.py validate`, and `git diff --check` — passed. The trace-register assessment was updated to partial for the opening authority only; the SPI golden's normalized-register digest was refreshed while its 1,736-case counts and source badges stayed unchanged.
- `/tmp/cna-ci-venv/bin/python -m pytest scripts/test_setup_contract.py -q -p no:cacheprovider` — passed (**29 passed**); `/tmp/cna-ci-venv/bin/python -m pytest scripts/test_table_manifest.py -q -p no:cacheprovider` — passed (**4 passed**). Ruff lint and format checks passed for `scripts/setup_contract.py`, `scripts/test_setup_contract.py` and `scripts/test_table_manifest.py`. These reused already-installed pinned CI tools; no packages were installed.
- The positive source-bound first/second event was not recorded: the real contract remains Start-ineligible. The toy-path integration still covers both choices and replay; no real Start, turn advancement, or playable scenario is claimed. Hosted Windows/Ubuntu checks remain required on the final public commit.
