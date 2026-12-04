# Product scope matrix

## Decision status

**Owner-approved engineering baseline (2026-12-04).** The project owner approved this matrix and the private, noncommercial development plan as written in the [P00-01 owner decision brief](../evidence/P00-01-owner-decision-brief.md), revision [5a375a62ca2f8823155f1fc7276c535479ee9e77](https://github.com/Thomas-Austad/cna-main/blob/5a375a62ca2f8823155f1fc7276c535479ee9e77/docs/evidence/P00-01-owner-decision-brief.md). Disputed reference-site fonts are excluded from game packages. This approval covers the engineering baseline and private-only plan; it is not legal rights/title, external-distribution, or playtest clearance. It does not identify the benchmark PC. The scenario inventory is verified against the pinned source archive under P00-02.

## Product goal

Build a private, noncommercial, deterministic and rules-enforced digital Campaign for North Africa that supports the Land, Air, and Logistics games; all nine source scenarios; and all four source module combinations. Support offline hotseat, private multiplayer, and AI constrained to the same public projections and legal actions available to a human. Preserve source provenance and current ruling choices. Do not reduce rules to a tabletop viewer or invent values for missing source data.

## Full-fidelity scenario and module matrix

Every cell below is required in the full-fidelity target, subject to a source-cited exception recorded in the fidelity register. The module combinations follow the three-games-in-one-box description and §§32, 47, and 58 in `vendor/cna/rules/00-overview.md`, `vendor/cna/rules/95-abstract-logistics-and-air.md`, and the module sequence files.

| Scenario ID | Scenario | Source interval | Land only<br>§32 abstract | Land + Air<br>§47 abstract logistics | Land + Logistics<br>§58 abstract air | Land + Air + Logistics<br>full modules | G4 Land-only alpha |
|---|---|---|---|---|---|---|---|
| `scenario:grazianis-offensive` | Graziani's Offensive | GT 1/1–6/3 | Required | Required | Required | Required | **In scope** |
| `scenario:italian-campaign` | The Italian Campaign | GT 1/1–20/3 | Required | Required | Required | Required | Staged to G7 |
| `scenario:rommels-arrival` | The Desert Fox: the Race for Tobruk | GT 26/3–38/3 | Required | Required | Required | Required | Staged to G7 |
| `scenario:desert-fox-campaign` | The Desert Fox: Campaign | GT 26/3–111/3 | Required | Required | Required | Required | Staged to G7 |
| `scenario:operation-crusader` | Operation Crusader | GT 57/3–65/1 | Required | Required | Required | Required | Staged to G7 |
| `scenario:the-last-chance` | El Alamein: The Last Chance | GT 102/1–102/3 | Required | Required | Required | Required | Staged to G7 |
| `scenario:the-long-retreat` | El Alamein: The Long Retreat | GT 102/1–110/3 | Required | Required | Required | Required | Staged to G7 |
| `scenario:short-campaign-game` | The Campaign for North Africa (shorter campaign game, from Rommel's arrival) | GT 26/3–111/3 | Required | Required | Required | Required | Staged to G7 |
| `scenario:campaign-game` | The Campaign for North Africa (campaign game) | GT 1/1–111/3 | Required | Required | Required | Required | Staged to G7 |

The full-fidelity target therefore contains **36 scenario/mode combinations**. P07-07 must verify all 36 against the pinned source and justify any genuine source-defined exception explicitly. The G4 alpha is one combination: Graziani's Offensive, Land only, GT 1/1–6/3. It must complete both scripted and human hotseat playthroughs before the alpha gate passes.

### Module semantics

| Mode | Switches | Rules that govern the other modules |
|---|---|---|
| Land only | Land on; Air off; Logistics off | Use §32 abstract supply and air/naval procedures. Do not run full Air or Logistics procedures. |
| Land + Air | Land on; Air on; Logistics off | Use the Air Game and its §47 abstract-logistics rules. Do not also apply obsolete §32 procedures. |
| Land + Logistics | Land on; Air off; Logistics on | Use counted Logistics rules and §58 abstract-air procedures. Do not run the full Air Game. |
| Land + Air + Logistics | Land on; Air on; Logistics on | Use full Air and Logistics rules, with each shared hook resolved once. |

Each scenario must retain its own source-defined start/end date, initiative, setup, inheritance, event schedule, module adjustments, and victory criteria. A scenario/mode cell is not considered supported merely because it loads; it must pass setup, legal turn, schedule, terminal condition, and replay checks in P07 and P11.

## Release stages

| Capability | G4 Land-only alpha | Full-fidelity target | Evidence/gate |
|---|---|---|---|
| Rules | Complete Land-only rules for the alpha scenario; §32 abstractions only where the source selects them | Land, Air, Logistics, national and scenario rules with exact ruling choices | G4, G5, G6; conformance and human review at G11 |
| Scenarios | Graziani's Offensive only, GT 1/1–6/3 | All nine scenarios across all four module modes | G7 and P07-07 |
| Play | Offline, local hotseat; no console or external worksheet for mandatory actions | Offline hotseat plus private multiplayer and team-role assignment | G4, G8, G9 |
| AI | Deferred | Rules-constrained solo opponent and optional friendly-role delegation | G10 |
| Saves and replay | Minimal save/replay needed for deterministic alpha evidence | Durable versioned saves, migration, recovery, redacted replay/export | G2, G9, G11 |
| Platforms | Windows/Linux development targets; reference hardware not yet selected | Reproducible offline Windows/Linux packages | P00-07, G12 |
| Distribution | Private and noncommercial; no external release | Any external distribution remains blocked until human rights/title and distribution review is complete | P00-05 pre-release human gate |

## Player counts and role assignment

The game has two opposing sides. The restated source describes five command roles per side (commander-in-chief, front-line, rear-area, air, and logistics) but says roles divide paperwork rather than legal authority; the rules edition treats a side as one decision-maker (`vendor/cna/rules/00-overview.md`, “Roles”). The alpha baseline is therefore two local decision-makers, one per side.

The supported human team sizes, role combinations, ability for one person to hold multiple roles, and any minimum/maximum beyond two side decision-makers require source/product verification and human playtesting under P09-06 and P11-09. The roadmap's proposed 2–10 participant workflow is not a settled product claim. Solo play depends on G10 AI; public matchmaking is out of scope.

## Target platforms and privacy

- Windows and Linux are target platforms for development and eventual offline packages. Reference CPU/GPU, minimum memory, display resolution, and performance targets remain open until P00-07 measures the user's target PC.
- Default operation is local-only. Private LAN/self-host service is a later G9 capability; no public service is authorized by this scope.
- Continue private, noncommercial development only while the approved scope, pinned source, reuse assessment, private component/provenance/notice inventory, unresolved-asset exclusions, and private-repository controls remain satisfied. Human rights/title and distribution review is still mandatory before any external release. Do not copy original artwork or unlicensed text; retain applicable license and attribution records.

## Explicitly deferred or prohibited

- Air Game, Logistics Game, the eight non-alpha scenarios, private multiplayer, team delegation, AI, release packaging, and public distribution are not part of the G4 alpha; they remain required later gates where listed above.
- Cloud services, public matchmaking, cloud LLM rule resolution, historical-outcome scripting, hidden-information shortcuts, invented numeric defaults, simplified rule substitutes, and original copyrighted artwork are not authorized deliverables.
- A land-only alpha must be described as an intermediate milestone, never as the complete game or a complete campaign implementation.

## Approval and provenance

The project owner approved this matrix as the engineering baseline on 2026-12-04; see the approval record at ../evidence/P00-01-owner-approval.md and the exact approved brief revision above. That approval authorizes only private, noncommercial development with disputed reference-site fonts excluded from game packages. The separate owner decision recorded in ../evidence/P00-05-owner-gate-decision.md moves public title and distribution review to the mandatory pre-release gate. Neither decision clears source rights, title/trademark use, external distribution, or playtesting, and neither selects target hardware. Scenario IDs, names, and intervals are mirrored from vendor/cna/data/scenarios/*.json; module semantics are mirrored from the source rule text; the roadmap gates define the release stages. P00-05, P00-07, and the remaining G0 criteria stay separately tracked; G0 is not marked passed by these owner decisions.
