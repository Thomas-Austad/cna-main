# P07-01 — first-line truck allocation choice

- Issues: [#86](https://github.com/Thomas-Austad/cna-main/issues/86) (partial setup interpreter), [#88](https://github.com/Thomas-Austad/cna-main/issues/88) (player-facing setup wizard).
- Verified starting point: public `main` `61965510119716dbce7ca3474edef38d7568d760`; baseline Windows/Ubuntu workflow `50485045069` passed.
- Scope: add one source-derived first-line truck split requirement to the versioned source-bound hotseat contract and expose it in the owner-scoped setup view. It remains an explicit setup choice; the producer does not choose a split or mark setup complete.

## Interpretation and boundaries

The contract derives the candidate from the selected scenario's directly authored fixed group, the pinned order-of-appearance and characteristics records, and the source bundle's verified ledger. Current TOE is resolved only from the applicable explicit full-strength mark or explicit TOE lines with resolved weapon references. It is never inferred from maximum TOE alone. Candidate eligibility is limited to typed recipients supported by the applicable truck/motorisation rules. Medium/heavy first-line trucks produce the source-defined Land-only motorisation points; light trucks do not. Choice values are computed from each recipient's verified current TOE and remain bounded by it.

The accepted split depends on a durable fixed-group placement by the same side at the source-authored location. One saved setup event records a canonical allocation of the complete derived point total; duplicate and stale requests are rejected by the existing transaction/replay path. The local side view shows the recorded distribution only to its owner. It does not expose recipients to the opposing side. The session remains partial and Start remains unavailable; the setup record does not alter unrelated supply or convoy state or create an active turn.

Rule references used by the derivation: `CNA1979:59.4`, `CNA1979:59.63`, `CNA1979:32.51`, `CNA1979:8.91`, and `R-123`. The source data is read dynamically from the verified bundle; no scenario-specific recipient IDs, truck counts, or choice values were added as literals or checked-in fixtures.

## Verification

- `cargo test --manifest-path runtime/Cargo.toml --locked --offline` — **29 passed** on Rust 1.100.1. The compiled source-bound integration discovers the supported group from verified inputs, persists and reopens the selected split in a separate process, checks side redaction, and confirms Start is still blocked. After extending that test with explicit alternate-location, under-allocation and over-allocation negatives, the focused compiled integration was rerun — **1 passed**; the runtime implementation was unchanged after the full suite.
- `.venv/bin/python -m pytest -q scripts/test_setup_contract.py` — **26 passed**.
- `node --test client/test/setupProgressProjection.test.mjs client/test/hotseatSideView.test.mjs` — **12 passed**.
- Ruff lint and format checks, `cargo fmt --all -- --check`, `cargo clippy --locked --offline --all-targets -- -D warnings`, and `git diff --check` — passed.
- `cargo run --locked --offline --bin cna-headless -- --self-test` — passed.
- The local client production build was not run successfully because the pinned TypeScript compiler (`tsc`) is unavailable in this workspace. Exact-SHA Windows and Ubuntu CI remains required to verify the complete repository workflow.

## Remaining limits

This proves one explicit allocation choice and its setup-save replay, not every truck class or recipient rule, full setup, terrain/stacking legality, Start, active play, or release readiness. The prerequisite is the source-derived fixed-group location requirement already represented in the hotseat contract; this increment does not add or claim a terrain/stacking check. #86 and #88 remain open. The final commit and exact-SHA CI result are recorded in the linked issue comments after publication.
