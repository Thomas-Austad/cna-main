# P02-03: source-explicit HQ-only opening state

Issue: [#20](https://github.com/Thomas-Austad/cna-main/issues/20)

Related setup work: [#86](https://github.com/Thomas-Austad/cna-main/issues/86) and [#88](https://github.com/Thomas-Austad/cna-main/issues/88)

Baseline: public `main` `570885eb51cc9075cbaec10303d87ed3cff97ff1`.

## Scope and source basis

This increment derives one source-explicit opening headquarters record for the verified Graziani’s Offensive Land-only selection. It is a typed setup projection, not a general HQ rules implementation or a validated stack.

- The pinned scenario’s Tobruk opening row directly names the Libyan Tank Command HQ as an `alone` fixed deployment.
- The pinned places catalog resolves Tobruk to one hex.
- The pinned Italian order of appearance supplies an explicit one-point M11/39 starting line for that HQ and no parent/subordinate membership for this counter-only row.
- The pinned characteristics catalog records the HQ category/echelon, blank combat-rating cells, CPA notation, printed maximum notation and assignment note as printed cells. The printed maximum remains notation and is never used as current strength.
- Original scenario rule §59.2 defines an `HQ:` entry as the HQ counter without its subordinates. The implementation records no subordinate counters and keeps the separate Tobruk garrison out of this HQ projection.

No upstream source files, scans, private scenario data or source-derived test fixtures were added. The existing bundle pins and source ledger remain the authority.

## Behavior and limits

The source contract now emits a separate, versioned HQ-only projection. The runtime verifies its source pins, typed identity, location, explicit opening TOE lines and HQ-only organization before persistence. A fresh-process side view exposes it only to the owning side; the other side receives no HQ identity or location. The local client validates the projection and shows explicit current TOE separately from printed maximum notation.

The compiled regression verifies fresh-process initialization/reopen, owner-side visibility, omitted opposing-side detail, tampered current strength/source and wrong-owner rejection without changing the saved tree, and premature Start rejection. It does **not** prove terrain or stacking legality at Tobruk, validate the separate garrison/truck stock, implement §59.2, establish full setup coverage, permit Start, or claim playability. Existing trace rows for rules behavior remain unchanged/unassessed because this increment only projects source-bound data.

## Verification

- `python -m pytest -q scripts/test_setup_contract.py`: **27 passed**.
- `python -m ruff check --isolated scripts/setup_contract.py scripts/test_setup_contract.py` and Ruff format check: **passed**.
- `node --test client/test/hotseatSideView.test.mjs`: **9 passed**.
- `cargo test --manifest-path runtime/Cargo.toml --locked --offline --all-targets`: **31 passed** (all targets; includes 8 source-bound session tests).
- Focused post-format HQ regression: **1 passed**; `cna-headless --self-test`: **passed**; runtime Clippy with `-D warnings`: **passed**; Rust format check and `git diff --check`: **passed**.
- Traceability: **145 task/issue links and 1,736 source cases valid**; SPI trace audit: **1,736 cases, 39 references, 0 unclassified omissions**; rights inventory: **28 components and 7 tracked/proposed assets reviewed** (this check is not a rights grant); pinned source verification: **1,587 files / 10,021,050 bytes verified**; 145 issue drafts structurally valid; source-quarantine and content-bundle checks passed.
- Client production build: not run locally; `client/node_modules` is not installed and available disk headroom was insufficient for dependency installation. Exact-SHA CI is required.
- Exact-SHA Windows and Ubuntu CI: pending publication.

Issues remain open. This checkpoint is not complete setup acceptance or a release claim.
