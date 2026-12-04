# P01 staged prerequisite readiness — 2026-12-04

## Approved artifact stages

These evidence stages permit the named P02 consumers to start after the source checks pass. They are not child issue closures, do not alter the original roadmap requirements, and do not complete parent issues #14, #16, or #17.

| Stage | Verified artifact boundary | Still open under the parent issue |
|---|---|---|
| **P01-07A — validated schedule catalog** | `docs/data/schedule-manifest.json`, its deterministic source import, reference checks, and independent regression suite. | #14 still requires each schedule event to execute exactly once in its designated runtime phase. |
| **P01-09A — source conflict inventory and typed quarantine** | `docs/data/source-conflict-quarantine.json` records 12 typed groups and 54 pinned source observations. The 14 null national IDs, `vv` token, disputed German chart fields, BR20 `B`/null, VASSAL-only ship/fleet/flak/SGSU values, 40/9 classification question, and absent case 20.67 chart remain explicit. | #16 still requires a runtime rated-calculation boundary to surface a blocker for unresolved inputs. No value is approved, corrected, or cleared here. |
| **P01-10A — deterministic bundle identity and migration registry** | Current and historical bundle manifests, canonical identity, schema registry, content compatibility registry, and migration/compatibility test entry points. | #17 still requires a runtime save format that consumes bundle identity and demonstrates real older-save compatibility. |

`P01-09A` is source/import evidence only. It does not claim that the engine rejects unresolved values, which remains parent #16 acceptance. The pinned `vendor/cna` tree and its notices are unchanged. The print archive remains outside Git and reference-only.

## P02-01A / P02-02A foundation stages

The owner-authorized foundation stages under #18 and #19 use the verified P01-07A, P01-09A and P01-10A artifacts alongside closed P01-01 through P01-06 and P01-08. The scoped prerequisites are recorded explicitly in `docs/agent/issue-drafts/staged-prerequisites.json` and validated for unknown edges and cycles. Full `P02-01` and `P02-02` retain every original P01-01 through P01-10 dependency; P02-03 and all later tasks are unchanged and do not depend on these new stage IDs. The stages establish only source-neutral typed IDs and synthetic unit/location constructors; they do not validate or import the Graziani scenario.

## G1 source gate checks

The existing G1 definition in `docs/planning/Development_Roadmap.md` remains unchanged. On the local candidate tree:

- `python scripts/cna_backlog.py verify-source`: passed; 1,587 files / 10,021,050 bytes match commit `c8769224721feb252cef530a2099cb44efbd6f28` and tree `56bfb4f6a5a89e1452e89a640347029765749c4a`.
- `python scripts/table_manifest.py --check`: passed; 78 tables.
- `python scripts/errata_overlays.py --check`: passed; 7 tables / 7 errata.
- `python scripts/oa_manifest.py --check`, `scenario_manifest.py --check`, and `schedule_manifest.py --check`: passed.
- `python scripts/source_quarantine.py --check`: passed; 12 typed groups / 54 source observations; runtime guard pending.
- `python scripts/content_bundle.py --check`, `--test-migrations` and `--test-compatibility`: passed; current bundle `sha256:1c9230e07de21acff25524fd2ec3dc2993bef44e900a55158bcd902be91c23b6`; no schema migration or real-content compatibility decision is currently registered. Synthetic negative/positive compatibility subprocess controls are verified in the P01-10 checkpoint; no runtime save compatibility is claimed.
- Map build/seam/render checks: passed. Upstream coverage: 1,736 / 1,736 cases (1,572 primary, 164 omitted, 0 uncovered). The traceability audit covers 145 tasks and all 1,736 cases. P02-05 has since recorded cases 5.1 and 5.2 as partial; this does not alter source-case classification.
- Negative checks cover changed source observations, unrecognized or falsely resolved conflict states, source-pin mismatch, missing conflict groups, strict table/input validation, unknown entity references, malformed data, and stale generated artifacts.

Local verification completed before the stage commit: 136 repository tests passed in the locked upstream environment and 408 locally runnable upstream tests passed with one known VASSAL-cache skip. Exact-SHA Actions run [47342552353](https://github.com/Thomas-Austad/cna-main/actions/runs/47342552353) passed on both Ubuntu and Windows for commit `fa4de664dbf4d40d3caed86ce3afcd9f7e51bc49`.

Against the unchanged G1 definition, the source gate is satisfied: the pinned source imports deterministically; all checked tables, scenario/schedule references and map outputs validate; every reviewed reference resolves or is represented in the typed quarantine/fidelity inventory; the traceability register covers all 1,736 source cases and has no unclassified omissions. Negative source/data/quarantine checks passed. This permits the scoped private P02 work to begin. It does **not** close parent issues #14, #16 or #17: exactly-once runtime schedule execution, a rated-calculation blocker for unresolved values, and save compatibility remain pending, respectively. In particular P01-09A provides a typed source quarantine only, not a runtime calculation guard. G2 is not claimed.
