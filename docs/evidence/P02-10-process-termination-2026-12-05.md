# P02-10 process-termination checkpoint

This partial checkpoint extends the source-neutral synthetic cross-system transaction test for [issue #27](https://github.com/Thomas-Austad/cna-main/issues/27). It does not close the issue or pass G2. It adds no game rules, campaign values, map/scenario records, or third-party text.

## Baseline and boundaries

- Baseline: public `main` at `8234d0b994db304cb25f22248167b33d653a9734`, with exact-SHA Windows/Ubuntu Actions [run 47559532090](https://github.com/Thomas-Austad/cna-main/actions/runs/47559532090) passed.
- Implementation: `e267f48b5fa29f018ddfaed55061ebae9248d1fd`; exact-SHA Windows/Ubuntu Actions [run 47561019363](https://github.com/Thomas-Austad/cna-main/actions/runs/47561019363) passed.
- The harness runs only in the Rust unit-test binary; no hook was added to the production `cna-headless` executable.
- A child process applies one synthetic `inventory.transfer` plus `phase.transition` transaction. It announces a boundary over stdout and blocks on stdin; the parent waits for that marker and terminates the child. No timer, sleep, or test-only production path is involved.
- `before_publish` is reached after the complete staged generation has been written and synced as far as the platform supports, immediately before the staged-directory rename. `after_publish` is reached after that rename and the platform's parent-directory sync result, before the coordinator returns and replaces its in-memory store.

## Reproduction and results

From `runtime/`:

```sh
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked --bin cna-headless -- --self-test
```

All commands passed locally on Linux. The runtime suite reported **14 passed** across unit, compiled-entrypoint, migration, and schedule tests; Clippy reported no warnings; the headless self-test passed.

The process test exercises both synchronized termination points:

- Killed immediately before rename: reopening reconstructs the complete original state (phase `start`, balances 9/1). Retrying the request publishes the complete new state once (phase `middle`, balances 6/4); the next retry is deduplicated with no new save contents.
- Killed immediately after rename and the parent-directory sync result: reopening reconstructs the complete new state (phase `middle`, balances 6/4). Retrying that same request is deduplicated and does not apply either event twice.

Both paths replay through the event log and compare the reconstructed balances, phase, transaction history, next event sequence, canonical state hash, and canonical save JSON with the committed state.

## Limits and remaining acceptance

- These are process-termination and reopen checks on the current filesystem. They do not simulate kernel crash or physical power loss, network/removable filesystems, or Windows hardware behavior. Windows reports parent-directory sync as unsupported; the post-rename check confirms process-level reopen visibility after that platform result, not persistence through power loss.
- The test does not alter or strengthen filesystem durability semantics. It proves only the old complete save before the rename commit point and the new complete save after publication on the tested host.
- Values and policies are synthetic. No authoritative game command, rule-specific resource/phase behavior, actual legacy game-save migration, playability, or G2 is claimed. Keep #27 open for its broader original acceptance.
