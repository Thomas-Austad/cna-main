# P01-10 schema-1 writer / schema-2 reader compatibility check

- Issue: https://github.com/Thomas-Austad/cna-main/issues/17
- Checkpoint: 2026-12-04
- Baseline: public `main` at `09b81c68a459ea0e16c200c34620e21ec15d739e`; exact-SHA Actions run [47402136898](https://github.com/Thomas-Austad/cna-main/actions/runs/47402136898) passed on Windows and Ubuntu.

## Scope and provenance

No earlier runtime save snapshot was present in the tracked project fixtures or the available project worktrees. This check therefore uses the authorized synthetic writer-to-reader alternative; it is not a user's save or a historical game save.

The fixture `engine/tests/fixtures/save-schema-v1-counter.json` was emitted with the public schema-1 `EventStore::save_json` implementation at writer commit `98cf7145d06702ca87856d93060049a7a9f03f56`. A detached temporary worktree at that revision ran a temporary test that created a `CounterState { value: 0 }`, applied synthetic events `+3`, `-1`, and `+4` in two transactions, and wrote the old writer's JSON. The resulting fixture SHA-256 is `a6669ac09160800652a15c9970510783395d3f39520a1697f618825f1c702e53`. The generator, fixture, and test contain no game-source data, rules text, or third-party assets.

## Checks

`engine/tests/event_log.rs::prior_public_schema_one_writer_save_migrates_and_replays` registers the existing test-only schema-1-to-2 migration and reads those exact fixture bytes. It compares state, transaction version, next event sequence, full transaction log, and canonical state hash against a current schema-2 writer; it then reopens the emitted schema-2 JSON and compares the state/log/hash again. Tampering with an event is rejected during replay, and a future schema version is rejected. The original fixture string remains unchanged.

Local checks passed:

- `cargo fmt -- --check` in `engine/`.
- Focused compatibility test: 1 passed.
- Full `cargo test --locked` in `engine/`: 25 passed.
- `cargo clippy --locked --all-targets -- -D warnings` in `engine/`.
- `cargo fmt --all -- --check`, `cargo test --locked`, and Clippy in `runtime/`: 8 tests passed (6 unit, 1 headless-entry integration, 1 schedule-application integration).
- `cargo run --locked --bin cna-headless -- --self-test`: passed.
- `git diff --check`.
- Commit `4ab2e1e15cb3f0c2befed69825d815ddf8ad0965` passed exact-SHA Windows and Ubuntu CI in [Actions run 47405469591](https://github.com/Thomas-Austad/cna-main/actions/runs/47405469591).

## Limits and remaining acceptance

This is an in-memory engine-reader test with a synthetic expected bundle identity. The migration is registered only by the test and is not a default runtime migration. It does not prove that a real historical game save is compatible with a current content bundle, does not migrate or overwrite a `FileSaveRepository` generation, and does not establish the incompatible-bundle comparison/migration report required by full P01-10 acceptance. The actual runtime entry-point self-test passed independently but does not exercise this legacy fixture. Keep #17 open; no G1/G2 or game-save compatibility claim is made.
