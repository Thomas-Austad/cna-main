# P07-03 / #88 and #86 — atomic Tripoli region-box group

Baseline: public `main` `9bed4c628a3eed4a248b41fad79d462c9b01da0a`.

The source-declared Axis row `/sides/axis/deployments/24` of Graziani's
Offensive, Land-only, has a unique typed Tripoli region-box placement. Its
whole roster consists of 13 members from the directly listed headquarters
and its recursive assigned descendants, seven from the separately listed
formation, and two individually listed independent regiments. The 22 members
are deployed, unique, and have 15 verified organization-catalog assignment
edges. They are disjoint from the other scenario deployment rows, including
conservative expansion of OA ancestors and formation references. The
catalogue member pointers and digest bind every member to the pinned source.
OA relationships are labelled as such, not fabricated as explicit scenario
attachments.

Source paths: `vendor/cna/data/scenarios/grazianis-offensive.json`,
`vendor/cna/data/oa/it.json`, `vendor/cna/rules/scenarios/00-reading-scenarios.md`
(§59.2), `vendor/cna/rules/40-movement.md` (§8.81–88). The box is off-map, not
a map hex; it has no stacking ceiling. No combat strength, supply inventory,
route, movement or fuel consequence is inferred.

A strict v6 whole-group command admits this exact type, location, actor,
current verified session and all 22 ordered unit identities. The v16 owner
snapshot exposes the group and roster, including verified assignment edges.
Existing v4/v5 command and preceding snapshot protocols remain unchanged.
The prior exact source contract is reconstructed by removing only the newly
introduced group; older projections remain supported.

## Actual private browser acceptance

Pinned Rust 1.100.1, locked Python 3.12 dependencies, Node 26.14.0 and Chrome
for Testing headless shell 151.0.7922.34 via Playwright. The browser opened
a disposable compiled Graziani Land-only session, loaded the Axis-side
view, displayed the labelled off-map group, all 22 identities and 15 OA
relationships, and submitted one explicit confirmation. HTTP 200 resulted,
the authoritative save advanced from version 0 to 1, and the owner view
showed the recorded group. A separate compiled process reopened the save
with the same record. No file download or browser script error occurred.
A stale repeat returned HTTP 409 and wrong-side command HTTP 400; neither
altered the saved tree. Explicit handoff cleared the prior side's details,
and the compiled Commonwealth view omitted all 22 IDs. Start remained
unavailable.

The preceding exact producer was independently extracted from the baseline
commit, generated its own contract, and the changed verifier accepted it;
the compiled runtime initialized, reopened and retained its previous v15
view without the new group. The locked full runtime suite passed, including all 21 source-bound compiled
integration cases (940.88 seconds), the exact independently produced 6ec
historical fixture, and the current typed whole-group confirmation with
partial, stale, duplicate, wrong-box, wrong-kind, wrong-side and prior-command
rejections. All rejected commands left the save unchanged. The pinned production client built, 20 client tests and 9 bridge
tests passed, 37 Python source-contract tests and 29 CI/project guards
passed, Rust fmt/Clippy/self-test passed, and the source, traceability, rights and SPI
audit checks passed.

The scenario is still incomplete. #86 and #88 remain open; full verified
setup, actual Start, the first legal turn and deployment remain outstanding.
This private development evidence is not a playable public release.
