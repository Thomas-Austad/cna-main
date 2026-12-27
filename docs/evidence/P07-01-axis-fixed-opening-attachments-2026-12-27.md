# P07-01 / #86 — source-verified Axis opening attachments — 2026-12-27

## Scope and provenance

Baseline public `main`: `88b547bf07bbfbf2bf8b4a5760ac2a6d869d7616`; local
`main` and `origin/main` matched before editing. This increment extends the
existing source-bound Graziani's Offensive Land-only setup contract from two
to five directly authored Axis attachment rows. It does not complete setup or
make Start eligible. No upstream `vendor/cna` files, assets, or source history
were changed.

The public pinned scenario declares fixed placements at
`/sides/axis/deployments/0`, `/1`, `/3`, `/5`, and `/6`. The existing first two
remain, and the three additional rows are:

| Scenario row | Fixed hex | Active parent | Attached counter | OA assigned parent |
|---|---|---|---|---|
| `/sides/axis/deployments/3` | C3920 | 2nd Libyan Infantry HQ | IX(L) | Trivioli 2nd Regiment HQ |
| `/sides/axis/deployments/5` | C3918 | 62nd Marmarica Division HQ | LXII(L) | Aresca 1st Regiment HQ |
| `/sides/axis/deployments/6` | C3617 | Maletti Division HQ | II(M) | Trivioli 2nd Regiment HQ |

The earlier directly authored rows remain I(M) with 1st CCNN at C4218 and
LXIII(L) with Cirene at C4120. The verified output retains each child's active
attachment separately from its OA-assigned parent. It does not expand any HQ's
other OA descendants. For Marmarica, the implementation accepts the exact
scenario note identifying the scan spelling and LXII(L) attachment only on
that exact row and identity.

`vendor/cna/rules/scenarios/00-reading-scenarios.md` §59.2 defines `attached`
as a unit attached but not assigned, and separately defines `assigned` and
`detached`. §60.31 names the same five tank battalions and their active
formations. The OA supplies each child's nominal assigned relationship; the
scenario's single attachment pointer supplies its opening active parent.
These records establish association and fixed location only, not TOE,
strength, stacking, terrain legality, or a complete formation.

## Implementation and acceptance

`scripts/setup_contract.py` now admits only the five individually pinned
scenario pointers. A note-bearing direct attachment is rejected except for
the exact Marmarica row/note. The compiled setup path records one distinct
confirmation per group and replays the exact contract. Compatibility remains
narrow: an earlier v10 contract containing the original two attachment rows
reopens without acquiring the three later rows.

The compiled integration
`compiled_hotseat_records_all_source_verified_axis_attachment_groups` checks
all five real source rows, unique nominal detachment evidence, fixed hexes,
active and assigned parents, and unchanged truck split rows. It records all
five through separate compiled invocations; rejects a wrong-side command
without mutation; reopens in a fresh process; checks owner-side association
and location visibility and redacts the opposite side; and confirms Start
still fails without rewriting the save. It also reopens a reconstructed older
v10 contract and confirms that only its original two attachment rows remain.

## Verification

- Full compiled source-bound runtime integration target: **18 passed, 0
  failed**, 1,869.39 seconds. Final log:
  `target/source-bound-session-2026-12-27-final.log`.
- `scripts/test_setup_contract.py`: **34 passed**.
- `scripts/test_table_manifest.py`: **4 passed**.
- Runtime Rust formatting and Clippy (`-D warnings`): passed on the final
  runtime and Python implementation.
- Ruff lint and formatting for the three changed Python files: passed.
- Traceability: 145 task/issue links and 1,736 cases valid. SPI trace audit:
  1,736 cases, 39 references, 0 unclassified. Rights inventory: 28
  components valid. Pinned vendor source, backlog, source quarantine, content
  bundle, data, OA catalog, scenario catalog, and table manifest checks all
  passed.
- `git diff --check`: passed.

The register marks §§59.2 and 60.31 partial and the frozen SPI golden stores
the updated normalized trace-register digest. The regression in the table
manifest test now explicitly checks the §60.31 partial trace row and its
implementation/test/evidence links.

## Limits and remaining work

Commonwealth deployment row 7, with its multi-member assigned/attached group,
is not covered by this narrow one-child pattern. The two-point Autoblinda
choice, all other setup groups, terrain and stacking legality, complete
formation state, full setup coverage, Start, the first game turn, and a
browser-based player choice remain unresolved. No human playtest or
rights/distribution approval is claimed. Issues #86 and #88 remain open; no
issue state was changed. Exact-SHA hosted Windows and Ubuntu CI is pending
publication of this checkpoint.
