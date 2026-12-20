# P04-20 staged source-bound opening/arrival availability

Issue: [#56](https://github.com/Thomas-Austad/cna-main/issues/56), with the setup prerequisite recorded in [#86 comment 7876813277](https://github.com/Thomas-Austad/cna-main/issues/86#issuecomment-7876813277).

## Baseline and independently checked case

Baseline public `main`: `a816f60bbd5e5130458ab6471302e7e8627348e9`.

Verified vendor source pin: commit `c8769224721feb252cef530a2099cb44efbd6f28`, tree `56bfb4f6a5a89e1452e89a640347029765749c4a`. Content bundle: `sha256:1c9230e07de21acff25524fd2ec3dc2993bef44e900a55158bcd902be91c23b6`.

The pinned Graziani's Offensive source starts at GT1/OS1. Its directly fixed Commonwealth deployment row `/sides/cw/deployments/1` identifies one unit at C3926. The pinned Commonwealth OA entry and reinforcement schedule row `/rows/177` independently identify the same unit at GT65/OS3. Accepted [R-096](../../vendor/cna/rulings/R-096.md), under §59.2, states that the scenario placement overrides its OA arrival and the unit does not arrive again. This checks the association only; no strength, combat, logistics, or other arrival effect is derived.

## Implementation

- `scripts/setup_contract.py` builds an ephemeral read-only projection by re-reading the selected scenario, schedule, OA, and accepted ruling through the existing verified content bundle. It emits only unique direct fixed single-unit matches with a single exact later `arrives` row. Aggregate, altered, ambiguous, and unsupported event shapes are not projected.
- `runtime/src/source_setup_contract.rs` rechecks the envelope's scenario/mode, contract digest, bundle/source pin, unit/side, clock after scenario start, exact requirement, source pointers, and bounded IDs before exposing typed schedule entries.
- `runtime/src/session_handoff.rs` adds schedule entries only to the selected owner's view. A pending fixed requirement remains unconfirmed; an exact saved location is reported as confirmed with the duplicate arrival marked unapplied. The read-only command does not write the save or advance its clock.
- `client/src/hotseat-side-view-parser.js` strictly validates the v9 owner-scoped entries; the shell labels them read-only and preserves the existing Start-unavailable state.

## Verification

- With `UV_CACHE_DIR=/tmp/cna-uv-cache` and `UV_PROJECT_ENVIRONMENT=/tmp/cna-upstream-venv` (kept outside the hash-verified vendor tree), `uv run --locked --all-groups python -m pytest ../../scripts/test_setup_contract.py -q -p no:cacheprovider` from `vendor/cna`: **29 passed**. The dynamic source test checks contract/bundle/source pins, exact setup-to-schedule/OA binding, accepted ruling pin, scenario start ordering, an unchanged schedule catalog, altered source rejection, entity/clock mismatch omission, and unsupported mode.
- `cargo test --manifest-path runtime/Cargo.toml --test source_bound_session compiled_hotseat_records_both_sides_under_one_scenario_mode_and_bundle --locked --offline -j 1`: **1 passed**. The compiled command records the source-fixed requirement, sees it pending, records the exact owner choice, then opens/views the saved state in a fresh process and sees the same opening confirmed while the scheduled event remains unapplied. The opposing side gets no arrival entry, read-only views preserve save bytes, and Start remains blocked.
- `cargo test --manifest-path runtime/Cargo.toml --locked --offline -j 1`: **32 passed**.
- `cargo fmt --manifest-path runtime/Cargo.toml --all -- --check`, `cargo clippy --manifest-path runtime/Cargo.toml --locked --offline --all-targets -- -D warnings`, and compiled `cna-headless --self-test`: passed.
- Client `npm run test:views`: **15 passed**. The local production build could not run because installed Node/npm are 24.22.3/11.19.1 but `client/package.json` pins 26.14.0/11.21.3; `npm ci` refused that engine mismatch. Exact-SHA CI must verify the build.
- Pinned source, content bundle, scenario, OA and schedule manifest, backlog, traceability, SPI trace audit, rights inventory, and `git diff --check`: passed.

## Limitations

This is a source-bound, owner-scoped availability cross-check, not arrival execution, event suppression in a game state, exactly-once schedule application, or the full P04-20 acceptance. Ambiguous/aggregate/unmatched schedule rows remain unprojected. It does not complete #86, validate full opening legality, enable Start, or claim a playable scenario. Rule-case status was not changed in the trace register.

Commit and exact-SHA Windows/Ubuntu CI evidence are pending.
