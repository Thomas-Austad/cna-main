# P01-01 clean source validation — 2026-12-04

## Source and environment

- Repository baseline: private `Thomas-Austad/cna-main`, `main` at `e5cc5d3b8c6f97c43a613478b1cfbecdd3cfb241` when work began; no local divergence from `origin/main`.
- Vendor source: `vendor/cna` pinned to commit `c8769224721feb252cef530a2099cb44efbd6f28`, Git tree `56bfb4f6a5a89e1452e89a640347029765749c4a`; source verification reports 1,587 files / 10,021,050 bytes.
- Validators run against the checked-in source tree, not workspace scratch. The upstream environment is locked by `vendor/cna/uv.lock`; Python 3.12 is required. This is the cloud Linux result, not a Windows run.

## Local commands and outcomes

From `vendor/cna` with the locked development group installed:

| Command | Result |
|---|---|
| `python tools/check_data.py` | `check_data: OK (0 errors)` |
| `python tools/map_build.py --check` | `map_build --check: OK` |
| `python tools/map_seams.py --check` | exit 0 |
| `python tools/map_render.py --check` | `map_render --check: OK` |
| `python tools/check_coverage.py --sections 1-65` | `coverage: 1736 / 1736 (primary 1572, omitted 164, uncovered 0)` |
| `python -m pytest -q -p no:cacheprovider` | `408 passed, 1 skipped in 41.38s` |

The one skipped upstream test is `tests/test_map_extract.py::test_load_zones_from_cache_names_six_zones`, marked `skipif` because the local VASSAL cache lacks `buildFile.xml` and `CNAv2.1.0.vmod`. It was reported as skipped; no substitute result is claimed.

The negative path copies `vendor/cna/data/` to a temporary directory, corrupts the first table JSON, and runs the actual upstream `tools/check_data.py` entry point against that copy. `scripts/test_upstream_data_gate.py` asserts exit status 1, an actionable `tables/<file>: invalid JSON` message, and `check_data: FAIL`. The test passed locally. It changes only the temporary copy.

Project checks before remote verification: 50 repository tests passed; Ruff check and formatting passed; issue-draft validation passed for 145 tasks; traceability passed for 145 task/issue links and 1,736 cases; rights inventory passed for 25 components and 7 tracked/proposed assets. The client shell built with Node 26.14.0 / npm 11.21.3.

## Remote CI and remaining status

The workflow runs source verification, locked upstream dependencies, data/schema checks, all three map checks, exact coverage totals, the tamper-rejection test, upstream pytest in the Ubuntu/Windows Python 3.12 matrix, and the exact Node/npm UI build. Exact-SHA run [47265483562](https://github.com/Thomas-Austad/cna-main/actions/runs/47265483562) for `1c8cf2ef7ca506696534f2d1187f547ad692fe27` passed on Ubuntu. Windows found one portability defect in the pinned upstream test `tests/test_check_overlap.py::test_default_scope_files_covers_python_and_markdown`: the test compares `str(Path)` (backslashes on Windows) with a Git path (forward slashes). The tested function itself returns the expected tracked files. The run recorded 407 other upstream tests passed and one skip before failing at this assertion; its Windows UI build consequently did not run.

The repository now uses `scripts/run_upstream_tests.py` on Windows to run a temporary copy of that same test with only the path rendering normalized to POSIX form. The pinned `vendor/cna` source tree remains unmodified and is verified before tests. The wrapper fails closed if the upstream assertion changes and removes its temporary copy after the test run. On non-Windows hosts, the complete original upstream suite runs unchanged. Wrapper unit tests, root CI tests, Ruff and formatting passed locally; the complete unmodified upstream suite passed locally on Linux with 408 passed and one environment-dependent skip.

Fix commit `7ccffeb703e1690b89a51c13dc39df0d6ef5c806` passed exact-SHA [Actions run 47266486119](https://github.com/Thomas-Austad/cna-main/actions/runs/47266486119) on Ubuntu and Windows. Both jobs passed the source/data/map/coverage gates, deliberate tamper rejection, all 52 project tests, upstream pytest (408 passed, 1 skipped) and the production UI build. The remaining skip is `test_load_zones_from_cache_names_six_zones` because the runners lack the external VASSAL cache. A small evidence-record follow-up is pending, then exact-SHA CI must pass on that record before #8 is closed. No target-PC measurement, performance budget, human rights/title review or G0 sign-off is claimed here.
