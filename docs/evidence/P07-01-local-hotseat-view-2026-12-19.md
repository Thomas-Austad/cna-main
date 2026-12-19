# P07-01 side-scoped local hotseat view

Issue: https://github.com/Thomas-Austad/cna-main/issues/86

## Scope and source decision

Baseline: public `main` `ce800c03847432f157d22cc61c3207d2125082b9`, whose exact-SHA Windows and Ubuntu run `50445317585` passed.

The requested terrain predicate for a fixed opening placement was not implemented. The setup rules in `vendor/cna/rules/scenarios/00-reading-scenarios.md` §59.2 describe how scenario placements are declared. The terrain effects chart is applied through the movement procedure in `vendor/cna/rules/40-movement.md` §§8.31–8.37; `vendor/cna/rules/50-stacking-and-zoc.md` §9.14 places the stacking-ceiling check at the end of a movement segment. Those clauses do not establish a generic terrain-legality test for fixed initial placements. No guessed setup rule was added and no rule case was marked implemented.

Instead, this checkpoint implements the independently identified hotseat-view prerequisite from the prior #86 blocker. `cna-headless session source-hotseat-view` requires an explicit `--viewer-side axis|cw`, reopens and replays the source-bound session, re-verifies the current contract against the immutable saved policy, and emits:

- the selected side's own requirements and recorded values, validated fixed groups, and supported typed initial-unit state;
- only required/recorded/complete counts for the other side;
- the common setup phase and Start status.

The explicit side selection is a local handoff filter, not authentication. The command is read-only and has no default viewer side. The source-bound contract remains partial and Start-ineligible; this does not establish terrain legality, stacking, a live board, complete setup, or scenario playability.

## Verification

Pinned Rust 1.100.1; locked/offline dependencies; one Cargo job; compact target under `/tmp`.

- Focused compiled test: `cargo test --locked --offline --manifest-path runtime/Cargo.toml --test source_bound_session compiled_hotseat_records_both_sides_under_one_scenario_mode_and_bundle` — **1 passed**. It invokes the compiled entry point across processes, checks both explicit viewer choices after reopen, exact output keys and selected-side state, coarse-only opponent readiness, hidden opposing requirement/group/unit/location identifiers, missing/invalid side rejection, unchanged save bytes, and the existing partial-Start refusal.
- Full runtime suite: `cargo test --locked --offline --manifest-path runtime/Cargo.toml` — **27 passed, 0 failed**.
- `cargo clippy --locked --offline --manifest-path runtime/Cargo.toml --all-targets -- -D warnings` — passed.
- `cargo fmt --all --manifest-path runtime/Cargo.toml -- --check` — passed.
- `cargo run --locked --offline --manifest-path runtime/Cargo.toml --bin cna-headless -- --self-test` — passed.
- Repository checks passed: `scripts/traceability.py validate`, `scripts/spi_trace_audit.py --check`, `scripts/rights_inventory.py validate`, `scripts/content_bundle.py --check`, `scripts/scenario_manifest.py --check`, `scripts/cna_backlog.py verify-source`, `scripts/cna_backlog.py validate`, and `git diff --check`.
- Python `pytest` and Ruff were unavailable locally and were not installed.

No scenario contract, game-specific source values, private save, screenshot, or generated game asset was added. The only changes are the generic command/view, an accessor for already-verified typed unit data, the compiled integration test, this evidence note, and the progress checkpoint. Exact-SHA hosted Windows and Ubuntu checks remain pending until publication; #86 remains open.
