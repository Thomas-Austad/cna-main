# P01-10 file-backed legacy migration checkpoint

- Issue: https://github.com/Thomas-Austad/cna-main/issues/17
- Baseline: public `main` at `23927aed406460642ef23408c23f03dd5dca28f6`; exact-SHA Actions run [47406431640](https://github.com/Thomas-Austad/cna-main/actions/runs/47406431640) passed on Windows and Ubuntu.
- Scope: synthetic schema-1 writer-to-file-backed-reader migration only. No user or game save was available in tracked project fixtures.

## Implementation

`runtime/` now separates migration into three typed steps:

1. `read_legacy_save` opens only a regular non-symlink file and reads its bytes without writing to the source.
2. `validate_legacy_save` uses the caller's explicit migration registry, expected bundle identity, reducer, and invariant check. It replays the migrated event log, serializes the current envelope, and returns a `ValidatedLegacySave` plus a schema/version and canonical-digest report. Only validated values can reach publication through this API.
3. `publish_migrated_save` appends the validated current save as a new immutable generation. It refuses a newer stored version or divergent content at the same event version. The original legacy path is not passed to the publisher, so the migration cannot overwrite that file.

The schema-1 fixture comes from the prior public writer at `98cf7145d06702ca87856d93060049a7a9f03f56` and contains only a synthetic counter. Its SHA-256 is `a6669ac09160800652a15c9970510783395d3f39520a1697f618825f1c702e53`. The test-specific v1→v2 migration supplies a synthetic bundle identity; it is not a production default or a compatibility finding for historical game content.

## Verification

- `runtime/`: `cargo fmt --all -- --check`, `cargo test --locked` (11 tests: 6 unit, 1 headless-entry, 3 migration integration, 1 schedule integration), `cargo clippy --locked --all-targets -- -D warnings`, and `cargo run --locked --bin cna-headless -- --self-test` all passed.
- `engine/`: format, all 25 tests, and Clippy passed; engine source was unchanged by this checkpoint.
- Migration integration tests publish and reload a valid synthetic save, compare replayed state/version/transactions, and assert the source file remains byte-identical. Tampered, future-schema, and unregistered schema inputs fail without adding a generation or changing the prior committed snapshot. Tests also reject symlink/directory sources and same-version conflicts or stale repository versions.
- `rights_inventory.py validate`, `traceability.py validate`, and `cna_backlog.py validate` passed before the final evidence-only edit. The rights inventory recognized the existing `runtime/**` component; no dependency, source-data, notice, rule, asset, workflow, or repository-setting change was made.
- Exact-SHA Actions run [47410772248](https://github.com/Thomas-Austad/cna-main/actions/runs/47410772248) passed both Windows and Ubuntu for implementation commit `4ea23ab40a33aacbd08b9ebcf731d96e8cb92e8f`.

## Limits and blockers

This does not load a historical user save. Schema 1 has no content-bundle identity, so the test's supplied synthetic identity cannot prove old/new game-content compatibility. Production migration remains caller-selected and requires explicit compatibility evidence. File publication inherits the runtime's single-writer contract; no interprocess lock/CAS was added. Full P01-10 acceptance, G1/G2, and issue closure are not claimed.

The private phase-machine branch was left untouched. Its compiler and traces directly depend on the pinned source sequence and source-derived fixtures, so this checkpoint did not extract or publish that patch. No phase rule, trace, game data, or other uncleared material was copied to public main.
