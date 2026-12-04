# Execution plan
The full roadmap and exact 145 work items are in `docs/planning/`. The trace register has 1,736 cases (1,572 restated, 164 omitted; all unassessed). Neither documentation coverage nor source validation proves implementation fidelity.

## Phase gates
G0 scope/reuse/private-development readiness; G1 pinned source/import; G2 deterministic simulation foundation; G3 spatial/map foundations; G4 full Land Game; G5 Logistics; G6 Air integrated with logistics; G7 scenarios; G8 UX; G9 multiplayer/saves; G10 AI; G11 verification; G12 packaging. Follow the roadmap for criteria, dependencies and milestones. The owner's 2026-12-04 decision permits private, noncommercial work after the remaining applicable G0 checks; human rights/title and distribution review remains a mandatory pre-release gate. Default sequential gates, with independent test authoring, bug fixes and documentation allowed only if dependencies are demonstrably satisfied. P11 verification is continuous, but final G11 cannot pass until all prerequisite gates pass. Never close a human gate based on automated self-review.

## Persistent work state
GitHub issue IDs are mapped by `[Pxx-yy]` and a marker `<!-- cna-task:Pxx-yy -->`. `docs/agent/PROGRESS.md` tracks next work, last pushed SHA, blockers, phase gates, and unfinished changes. `docs/evidence/` contains small per-task reproducibility reports. Use the original backlog as immutable scope; track progress in GitHub and trace register. New discoveries become linked defect, fidelity or infrastructure issues; never silently delete original scope.

First sequence: bootstrap and source pin; reuse ADR; source checks/typed importer; map seams; OA/scenario normalization; state/RNG; phase machine; first legal move; actual map UI; reaction/combat/save vertical slice. See roadmap §5.1 for exact ordering. Full game is the target, land-only is an intermediate milestone.
