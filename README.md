# Campaign for North Africa

Campaign for North Africa (CNA) is a private, noncommercial project to build a deterministic, rules-enforced video game for the full Land, Air, and Logistics rules. The target includes all nine source scenarios, the four module combinations, offline hotseat, private multiplayer, and rules-constrained AI. This repository is in early development and is not yet a playable game.

Development preserves source provenance and license terms. It does not simplify rules to produce a demo, invent missing numeric values, or use unlicensed original artwork or text. Public distribution is deferred until a rights and naming review permits it.

## Scope and roadmap

- [Product scope matrix](docs/planning/Product_Scope_Matrix.md): required full-fidelity target, G4 alpha boundary, scenarios, module modes, player-count questions, platforms and open approvals.
- [Development roadmap](docs/planning/Development_Roadmap.md): phase gates G0–G12 and acceptance criteria.
- [Engine reuse decision](docs/planning/Engine_Reuse_ADR.md): provisional evidence-based reuse direction and fallback; exact stack selection remains P00-07.
- [Development backlog](docs/planning/Development_Backlog.csv): canonical 145 task IDs and linked GitHub issues.
- [Rule traceability register](docs/planning/Rule_Traceability_Register.csv): case-level provenance, implementation, tests and evidence.
- [Agent workflow](docs/agent/WORKFLOW.md) and [progress checkpoint](docs/agent/PROGRESS.md): delivery loop, current blockers and exact recovery state.

The first playable milestone is a Land-only alpha of **Graziani's Offensive**, GT 1/1–6/3. It is an intermediate milestone, not the complete game. See the scope matrix for which features are staged, deferred, or still awaiting human review.

## Repository contents

- `vendor/cna/` — source rules, data, rulings, and upstream tools retained under their own licenses; treat this snapshot as read-only.
- `docs/planning/` — product scope, roadmap, backlog, source manifest, and rule traceability.
- `docs/agent/` — engineering workflow, progress, issue drafts, and evidence.
- `scripts/cna_backlog.py` — prepare, validate, reconcile, and publish the canonical task issue inventory.

Source archive verification, the engine reuse/stack ADR, a complete CI workflow, and target hardware selection are tracked roadmap work. Do not infer that source coverage or an upstream validator means game mechanics have been implemented.

## Contribution and status

Work proceeds through the ordered roadmap issues. Every change must cite its source cases/tables, use independent expected-value fixtures, preserve deterministic replay and hidden-information boundaries, and record checks and evidence. Do not close an issue or mark a gate passed until its acceptance criteria and any required human review are complete.

Current environment, verified checks, blockers, next issue, and last pushed commit are recorded in [docs/agent/PROGRESS.md](docs/agent/PROGRESS.md). The project owner must sign off the product scope matrix before G0 is marked passed.
