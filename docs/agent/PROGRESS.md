# Progress checkpoint

- Status: repository/source audit complete; 145 detailed task issues published and reconciled; P00-01 scope baseline, README, independent fixture, and regression check are implemented and committed locally. P00-01 remains open pending project-owner sign-off.
- Repository/branch: `Thomas-Austad/cna-main`, private, default branch `main`; local `HEAD` and GitHub `main` are `57c64b0194ca23ee048acafea7d01e8440c90914` at the last verification. GitHub reports `main` unprotected. Connected GitHub permission is admin/push.
- Last verified pushed SHA/CI: `57c64b0194ca23ee048acafea7d01e8440c90914` (`chore(roadmap): seed traceable issue inventory`); no project CI workflow exists yet, so no remote CI result is available. The P00-01 scope commit is being prepared for push.
- Current issue/next issue: issues #1–#145 are open, mapped one-to-one to P00-01–P12-07. `Development_Backlog.csv` contains all 145 issue URLs. P00-01 is #1; scope sign-off remains pending. P00-02 is #2 and blocked by missing source archives. P00-03 is the next independent implementation/audit candidate.
- Gates G0–G12: unverified.
- Blockers: the two archive inputs named by `Audit_Manifest.json` are absent, so their recorded SHA-256 values cannot be checked; Rust/Cargo is not installed. GitHub writes succeeded through the authorized publisher after network escalation; ordinary sandboxed GitHub network access remains blocked.
- Human gates: interpretation approval, rights review before public distribution, experienced-player acceptance, and actual multi-session campaign playtests remain open.
- Recovery: kickoff project files were already present but untracked; preserve them. Only root `README.md` is tracked at baseline. The vendor snapshot is present as an extracted, currently untracked directory without its own Git metadata.

## Audit and source evidence

- Baseline `git status --short --branch`: `main...origin/main`, with `.agents/`, `.github/`, `AGENTS.md`, `PLANS.md`, `docs/`, `scripts/`, and `vendor/` untracked. No user files were discarded. Those kickoff files are now tracked in `57c64b0`; the vendor source tree remains excluded pending archive-hash verification.
- GitHub repo is private, default branch `main`; branch endpoint reports `protected: false`, connected permission is admin/push, and repository commit search confirmed remote `main` still equals local `de0b0b629083012f0cd4f476654504a235e9bfb4` before P00-01 work. The initial open/closed issue searches were empty. The mandated `publish --repo Thomas-Austad/cna-main` command created issues #1–#145; its idempotent rerun reconciled 145/145 open issues with no duplicates.
- Source manifest records archive SHA-256 values `f0a25bd6f2f5228184ecfe3571e914daeae97a33708199a9bc57722c6a6c931e` (`cna-main.zip`) and `395f02643aac28e1973946356000829e695a2d749adf9b70baef3617c764a10e` (print archive), plus source commit `c8769224721feb252cef530a2099cb44efbd6f28`. Neither ZIP is in the checkout. `python scripts/cna_backlog.py check-inputs .` therefore exits 1 with missing `cna-main.zip`.
- Current `vendor/cna` inventory: 1,592 files / 10,052,201 bytes; deterministic path+content digest `1b082e18d0f1f459cf4037fe74263f3787b5c0c7bd27454e46614aace28e4c52`. This is a local tree digest, not verification against the absent archive.
- Vendor license notices are present: rules/rulings/docs CC BY-SA 4.0, data CC0, tools/site/tests MIT. No legal review is recorded; public distribution remains blocked pending rights review.
- Reuse audit evidence: `basmith7/cna-engine` is archived; its `Cargo.toml` states MIT and its README describes a Rust workspace with browser/server components, but the documented playable historical scope is Graziani’s Offensive, Land-only, and `NOT_SIMULATED.md` lists extensive unimplemented Air/Logistics rules. Its current `main` SHA is `e6f2de4428b294604a456695cd4c7d6ed56231e1`; the matching CI run succeeded, but no local build/conformance run is possible without Cargo. Reuse/extension remains a P00-03 decision, not a stack lock-in.
- `cna-agent-sim` was inspected through its public project page: it is an active TypeScript project, describes an incomplete playable slice, and no repository license was found in the visible root listing. Do not reuse code without a license and compatibility review.
- All 164 omission rows were inspected. Most are headings, commentary, terminology, or descriptions of physical components; these still map to digital handbook, roster, map, schedule, and record/report requirements where applicable. `4.4` requires digital arrival/schedule records; `4.5` implies digital equivalents for player record sheets; `20.67` identifies a missing Axis Replacement Point Type Limitations Chart and remains a source-data blocker. Heading-only cases do not create new mechanics where the rule body is already restated. Detailed row dispositions remain for P01-08.

## Initial local checks

- Passed: `python scripts/cna_backlog.py prepare` (145 paths, existing files preserved); `python -m pytest scripts/test_cna_backlog.py` (7 passed).
- Passed with UTF-8 mode: `.venv\Scripts\python.exe -X utf8 tools/check_data.py` (0 errors); `.venv\Scripts\python.exe -X utf8 tools/check_coverage.py --sections 1-65` (1,736/1,736; 1,572 primary, 164 omitted, 0 uncovered); `tools/map_build.py --check`; `tools/map_render.py --check`.
- Passed: vendor pytest collected 409 tests, with 407 passed and 1 skipped; 1 failed in `test_check_overlap.py::test_default_scope_files_covers_python_and_markdown` because `vendor/cna` is not tracked as a Git worktree/submodule in the current checkout. Do not weaken the test; pin/track the source correctly under P00-02.
- Passed: `npm.cmd run test:site` (34 passed); `npm.cmd run site:build` passed after an escalated rerun because the sandbox initially denied esbuild access while resolving VitePress config. Build reports a large-chunk warning.
- Passed using the shared upstream Ruff configuration fetched from `basmith7/workflows` (`ruff.toml` blob `607cd19e5312de9fc6e070f656faa56a216e16e8`): `ruff check` reported all checks passed. A default-config Ruff run is not authoritative and reported 52 style differences.
- `npm ci` used the pinned lockfile and installed 134 packages; npm reported 3 advisories (2 moderate, 1 high). Vendor lockfiles were not edited. The overlap gate itself still needs the tracked source and its scan-text cache.
- Local environment: Python 3.14.6, Node 26.13.1, Git 2.55.0, gh 2.96.0; `cargo`/`rustc` and `uv` were initially absent. Python and Node dependencies now exist only in ignored `vendor/cna/.venv` and `vendor/cna/node_modules`.

## P00-01 scope work

- Added `docs/evidence/P00-01-scope-expected.md` before the product matrix. It records the independent source-derived expected counts: 9 scenarios, 4 module switch combinations, 36 scenario/mode cells, and exactly one G4 alpha cell (Graziani's Offensive, Land-only, GT 1/1–6/3).
- Added `docs/planning/Product_Scope_Matrix.md` and expanded the README stub. The matrix maps all nine scenario IDs/names/date intervals against four full-fidelity module modes; distinguishes the single Land-only alpha from later scope; records Windows/Linux targets, local-only baseline, role/player-count verification, rights and hardware gates. Owner sign-off, archive hash verification, team-size claims and target hardware remain pending.
- Added `scripts/test_product_scope.py`. `python -m pytest scripts/test_product_scope.py scripts/test_cna_backlog.py`: **10 passed**. The new test initially exposed a parser bug in its four-mode-table selection; the test was corrected and the rerun passed. This validates scope documentation only, not game behavior.
- `python scripts/cna_backlog.py validate`: 145 detailed drafts structurally valid. Independent local issue-draft audit: 145 drafts, 6,567–8,367 characters each, zero missing cited paths/case IDs/placeholders. Source accuracy remains subject to implementation-time review.
- GitHub tracking readback passed: 145/145 issues open with canonical task IDs; all have their P00–P12 phase label and G0–G12 milestone. The 13 milestones and 13 phase labels plus 9 topic/blocker labels were created/reused; template labels were preserved. `blocked-fidelity` is applied to P00-02 and P01-09.

## Next actions

1. Push the reviewed P00-01 scope/README/test/evidence commit; keep issue #1 open until the project owner signs the scope matrix.
2. Resume the ordered G0 queue: P00-02 is blocked until the exact two archives are supplied; complete P00-03/P00-04 reuse evidence and ADR without merging unlicensed code or selecting the final stack prematurely.
3. Add and verify project CI under P00-06 before relying on remote CI as a completion gate; branch protection remains unchanged and the solo direct-to-main evidence process stays explicit.
4. Before every issue change, recheck origin/branch/status/remote SHA; commit only reviewed task files, push normally to unprotected `main`, verify the exact SHA and required CI once configured, comment evidence, and close only when all technical and human gates are satisfied.
