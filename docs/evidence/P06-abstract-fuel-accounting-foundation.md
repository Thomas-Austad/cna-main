# Abstract Land Game fuel accounting transaction (partial #58)

Scope: isolated typed stage ledger and durable fuel-accounting event. Not an actual unit move, phase transition, legal route evaluator, opening-registry mutation, or Start entitlement. Existing P03/P04/P06 dependencies and acceptance remain open.

Source pins: SPI 32.11–18, 32.21–25 and R-120 in abstract logistics; SPI 6.11–16, §6.3 and §6.21–23 in capability/cohesion rules. Positive fuel tariff is typed 1/2; verified zero and unresolved are distinct. The command carries no fuel quantity or CP cost. Trusted versioned caller policy binds the initial roster, phase/stage, CPA, tariff and inventory to source and authoritative state; supplies a verified movement permit and actual legal range check (not a UI preview). The stage includes both halves, tracks cumulative CP quarters, charges first fuel-costing land movement and exactly once more crossing CPA, and rejects beyond a second allowance. Troop rail and between-ports transport are exactly zero CP and fuel, including a CPA0 unit if the trusted caller permits carriage; CPA0 self/land movement remains rejected. Other nonland transport forms and positive rail/sea CP are unsupported. No reset is implemented, no banked CP, no automatic cohesion/disorganisation changes. Nonmovement CP effects and actual legal movement remain for the authoritative phase integration; this bounded stage accepts only verified movement accounting, not other actions.

Real stock is owned and bounded 60 fuel/40 ammo; unknown ammo is not zero. Dummy and foreign stock never pay. Exactly exhausted known-empty real stock is removed. The reducer atomically updates CP, flags, used permit and real fuel, and the durable coordinator publishes the staged save. Replayed events check policy identity, initial-state authority and current deterministic permits/range. Repeating the same request yields an idempotent duplicate receipt; new request with used permit is rejected. No player amount or route-proof flag is accepted.

The synthetic compiled game-state fixture fixes an independent CPA10/rate2 unit and expected debits at first movement, exact CPA, just above, subsequent movement, then rejects more than twice CPA. It covers troop rail/between-ports transport at zero CP and no fuel, land after transport, CPA0 carried vs self-moving, invalid positive nonland or zero land CP, zero tariff, missing or insufficient/foreign/dummy/out-of-range stock, unknown/immobile, wrong phase/stage/actor/stale and duplicate, atomic double-charge shortage, known-empty removal vs unknown-ammo retention, forged initial tariff and replay equality. Only source code and synthetic tests are delivered.

## Independent acceptance and remaining gates

Baseline `87d6942edc7a1cf0397d5b6c47c24fc60eaf9e73` exact hosted
CI 52627572913 passed on Windows and Ubuntu. All eight P03 prerequisites
(#29–36) remain open; this isolated accounting stage does not call the
unfinished map/terrain, path legality, UI or active-phase implementation
and does not waive any full prerequisite. Its source-proven rule subset is
already recorded as partial in the existing register; no status change.

Root reviewed V1 and required V2's correction to source §6.3: troop carriage
by rail/between ports costs zero CP, rather than a positive invented cost.
V2 worker patch was byte-matched to the staged source before adding this
evidence. Independent root Rust 1.100.1: `cargo fmt --all -- --check`;
`cargo clippy --locked --all-targets -- -D warnings`;
`cargo test --locked --lib --test abstract_fuel --test save_migration --test schedule_application --test session_handoff --test headless_entry -- --nocapture`.
All 35 tests passed (new fixture: 12 committed revisions, 0.46s).
The previous compiled setup/phase and save/replay paths passed unchanged.
44 guard/audit tests, 4 table-manifest tests, traceability (145 tasks,
1736 cases), rights inventory (28 components), source verification
(1587 pinned files), and SPI audit (0 unclassified) passed. Existing
source-bound integration tests will run in exact hosted CI; not rerun
locally for this isolated module. No generated save or private data in
the commit. #58 and the actual scenario Start remain open.
