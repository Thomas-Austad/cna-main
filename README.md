# Campaign for North Africa

Campaign for North Africa (CNA) is a private, noncommercial project to build a deterministic, rules-enforced video game for the full Land, Air, and Logistics rules. The target includes all nine source scenarios, the four module combinations, offline hotseat, private multiplayer, and rules-constrained AI. This repository is in early development and is not yet a playable game.

Development preserves source provenance and license terms. It does not simplify rules to produce a demo, invent missing numeric values, or use unlicensed original artwork or text. Private work can proceed after the documented readiness checks. Human rights/title and distribution review remains mandatory before any external release; see the [owner gate decision](docs/evidence/P00-05-owner-gate-decision.md).

## Scope and roadmap

- [Product scope matrix](docs/planning/Product_Scope_Matrix.md): required full-fidelity target, G4 alpha boundary, scenarios, module modes, player-count questions, platforms and open approvals.
- [Development roadmap](docs/planning/Development_Roadmap.md): phase gates G0–G12 and acceptance criteria.
- [Engine reuse decision](docs/planning/Engine_Reuse_ADR.md): evidence-based reuse direction and fallback.
- [P00-07 architecture proposal](docs/planning/P00-07-architecture-proposal.md): exact private UI stack, runnable shell and deferred hardware-performance verification.
- [Development backlog](docs/planning/Development_Backlog.csv): canonical 145 task IDs and linked GitHub issues.
- [Rule traceability register](docs/planning/Rule_Traceability_Register.csv): case-level provenance, implementation, tests and evidence.
- [Rights inventory](docs/planning/Rights_Inventory.csv): source, dependency, asset, license and distribution status by component.
- [Agent workflow](docs/agent/WORKFLOW.md) and [progress checkpoint](docs/agent/PROGRESS.md): delivery loop, current blockers and exact recovery state.

The first playable milestone is a Land-only alpha of **Graziani's Offensive**, GT 1/1–6/3. It is an intermediate milestone, not the complete game. See the scope matrix for which features are staged, deferred, or still awaiting human review.

## Repository contents

- `vendor/cna/` — unmodified source snapshot at upstream commit `c8769224721feb252cef530a2099cb44efbd6f28`, verified against the archive pins, per-file ledger and Git tree hash. This records provenance and does not grant rights clearance.
- `docs/planning/` — product scope, roadmap, backlog, source manifest, and rule traceability.
- `docs/agent/` — engineering workflow, progress, issue drafts, and evidence.
- `prototype/renderer-benchmark/` — isolated, dependency-free Canvas 2D hex-renderer harness; it is not game behavior or a target-PC measurement.
- `client/` — private React/Canvas 2D shell using a pinned Node/npm and package lock. The standalone shell previews source data; the optional local compiled hotseat bridge connects verified setup choices to a disposable save.
- `scripts/cna_backlog.py` — prepare, validate, reconcile, publish the canonical task issue inventory, import the pinned source archives, and verify `vendor/cna`.
- `scripts/traceability.py` — verify all 145 task-to-issue links and the 1,736 source-case register against the source manifest.
- `.github/workflows/ci.yml` — verify the pinned source tree, run project and upstream source/map/coverage tests, test validator failure handling, and build the private UI on Windows and Linux.

The upstream tests include an explicit skip when the optional VASSAL cache is absent. Neither source validation nor the UI shell proves game-rule implementation or fidelity. Target-PC performance and memory acceptance remain unverified and deferred to P11-10/G11; the owner's PC details are design references only. P00-05 human rights/title/distribution review remains mandatory before an external release.

## Run the private UI shell

With Node 26.14.0 and npm 11.21.3:

```sh
cd client
npm ci --ignore-scripts --no-audit --no-fund
npm run dev
```

The dev server binds to `127.0.0.1`. The shell draws only procedural neutral hex geometry and makes no external asset requests. It is not a playable game. The separate loopback-only developer bridge can record specific source-verified setup choices in a compiled save. See [verified local supply choice](docs/evidence/P07-03-local-hotseat-loopback-bridge-2026-12-27.md) [fixed unit/group confirmations](docs/evidence/P07-03-local-hotseat-fixed-confirmation-2026-12-27.md), [typed Tripolitania box confirmation](docs/evidence/P07-03-tripolitania-box-confirmation-2026-12-27.md), [atomic Tripoli box group](docs/evidence/P07-03-tripoli-box-group-2026-12-27.md), [fixed Axis garrison batch](docs/evidence/P07-03-fixed-axis-garrisons-2026-12-27.md), and [retained headquarters groups](docs/evidence/P07-03-retained-headquarters-2026-12-27.md). Real Start, a full legal turn, and full scenario play remain unavailable.

## Local repository checks

Install the pinned CI tools and run the same repository checks used by CI:

```powershell
python -m pip install --disable-pip-version-check --no-input -r requirements-ci.txt
python scripts/cna_backlog.py import-source PATH_TO_INPUTS
python scripts/cna_backlog.py verify-source
python scripts/traceability.py validate
python scripts/rights_inventory.py validate
python scripts/cna_backlog.py validate
python -m ruff check --isolated scripts/cna_source_import.py scripts/test_cna_source_import.py scripts/test_engine_reuse_audit.py scripts/rights_inventory.py scripts/test_rights_inventory.py scripts/traceability.py scripts/test_issue_traceability.py scripts/test_ci_configuration.py scripts/test_product_scope.py scripts/project_gates.py scripts/test_project_gates.py
python -m ruff format --isolated --check scripts/cna_source_import.py scripts/test_cna_source_import.py scripts/test_engine_reuse_audit.py scripts/rights_inventory.py scripts/test_rights_inventory.py scripts/traceability.py scripts/test_issue_traceability.py scripts/test_ci_configuration.py scripts/test_product_scope.py scripts/project_gates.py scripts/test_project_gates.py
python -m pytest scripts/test_cna_backlog.py scripts/test_cna_source_import.py scripts/test_engine_reuse_audit.py scripts/test_issue_traceability.py scripts/test_rights_inventory.py scripts/test_ci_configuration.py scripts/test_product_scope.py scripts/test_project_gates.py
```

Run the standalone renderer harness by opening `prototype/renderer-benchmark/index.html` in a browser. For the same local test through an HTTP origin, run `python -m http.server 8000 --directory prototype/renderer-benchmark` and open `http://localhost:8000`. Its downloadable measurements describe only the machine/browser that ran it.

## Contribution and status

Work proceeds through the ordered roadmap issues. Every change must cite its source cases/tables, use independent expected-value fixtures, preserve deterministic replay and hidden-information boundaries, and record checks and evidence. Do not close an issue or mark a gate passed until its acceptance criteria and any required human review are complete.

The current `main` branch is unprotected. The solo delivery gate is to review the staged diff, run the applicable local checks, commit with the task ID, push normally, verify the Actions results for that exact pushed SHA, and leave the issue open if CI is red or pending. No branch-protection or security settings were changed. `import-source PATH_TO_INPUTS` requires the two pinned ZIPs outside the checkout; the print ZIP is checked as a reference archive and never extracted.

Current environment, verified checks, blockers, next issue, and last pushed commit are recorded in [docs/agent/PROGRESS.md](docs/agent/PROGRESS.md). The owner approved the scope matrix as the engineering baseline and deferred target-PC performance measurement from private implementation on 2026-12-04. No formal G0 sign-off or external rights/title/distribution clearance is claimed.
