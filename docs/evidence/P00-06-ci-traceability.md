# P00-06 CI and traceability

- Issue: https://github.com/Thomas-Austad/cna-main/issues/6
- Audit date: 2026-11-27
- Baseline commit: `67445372ba774f1b414db106d1954d653325cf53`
- Status: implementation and Windows checks pass locally; remote workflow run pending push.

## Baseline and expected result

At the baseline, `main` was the verified default branch; the latest recorded branch check reported it unprotected. No project workflow existed. GitHub already contained the 145 canonical task issues, with the 13 roadmap milestones, 13 phase labels, and 9 domain/blocker labels verified during inventory reconciliation. No branch-protection or security settings were changed.

`Audit_Manifest.json` independently specifies 145 work items and 1,736 source cases: 1,572 restated and 164 omitted. The acceptance check is one unique task ID and issue URL per backlog item, preserved canonical requirement text and source-file references in its draft, plus unique source-case IDs and matching disposition totals.

## Changes

- Added `scripts/traceability.py` and `scripts/test_issue_traceability.py`. They validate all 145 task-to-issue URLs, draft IDs, original backlog requirements and source paths, and validate the case register against manifest counts. A duplicate issue URL is a tested error.
- Added `.github/workflows/ci.yml` for pushes and pull requests to `main`, plus manual dispatch. It runs on `ubuntu-latest` and `windows-latest` with Python 3.12, sets only `contents: read`, disables checkout credential persistence, and has no deployment or secret use.
- Pinned `actions/checkout` to `3d3c42e5aac5ba805825da76410c181273ba90b1` (v7.0.1) and `actions/setup-python` to `6d4fd22b20465ccc0f7354476588e8df7c9ca0e0` (v7.1.0). Their pinned upstream `LICENSE` files state MIT: [checkout](https://raw.githubusercontent.com/actions/checkout/3d3c42e5aac5ba805825da76410c181273ba90b1/LICENSE), [setup-python](https://raw.githubusercontent.com/actions/setup-python/6d4fd22b20465ccc0f7354476588e8df7c9ca0e0/LICENSE). The pinned test runner `pytest==9.1.1` is MIT-licensed: [pytest LICENSE](https://raw.githubusercontent.com/pytest-dev/pytest/9.1.1/LICENSE).
- Added `requirements-ci.txt` with pinned `pytest==9.1.1` and `ruff==0.17.3`; CI lints and checks formatting for the rights and traceability tools. The pinned Ruff LICENSE is MIT and includes third-party notices: [Ruff LICENSE](https://raw.githubusercontent.com/astral-sh/ruff/0.17.3/LICENSE). The actions and developer tools are recorded in `docs/planning/Rights_Inventory.csv`.
- Updated README with local commands, the workflow scope, missing source-dependent tests, and the solo direct-to-main verification gate. Main remains unprotected; remote CI for the pushed SHA is still checked manually before any issue close.

## CI scope and source limitation

The workflow runs the source-independent planning, rights and traceability tests. It does not include `scripts/test_product_scope.py` or `scripts/test_engine_reuse_audit.py`, because those tests read `vendor/cna`, which is absent from a clean GitHub checkout. The exact source archive is missing locally and its hash cannot be verified. These tests are not recorded as passing in CI; P00-02 must restore and verify the source before they can be added to the clean-checkout workflow.

## Local commands and outcomes

- `python scripts/traceability.py validate` — passed: 145 task/issue links; 1,736 source cases (1,572 restated, 164 omitted).
- `python scripts/rights_inventory.py validate` — passed: 24 components; 0 tracked/proposed assets.
- `python scripts/cna_backlog.py validate` — passed: 145 detailed drafts structurally valid.
- `.\vendor\cna\.venv\Scripts\ruff.exe check --isolated scripts/rights_inventory.py scripts/test_rights_inventory.py scripts/traceability.py scripts/test_issue_traceability.py scripts/test_ci_configuration.py` — passed.
- `.\vendor\cna\.venv\Scripts\ruff.exe format --check` on the same five files — passed.
- CI-equivalent subset: `python -m pytest scripts/test_cna_backlog.py scripts/test_issue_traceability.py scripts/test_rights_inventory.py scripts/test_ci_configuration.py` — passed, 25 tests.
- Full local `python -m pytest scripts/` — passed, 30 tests with the untracked extracted `vendor/cna` tree available. This local result does not verify that tree's archive provenance and is not a remote clean-checkout result.
- Remote Windows/Linux Actions results for the P00-06 commit — pending push.

## Remaining work

1. Push the reviewed P00-06 commit and verify both matrix jobs against its exact SHA.
2. Post the run URL and exact-SHA results on issue #6. Do not close #6 if either job fails or remains pending.
3. Leave source-dependent test coverage, the source archive hash gate, and human rights/title approval open for their owning issues.
