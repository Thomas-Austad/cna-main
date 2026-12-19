# Atomic fixed-group setup handoff — 2026-12-19

## Scope and source boundary

The reviewed catalog has no directly authored deployment that means one
individual unit may be chosen among a finite list of alternative hexes. The
multi-hex rows identify groups or distributions, so the code does not coerce
them into single-unit choices. This increment instead records a directly
authored, single-hex, multi-unit deployment row as one atomic setup requirement.

The producer derives membership and location from the selected scenario's
verified bytes and content ledger. It resolves member identities through the
validated organization catalog and excludes repeated identities, unresolved
members, and any listed member with children in that catalog. Only the literal
unit list becomes the group; separate truck fields remain marked ignored.
Requirements remain partial and Start-ineligible. This handoff does not
initialize game state, calculate stacking, assign trucks, or declare a full
formation ready.

## Runtime behavior

The current contract is schema v4. A group has one stable requirement ID,
owner, fixed location, source pointer, and exact member list. The compiled
session policy accepts one event for that whole requirement, binds it to the
source/bundle contract in the saved policy, and replays it on a fresh open.
Unchanged v3 contracts are recomputed and remain readable without group
requirements. A changed group, owner, bundle, scenario, value, or repeated
record fails closed; Start remains unavailable for either version.

## Verification

- `python3 -m py_compile scripts/setup_contract.py scripts/test_setup_contract.py` — passed.
- Pinned project scenario producer and verifier smoke — passed against the
  validated catalog. The generated source-derived contract stayed in `/tmp`
  and was not committed.
- Legacy v3 producer/verifier smoke — passed for an unchanged prior contract.
- `PYTHONPATH=/tmp/cna-hotseat-tools python3 -m ruff check --isolated scripts/setup_contract.py scripts/test_setup_contract.py` — passed.
- `PYTHONPATH=/tmp/cna-hotseat-tools python3 -m ruff format --isolated --check scripts/setup_contract.py scripts/test_setup_contract.py` — passed.
- `PYTHONPATH=/tmp/cna-hotseat-tools python3 -m pytest scripts/test_setup_contract.py -q -p no:cacheprovider` — **18 passed**. Tests use invented fixtures for deterministic group derivation, omitted truck fields, unsupported prose, duplicates, tampering, and legacy v3 verification.
- Compiled Rust session tests, Rust formatting and Clippy are not locally verifiable because this workspace has no Rust toolchain. The repository's exact-SHA Windows and Ubuntu workflow is the required gate for those checks.

## Limits

This records a fixed setup fact as one event; it is not a placement wizard or
full roster/terrain/stacking validator. It does not run a scenario, load units
into a playable board, choose player moves, enable Start, satisfy original #86
or #88 acceptance, or establish G2. Both issues remain open.
