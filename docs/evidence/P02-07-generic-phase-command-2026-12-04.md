# Generic phase-command persistence seam — 2026-12-04

- Scope: a source-neutral integration slice for P02-07/#24 and P02-10/#27. Both parent issues remain open with their original prerequisites, acceptance and gate unchanged.
- Baseline: public `main` at `e8a9409c9cb092419286d578fcfdb057d0b5b0aa`, verified by exact-SHA Windows/Ubuntu Actions run [47440779192](https://github.com/Thomas-Austad/cna-main/actions/runs/47440779192).

## Implementation

`runtime/src/phase_command.rs` defines caller-supplied `OpaquePhaseId`s, a `PhaseTransitionMachine` policy interface, a single-current-phase `PhaseState` bound to the policy identity, and `PhaseCommand`. `apply_phase_command` validates the command through the injected deterministic machine and publishes a `phase.transition` event via the existing `DurableEventStore`. `load_phase_state` replays with that same machine and rejects a different machine identity.

The interface defines no phase names, sequence, response order, game effect, or source-specific callback. It only provides a boundary for a future caller-supplied machine. It does not claim to execute actual game phases or satisfy the four-combination trace requirement in #24.

## Synthetic headless check

The real `cna-headless --self-test` entry point now supplies an invented three-phase machine with exactly two allowed edges. It verifies:

- allowed transitions publish durable event transactions;
- an unpermitted backward transition is rejected;
- rejection leaves state, transactions, version, next event sequence, serialized save, committed disk snapshot, and save-directory entries unchanged;
- the final committed save replays to the exact state and transaction list and serializes to the same bytes;
- replay under another machine identity rejects.

The phase identifiers and transition policy are synthetic, and the machine defines no game effects.

## Local verification

- `cargo fmt --manifest-path runtime/Cargo.toml --all -- --check`: passed.
- `cargo test --manifest-path runtime/Cargo.toml --locked`: **11 passed**.
- `cargo clippy --manifest-path runtime/Cargo.toml --locked --all-targets -- -D warnings`: passed.
- `cargo run --manifest-path runtime/Cargo.toml --locked --bin cna-headless -- --self-test`: passed; output: `headless command/phase/save/replay transaction boundary passed`.
- The new code has no new dependency, asset, game data, pinned rule table, phase trace, or private callback.

Exact-SHA Actions evidence and the remaining limits are recorded in the #24 and #27 issue comments after push. Neither issue is closed. #22 clock acceptance, full #24 phase behavior, full #27 game-state integration, G2 and playability remain unverified.
