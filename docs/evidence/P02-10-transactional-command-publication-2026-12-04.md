# P02-10 — command and save publication boundary

This is a partial implementation checkpoint for [issue #27](https://github.com/Thomas-Austad/cna-main/issues/27). It does not close the issue or pass G2. The original backlog acceptance remains unchanged: “crash or rejected command never partially deducts resources or advances phase; replay reconstructs identical state.” This slice tests the storage transaction contract with synthetic clock events only; it does not establish game-phase or resource behavior.

## Baseline and implementation

- Baseline: `7e12afb24c7d3a8e6687d6eceb48953dec236cf8`, with exact-SHA Windows and Ubuntu Actions [run 47381708306](https://github.com/Thomas-Austad/cna-main/actions/runs/47381708306) passed.
- Implementation commit: `dd36803acf7e190c949f581c60072ed0781a5073`; exact-SHA Windows and Ubuntu Actions [run 47385600936](https://github.com/Thomas-Austad/cna-main/actions/runs/47385600936) passed.
- `DurableEventStore` checks that its in-memory version and canonical save match the newest committed generation before accepting a request. It evaluates the event transaction on a clone, persists the candidate, and replaces authoritative memory only after publication succeeds.
- A successful rename of the complete, synced staging directory to its previously unused `save-{version}-{digest}` name is the publication commit point. Before that rename, any storage error leaves the current in-memory state and last committed generation unchanged. Once rename succeeds, the candidate is committed even if a later directory sync or post-publication step reports a problem; callers receive the receipt plus the sync/failure status and must not treat it as an uncommitted request.
- Duplicate requests with the same request ID and events return the original receipt without writing another generation. Reuse of that ID with different events, rejected reducer events, stale expected command versions, and a disk generation ahead of the writer are rejected without advancing memory.
- The coordinator assumes one writer at a time. It detects a stale generation already visible when a command begins, but this slice does not provide an interprocess compare-and-swap lock against another writer racing between the version check and publication.
- Runtime now has a direct `serde` dependency for its generic serializable state bound. The version was already locked by the engine; the runtime lockfile adds no registry package. Dependency notices remain in `engine/licenses/THIRD_PARTY.md`.

## Synthetic verification

`cna-headless --self-test` runs the real runtime transaction boundary against temporary directories and synthetic clock events. It verifies:

- a pre-publication interruption leaves the prior snapshot reloadable and replay-equivalent, with the in-memory version unchanged;
- retry publishes once, while an identical duplicate makes no new generation;
- a conflicting duplicate ID and a reducer-rejected event do not mutate state or disk;
- a stale expected version and an external disk version ahead of memory are rejected without mutation;
- a simulated failure after the publication commit point is reported alongside a committed receipt, and the new save reloads/replays to the in-memory transactions and state.

Commands from `runtime/`, using the repository-pinned Rust 1.100.1 toolchain:

- `cargo fmt --all -- --check` — passed.
- `cargo test --locked` — passed: 6 persistence unit tests, 1 compiled headless-entry integration test, and doctests.
- `cargo clippy --locked --all-targets -- -D warnings` — passed.
- `cargo run --locked --bin cna-headless -- --self-test` — passed: `headless command/save/replay transaction boundary passed`.
- From repository root, the configured 93 Python audit tests passed, followed by the configured isolated Ruff lint and format checks; source verification, rights inventory, traceability/SPI audits, and backlog validation also passed.

The headless integration test launches the executable itself. All game data in these checks is synthetic; no source-derived rules, game fixtures, archives, PDFs, fonts, or media are included.

## Durability limits and remaining work

The pre/post-publication interruptions are deterministic in-process fault injections, not process-kill or physical power-loss tests. Publication is atomic at the filesystem namespace level only to the extent provided by a same-filesystem directory rename. File contents and the staged directory are synced before rename; the parent-directory sync result is reported. The current Windows implementation reports directory syncing as unsupported. These checks do not prove power-loss durability, network/removable filesystem behavior, or correctness on the owner's Windows PC.

The commit boundary is currently applied to synthetic clock events. The separate private phase patch has not been integrated here. Full P02-10 behavior still requires authoritative game commands and state (including actual phase/resource transitions), full replay/save migration acceptance, integration and independent conformance evidence. Keep #22, #24, and #27 open; do not infer G2.

No game-rule or source data changed. Public changes are runtime code, synthetic tests, and technical evidence only. No release, game package, or rights/title clearance is inferred; human P00-05 review before external distribution remains mandatory.

## Review and delivery

- Local implementation review: passed; no unrelated or source-derived files were staged.
- Commit `dd36803acf7e190c949f581c60072ed0781a5073` and its exact-SHA Windows/Ubuntu CI run [47385600936](https://github.com/Thomas-Austad/cna-main/actions/runs/47385600936): passed.
- Issue #27: remains open.
