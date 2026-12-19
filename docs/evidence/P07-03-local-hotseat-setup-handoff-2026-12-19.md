# P07-03 local hotseat setup handoff

Issues: [#88](https://github.com/Thomas-Austad/cna-main/issues/88), with the side-view prerequisite in [#86](https://github.com/Thomas-Austad/cna-main/issues/86).

## Scope

Baseline: public `main` `b6e1646eff88c4d9ef469248b79f94b592b84f4b`; exact-SHA Windows and Ubuntu workflow `50449115829` passed.

The compiled `source-hotseat-view` command now emits `cna-local-hotseat-view/v1`. The existing local React shell has a separate side-scoped panel that takes a snapshot file and an explicit Axis/Commonwealth handoff selection. It displays the selected side's validated requirements, fixed groups, and supported typed initial units, including their source-resolved map hexes. For the other side, the shell displays only the three coarse readiness fields; its label says the information is file-reported and unauthenticated. It does not make the handoff selection an identity check.

The client accepts only the versioned exact schema and checks bounded collection sizes, identifiers, own-side unit ownership, requirement values and counts, and the internal consistency of the opponent count/complete flag. It rejects unknown fields at each supported level. Changing the selected side or file clears the previous view. A monotonically increasing in-memory read gate prevents an earlier asynchronous file read from rendering after a newer read or side change. The component uses only in-memory state, has no cache/local-storage/network/save-write code, and keeps the existing shared redacted setup-progress panel separate. Start remains unavailable. This is not an active turn or an authenticated hotseat privacy boundary.

No new scenario data, source values, maps, player saves, or source-derived fixtures were added. The compiled integration dynamically obtains its already validated source-bound output from the repository test path and pipes it into the client validator; the checked-in client fixture uses invented identifiers and values.

## Verification

- `cd client && npm_config_engine_strict=false npm ci --ignore-scripts --no-audit --no-fund --cache /tmp/cna-npm-cache` — passed; local Node was `v24.22.3` and npm `11.19.1`, while the repository pins Node `26.14.0` and npm `11.21.3`. The warning is a local toolchain mismatch, not suppressed in CI; exact pinned-toolchain CI is required below.
- `cd client && npm run test:views` — **9 passed**, including strict schema, unknown-field, explicit/mismatched side, cross-side unit, forged readiness inconsistency, stale-read and existing progress-projection cases.
- `cd client && npm run build` — passed (TypeScript and Vite production build).
- `cargo test --locked --offline --manifest-path runtime/Cargo.toml --test source_bound_session compiled_hotseat_records_both_sides_under_one_scenario_mode_and_bundle -- --exact` — **1 passed**. The compiled CLI reopens the source-bound save in separate processes for both explicit sides; the dynamic output is fed through the client parser and preserved unchanged. Existing checks for opposite-side detail redaction, side rejection, save-byte identity and Start-ineligible state remain active.
- `cargo test --locked --offline --manifest-path runtime/Cargo.toml` — **27 passed, 0 failed**.
- `cargo fmt --all --manifest-path runtime/Cargo.toml -- --check`, `cargo clippy --locked --offline --manifest-path runtime/Cargo.toml --all-targets -- -D warnings`, `cargo run --locked --offline --manifest-path runtime/Cargo.toml --bin cna-headless -- --self-test`, and `git diff --check` — passed.

No visual browser preview was opened. The local client build and compiled-to-client parser path were verified; hosted exact-SHA Windows/Ubuntu checks remain required. This UI slice does not add terrain/stack legality, complete setup acceptance, Start eligibility, or scenario playability. #86 and #88 remain open.
