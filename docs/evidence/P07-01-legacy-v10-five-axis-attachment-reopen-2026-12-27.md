# P07-01 / #86 — preserve the five-Axis v10 opening save

## Scope

Restore read-only replay compatibility for the real schema-v10 hotseat contract
issued at public commit `6ec196ea144f028c2457414037e211a9e91aaf36`. This is a
compatibility fix, not another attachment rule or a Start-eligibility change.

## Reproduction and correction

The prior checkout's `scripts/setup_contract.py produce-hotseat` generated a
Land-only contract with five Axis attachment groups and no Commonwealth Matruh
group. Its digest was
`b30b9ecffdedcee688dd210052a5ec19958317eeddce7da53bd160994639c722`. The prior
compiled `cna-headless` initialized that contract, recorded all five groups,
and reopened a version-5 save at `started=false`.

At baseline `4ff049ad5759b90397ed5e4093bba8d72aedefee`, the current compiled
runtime rejected that save with `§60.31 requires at least two distinct
source-verified opening recipient identities`. The saved tree hash before and
after the failed open was `10f56a551347dfc04415359c60ddeea4c76311ec10789267fc46d66770b6413f`.

The source-backed compatibility projection now removes only the later
`/sides/cw/deployments/7` Matruh group and the later fixed-group schema marker.
It preserves the exact five Axis group rows, relations, other contract fields,
and prior digest. The producer verifier and compiled CLI verification path both
recognize that exact projection. They do not add Matruh state to an older save.

The regression test derives the projection from the pinned current source and
checks its digest against the actual prior producer's digest. It initializes a
compiled session, records all five Axis groups, reopens in a fresh process,
checks owner visibility and opposing-side redaction, rejects an omitted-group
tamper without save mutation, and confirms Start remains blocked.

## Cairo assessment

The pinned source names the four-counter Cairo group at
`/sides/cw/deployments/13`: `unit:cw:8-fld`, `unit:cw:1-wlch`,
`unit:cw:1-ches`, and `unit:cw:2-kor`. The sole unit note is that the Welch
counter is coloured like Indian units; this does not establish a different
parent. The pinned Cairo place resolves to E1730, E1829, E1830, E1930, and
E1931.

That identity and place evidence is not enough to safely record per-counter
locations. §59.2 and R-189 require a multi-hex city group to be distributed
within stacking limits. The existing atomic fixed-group model represents one
literal hex, while the multi-cell distribution path is for supply groups and
does not prove infantry placement or stacking. Cairo therefore remains
unimplemented in this change. The next concrete dependency is a typed
multi-hex group placement that binds each unit to an explicitly selected city
cell and validates the applicable source-backed per-hex occupancy; no strength,
terrain, or stacking value is inferred here.

## Verification

- Historical producer: `git show` worktree at the exact 6ec SHA, producing the
  actual schema-v10 contract and compiled version-5 save described above.
- Before-fix current-runtime open: failed with the exact §60.31 diagnostic;
  save bytes were unchanged.
- After-fix current-runtime open: the actual 6ec save opened at version 5,
  `started=false`, and `missing_count=25`; the save tree remained unchanged at
  `cbc5f56b2b2e71ad7006217157f4c460768182ceff5eacaf1941f39dc7b8ba63`.
- Focused compiled test:
  `compiled_hotseat_reopens_exact_sixec_five_axis_attachment_contract` —
  passed.
- Full compiled `source_bound_session` target: 20 passed, 0 failed in
  2084.70 seconds with three test threads. This includes the exact v10
  five-Axis-attachment replay case.
- Full `scripts/test_setup_contract.py` suite: 35 passed in 127.46 seconds;
  focused historical-projection checks: 2 passed.
- Root CI repository-test group: 97 passed. Table-reader suite: 4 passed;
  table manifest: 78 validated tables. Pinned Ruff lint and format passed for
  the changed Python files.
- Runtime `cargo fmt --all -- --check` and
  `cargo clippy --locked --offline --all-targets -- -D warnings` passed.
- Client view suite: 17 passed; Vite production build passed.
- Traceability, SPI audit, rights inventory, pinned source, backlog,
  content-bundle and source-quarantine checks passed. The SPI frozen fixture's
  normalized trace-register digest was updated after confirming the source
  case counts and badge inputs were unchanged; table-reader expectations were
  extended for the new trace evidence.
- #86 and #88 remain open. The contract remains partial and Start-ineligible.

The contract remains partial and Start-ineligible. No issue was closed.
