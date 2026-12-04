# P01 schedule and bundle dependency-cycle audit — 2026-12-04

## Baseline

This audit reads the repository roadmap and `docs/agent/issue-drafts/dependencies.json`, then reconciles the live GitHub issues. At audit time, #14 (P01-07), #16 (P01-09), #17 (P01-10), #22 (P02-05), #24 (P02-07), and #27 (P02-10) were all open. #16 carries `blocked-fidelity`. The current default branch is private `main`; no issue was closed or modified by this audit.

## Cycles in the acceptance boundaries

| Work | Evidence already present | Remaining acceptance | Reverse dependency |
|---|---|---|---|
| P01-07 (#14), schedules | `docs/data/schedule-manifest.json` and `docs/evidence/P01-07-schedule-validation.md` validate and normalize the source calendar and schedule records. | Original backlog/issue acceptance requires every event to fire exactly once in its designated phase. No runtime consumer exists yet. | P02-05 (#22) supplies the clock; P02-07 (#24) supplies the phase state machine; P02-10 (#27) supplies transactional exactly-once event history. Their live issue prerequisites and draft graph all list P01-07. |
| P01-10 (#17), content bundles | `docs/data/content-bundles/`, deterministic bundle IDs, append-only manifests, schema/migration registry, and `docs/evidence/P01-10-content-bundle.md` are present. | Original issue acceptance includes preserving older save-compatible bundles. No runtime save format or save compatibility is claimed. | P02-10 (#27) implements save/load/replay and migration, but its live issue prerequisites and draft graph list P01-10. |

The graph's direct edges are not self-referential: P01-07 and P01-10 list only P00 prerequisites. The cycles arise because their issue acceptance requires runtime behavior delivered by P02, while each P02 issue requires the entire P01 task to be complete. The source catalog and content-versioning artifacts alone cannot satisfy those original acceptance lines.

There is a separate present blocker: #16 is not complete. Its source values still include unverified VASSAL-only data and unresolved scanned-chart conflicts, and its calculation-boundary rejection behavior has no runtime consumer to test. Since #22, #24, and #27 each require P01-09, the engine sequence remains blocked even if the schedule and bundle cycles are staged.

The G1 roadmap gate says source data must import deterministically, references must resolve or be explicitly quarantined, and the fidelity register must be ready. The current `scripts/project_gates.py` does not calculate G1/G2 readiness; it only checks private-development and release evidence. Its tests must remain intact. Do not claim G1 passed from issue status or from this review alone.

## Minimal staged-sequencing recommendation

This changes task/dependency interpretation and needs the project owner's approval. No phase gate, issue acceptance, or dependency has been changed here.

1. Preserve each original roadmap/issue requirement verbatim. Name explicit prerequisite artifacts **P01-07A — validated schedule catalog**, **P01-09A — source conflict inventory and typed quarantine**, and **P01-10A — deterministic bundle identity and migration registry**. Link each stage to checked-in evidence and existing validation; #16A must not claim a runtime calculation guard.
2. Keep umbrella issues #14, #16, and #17 open. Their remaining acceptance stays exactly as written: #14 waits for runtime schedule execution at the correct phase; #16 waits for unresolved inputs to surface a blocker at the rated-calculation boundary; #17 waits for real save compatibility with older content bundles and tested migrations.
3. After approval, change only prerequisite references for P02 consumers: #22/#24/#27 may depend on the relevant `A` artifacts instead of requiring those three umbrella issues to close. Keep all other P01 prerequisites. Require the existing G1 criteria to be demonstrated before G2 work begins; leave G1/G2 check definitions and all existing tests unchanged. Add explicit P02 ordering dependencies: clock (#22), phase machine (#24), transaction/event log/save/replay (#27), then integration against the original #14/#16/#17 acceptance.
4. Close #14/#16/#17 only after their full original behaviors and regression/integration tests pass on exact-SHA CI. Keep #22/#24/#27 open until their existing full acceptance is independently demonstrated. No task is marked complete by recording a partial stage.
5. The stage split does not itself assert gate readiness. The source review and null-preservation test are evidence for #16A only; they do not prove a future runtime guard or pass G1. No experimental/default interpretation is approved by this audit.

## Current work allowed by the existing graph

- Continue evidence and safe null-preservation work for P01-09. The reviewed print adaptation resolves no original-source conflict; the remaining source inputs are itemized in `P01-09-source-fidelity-2026-12-04.md`.
- No P02 engine task is currently eligible under the live graph. The P01 source/catalog and bundle work is partial and documented, not closed. P00-05 remains a mandatory pre-release human review, and P00-07's target-PC benchmark remains owner-deferred; neither is introduced as a private-engineering blocker here.
- Revisit the graph only after the owner approves the staged prerequisite change and the P01-09 blocker is addressed. Preserve every existing test, security check, phase gate, and open runtime acceptance.
