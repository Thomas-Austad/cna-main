# Source-neutral formation snapshot validator

## Contract

`runtime::formation_validation` accepts typed opaque unit, side and location IDs, a caller-supplied exact member/parentage contract, and an explicit counted-once aggregation policy. It checks exact membership, unique identities, matching sides and locations, exact parentage, a single unattached root, and that every other current-parent chain reaches that root without cycles or dangling links. It validates the caller's count against the supplied limit and emits exactly one on-map root counter. It does not choose membership, infer parentage, calculate a rule value, or define a game rule.

Commands persist through the existing durable runtime event boundary. Reopening replays the formation event and checks the canonical state. Canonical sorting makes input member ordering irrelevant to the stored state and event.

## Verification

- `cargo test --locked --offline --manifest-path runtime/Cargo.toml` — **20 passed**. Unit coverage includes missing/extra/duplicate members, duplicate expected IDs, duplicate membership across snapshots, conflicting parents, cycles, dangling parents, side/location mismatch, non-root counters, over-limit totals, and canonical ordering.
- The compiled `cna-headless --self-test` uses only synthetic identities and caller-created facts. It publishes one complete tree, reopens the save to identical canonical state, then rejects an omitted member and a conflicting parent. Both failures preserve in-memory state and the durable generation.
- `cargo test --locked --offline --manifest-path engine/Cargo.toml` — **34 passed**.
- Runtime and engine Clippy with `--all-targets -- -D warnings`, Rust formatting checks, and `git diff --check` passed.

## Limits

The validator does not confirm that caller-supplied membership, parentage, aggregation policy, or total is correct under any particular game's rules. Those remain the caller's responsibility. This increment contains no scenario records, source-derived values, asset, installer, playable build, or distribution action.
