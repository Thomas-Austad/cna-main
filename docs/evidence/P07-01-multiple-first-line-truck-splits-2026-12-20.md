# P07-01 — multiple first-line truck choices

- Issues: [#86](https://github.com/Thomas-Austad/cna-main/issues/86) (partial setup interpreter), [#88](https://github.com/Thomas-Austad/cna-main/issues/88) (player-facing setup wizard).
- Starting public `main`: `d5b62e853cd511f12fdc901fbb6bd4cf124273dc`.
- Scope: carry forward all eligible first-line truck split candidates that the existing producer independently derives from directly authored fixed groups. Keep each candidate bound to its group, location, recipients, current TOE evidence, source pins and allowed splits.

## Behavior

The producer already derived the first candidate from the selected scenario, OA and characteristics within the verified content bundle. It now returns the full deterministic set of qualifying fixed-group candidates instead of dropping every candidate after the first. Eligibility remains narrow: the source-derived current strength, transport category, same-hex membership, pool, rule pins and capacity checks must pass for each group. A split remains an explicit player choice and is recorded only after that group's placement.

The compiled runtime accepts no more split policies than there are verified fixed groups, and validates unique group and requirement identities. The side-view parser exposes the candidates only to their owner, bounds the list by the owner's validated fixed groups, and rejects repeated group or requirement IDs. The session stays partial; this change does not certify its board layout or permit Start.

No scenario-specific unit ID, location, strength, pool size, or split value was added to code or fixtures. The compiled integration discovers the real candidates from the pinned content and records them through the normal durable session commands.

## Verification

- Rust 1.100.1: `cargo test --locked --offline --package cna-runtime --test source_bound_session -j 1 compiled_hotseat` — **5 passed**. The cases cover the existing one-group flow, two source-derived groups in one save, rejection of a cross-group choice without mutation, separate-process reopen, owner-side details, opposite-side redaction, and Start remaining blocked.
- Python: `.venv/bin/python -m pytest scripts/test_setup_contract.py -q -p no:cacheprovider` — **27 passed**.
- Client: `node --test test/setupProgressProjection.test.mjs test/hotseatSideView.test.mjs` — **13 passed**.
- Rust `cargo fmt --all -- --check`, Ruff check and format, traceability validation, SPI trace audit, rights inventory, pinned-source verification, and `git diff --check` passed.
- Exact-SHA Windows and Ubuntu CI are required after publication and will be recorded on #86 and #88.

## Limits

This increment proves persistence and replay of two explicit setup truck choices. It does not check tabletop stacking, terrain placement legality, complete scenario setup, Start eligibility, an active turn, or playability. #86 and #88 remain open.
