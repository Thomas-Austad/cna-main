"""Check root CI configuration for pinned, read-only, cross-platform checks."""

from __future__ import annotations

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github/workflows/ci.yml"


RUST_CI_STEPS = (
    ("Format deterministic Rust clock engine", "engine", "cargo fmt -- --check"),
    (
        "Lint deterministic Rust clock engine",
        "engine",
        "cargo clippy --locked --all-targets -- -D warnings",
    ),
    ("Test deterministic Rust clock engine", "engine", "cargo test --locked"),
    (
        "Format crash-safe headless persistence boundary",
        "runtime",
        "cargo fmt --all -- --check",
    ),
    (
        "Lint crash-safe headless persistence boundary",
        "runtime",
        "cargo clippy --locked --all-targets -- -D warnings",
    ),
    ("Test crash-safe headless persistence boundary", "runtime", "cargo test --locked"),
    (
        "Self-test crash-safe headless persistence boundary",
        "runtime",
        "cargo run --locked --bin cna-headless -- --self-test",
    ),
)


def _assert_rust_ci_steps_are_isolated(content: str) -> None:
    assert not re.search(r"^    (?:if|continue-on-error):", content, re.MULTILINE)
    headers = list(re.finditer(r"^      - name: ([^\n]+)$", content, re.MULTILINE))
    blocks = [
        (
            match.group(1),
            content[
                match.start() : (
                    headers[index + 1].start()
                    if index + 1 < len(headers)
                    else len(content)
                )
            ],
        )
        for index, match in enumerate(headers)
    ]
    expected_names = [name for name, _, _ in RUST_CI_STEPS]
    observed_names = [name for name, _ in blocks if name in expected_names]
    assert observed_names == expected_names

    block_by_name = dict(blocks)
    for name, working_directory, command in RUST_CI_STEPS:
        block = block_by_name[name]
        assert re.findall(
            r"^        working-directory: ([^\n]+)$", block, re.MULTILINE
        ) == [working_directory]
        assert re.findall(r"^        run: ([^\n]+)$", block, re.MULTILINE) == [command]
        assert not re.search(r"^        (?:if|continue-on-error):", block, re.MULTILINE)

    observed_cargo_commands = re.findall(
        r"^        run: (cargo [^\n]+)$", content, re.MULTILINE
    )
    assert observed_cargo_commands == [command for _, _, command in RUST_CI_STEPS]


def _rust_ci_guard_rejects(content: str) -> bool:
    try:
        _assert_rust_ci_steps_are_isolated(content)
    except AssertionError:
        return True
    return False


def test_P00_06_workflow_runs_on_push_and_pull_request() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert re.search(r"^  push:\n    branches: \[main\]$", content, re.MULTILINE)
    assert re.search(
        r"^  pull_request:\n    branches: \[main\]$", content, re.MULTILINE
    )
    assert "  workflow_dispatch:" in content


def test_P00_06_workflow_uses_read_only_permissions_and_windows_linux() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert re.search(r"^permissions:\n  contents: read$", content, re.MULTILINE)
    assert "os: [ubuntu-latest, windows-latest]" in content
    assert "persist-credentials: false" in content


def test_P00_06_external_actions_are_pinned_to_full_commits() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    pins = re.findall(
        r"^[ \t]+uses: ([^\s]+)@([0-9a-f]{40}) # (v\d+(?:\.\d+\.\d+)?)$",
        content,
        re.MULTILINE,
    )
    assert pins == [
        (
            "actions/checkout",
            "3d3c42e5aac5ba805825da76410c181273ba90b1",
            "v7.0.1",
        ),
        (
            "actions/setup-python",
            "6d4fd22b20465ccc0f7354476588e8df7c9ca0e0",
            "v7.1.0",
        ),
        (
            "actions/setup-node",
            "249970729cb0ef3589644e2896645e5dc5ba9c38",
            "v6",
        ),
    ]


def test_P00_06_ci_dependency_is_pinned() -> None:
    requirements = (ROOT / "requirements-ci.txt").read_text(encoding="utf-8")
    assert requirements.splitlines() == ["pytest==9.1.1", "ruff==0.17.3"]


def test_P00_06_workflow_runs_every_repository_test_file() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    for path in (
        "scripts/test_cna_backlog.py",
        "scripts/test_cna_source_import.py",
        "scripts/test_engine_reuse_audit.py",
        "scripts/test_issue_traceability.py",
        "scripts/test_rights_inventory.py",
        "scripts/test_ci_configuration.py",
        "scripts/test_product_scope.py",
        "scripts/test_project_gates.py",
        "scripts/test_upstream_data_gate.py",
        "scripts/test_run_upstream_tests.py",
        "scripts/test_table_manifest.py",
        "scripts/test_errata_overlays.py",
        "scripts/test_map_pipeline.py",
        "scripts/test_oa_manifest.py",
        "scripts/scenario_manifest.py",
        "scripts/test_scenario_manifest.py",
        "scripts/schedule_manifest.py",
        "scripts/test_schedule_manifest.py",
        "scripts/spi_trace_audit.py",
        "scripts/test_spi_trace_audit.py",
        "scripts/content_bundle.py",
        "scripts/test_content_bundle.py",
        "scripts/setup_contract.py",
        "scripts/test_setup_contract.py",
        "scripts/source_quarantine.py",
        "scripts/test_source_quarantine.py",
    ):
        assert path in content
    assert (
        "scripts/test_setup_contract.py"
        not in content.split("- name: Test repository checks", 1)[1].split(
            "- name:", 1
        )[0]
    )
    assert "uv sync --locked --all-groups" in content
    assert (
        "uv run --locked --all-groups python -m pytest ../../scripts/test_setup_contract.py"
        in content
    )
    assert content.index("uv sync --locked --all-groups") < content.index(
        "../../scripts/test_setup_contract.py"
    )


def test_P00_02_workflow_verifies_the_pinned_vendor_tree() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert "python scripts/cna_backlog.py verify-source" in content
    assert "scripts/test_cna_source_import.py" in content


def test_P07_01_workflow_fetches_the_exact_historical_hotseat_producer() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    fetch = (
        "git fetch --no-tags --depth=1 origin 6ec196ea144f028c2457414037e211a9e91aaf36"
    )
    assert fetch in content
    assert content.index(fetch) < content.index(
        "Test crash-safe headless persistence boundary"
    )
    prior_fetch = (
        "git fetch --no-tags --depth=1 origin 44eea92d1530a65008b5245bc04434acc8f7b4ea"
    )
    assert prior_fetch in content
    assert content.index(prior_fetch) < content.index(
        "Test source-bound setup contract producer"
    )

    assert (
        "git fetch --no-tags --depth=1 origin 9213e59da90c4d371cfe3b534c27e0085381143e"
        in content
    )

    fleet_fetch = (
        "git fetch --no-tags --depth=1 origin 6406e6429e71124618bd864a7ef96ddb647c87c9"
    )
    assert fleet_fetch in content
    assert content.index(fleet_fetch) < content.index(
        "Test source-bound setup contract producer"
    )
    materialization_fetch = (
        "git fetch --no-tags --depth=1 origin e9f8c5cd5b804833144aa527521bb713597d5b5c"
    )
    assert materialization_fetch in content
    assert content.index(materialization_fetch) < content.index(
        "Test source-bound setup contract producer"
    )
    hq_applicability_fetch = (
        "git fetch --no-tags --depth=1 origin 7d8d95ca9f0543369e258bdf6a2a7e68973898e2"
    )
    assert hq_applicability_fetch in content
    assert content.index(hq_applicability_fetch) < content.index(
        "Test source-bound setup contract producer"
    )
    land_mode_fetch = (
        "git fetch --no-tags --depth=1 origin 29722620da27e7ce790fa9acf60794df9cb0bc20"
    )
    assert land_mode_fetch in content
    assert content.index(land_mode_fetch) < content.index(
        "Test source-bound setup contract producer"
    )
    reviewed_strength_fetch = (
        "git fetch --no-tags --depth=1 origin 7d5a6ed922ec2301de5b53f676fafeba6b82abad"
    )
    assert reviewed_strength_fetch in content
    assert content.index(reviewed_strength_fetch) < content.index(
        "Test source-bound setup contract producer"
    )
    conditional_strength_fetch = (
        "git fetch --no-tags --depth=1 origin a6f91435dda574faf2178f9b06e0ddbd4122a77f"
    )
    assert conditional_strength_fetch in content
    assert content.index(conditional_strength_fetch) < content.index(
        "Test source-bound setup contract producer"
    )


def test_P02_05_workflow_checks_the_locked_rust_clock_on_both_platforms() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert "os: [ubuntu-latest, windows-latest]" in content
    assert "UV_PROJECT_ENVIRONMENT: ${{ github.workspace }}/.venv" in content
    assert content.index("Install locked upstream source dependencies") < content.index(
        "Format crash-safe headless persistence boundary"
    )
    _assert_rust_ci_steps_are_isolated(content)


def test_P02_05_rust_step_guard_rejects_combined_or_optional_commands() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    recombined = content.replace(
        "        run: cargo fmt -- --check",
        "        run: cargo fmt -- --check && cargo test --locked",
        1,
    )
    conditional = content.replace(
        "        run: cargo fmt -- --check",
        "        if: always()\n        run: cargo fmt -- --check",
        1,
    )
    continue_on_error = content.replace(
        "        run: cargo fmt -- --check",
        "        continue-on-error: true\n        run: cargo fmt -- --check",
        1,
    )
    optional_job = content.replace(
        "  planning-and-traceability:\n",
        "  planning-and-traceability:\n    continue-on-error: true\n",
        1,
    )
    conditional_job = content.replace(
        "  planning-and-traceability:\n",
        "  planning-and-traceability:\n    if: false\n",
        1,
    )
    assert recombined != content
    assert conditional != content
    assert continue_on_error != content
    assert optional_job != content
    assert conditional_job != content
    assert _rust_ci_guard_rejects(recombined)
    assert _rust_ci_guard_rejects(conditional)
    assert _rust_ci_guard_rejects(continue_on_error)
    assert _rust_ci_guard_rejects(optional_job)
    assert _rust_ci_guard_rejects(conditional_job)


def test_P00_06_workflow_lints_and_formats_the_audit_tools() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert "python -m ruff check --isolated" in content
    assert "python -m ruff format --isolated --check" in content
    for path in (
        "scripts/cna_source_import.py",
        "scripts/test_cna_source_import.py",
        "scripts/test_engine_reuse_audit.py",
        "scripts/rights_inventory.py",
        "scripts/test_rights_inventory.py",
        "scripts/traceability.py",
        "scripts/test_issue_traceability.py",
        "scripts/test_ci_configuration.py",
        "scripts/test_product_scope.py",
        "scripts/project_gates.py",
        "scripts/test_project_gates.py",
        "scripts/test_upstream_data_gate.py",
        "scripts/run_upstream_tests.py",
        "scripts/test_run_upstream_tests.py",
        "scripts/table_manifest.py",
        "scripts/test_table_manifest.py",
        "scripts/errata_overlays.py",
        "scripts/test_errata_overlays.py",
        "scripts/test_map_pipeline.py",
        "scripts/oa_manifest.py",
        "scripts/test_oa_manifest.py",
        "scripts/scenario_manifest.py",
        "scripts/test_scenario_manifest.py",
        "scripts/schedule_manifest.py",
        "scripts/test_schedule_manifest.py",
        "scripts/spi_trace_audit.py",
        "scripts/test_spi_trace_audit.py",
        "scripts/content_bundle.py",
        "scripts/test_content_bundle.py",
        "scripts/setup_contract.py",
        "scripts/test_setup_contract.py",
        "scripts/source_quarantine.py",
        "scripts/test_source_quarantine.py",
    ):
        assert path in content


def test_P01_01_workflow_runs_clean_upstream_and_ui_checks() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    for command in (
        "uv sync --locked --all-groups",
        "tools/check_data.py",
        "tools/map_build.py --check",
        "tools/map_seams.py --check",
        "tools/map_render.py --check",
        "tools/check_coverage.py --sections 1-65",
        "scripts/test_upstream_data_gate.py",
        "scripts/run_upstream_tests.py",
        "npm ci --ignore-scripts",
        "npm run build",
    ):
        assert command in content


def test_P01_02_workflow_checks_generated_manifest_and_strict_table_loaders() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert "scripts/table_manifest.py --check" in content
    assert "../../scripts/test_table_manifest.py" in content


def test_P01_03_workflow_checks_errata_overlay_artifact_and_application() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert "scripts/errata_overlays.py --check" in content
    assert "../../scripts/test_errata_overlays.py" in content
    assert "scripts/errata_overlays.py" in content
    assert "scripts/test_errata_overlays.py" in content
    assert content.index("uv sync --locked --all-groups") < content.index(
        "../../scripts/test_errata_overlays.py -q -p no:cacheprovider"
    )


def test_P01_05_workflow_checks_the_generated_oa_catalog_after_sync() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert "oa_manifest.py --check" in content
    assert "../../scripts/test_oa_manifest.py -q -p no:cacheprovider" in content
    assert content.index("uv sync --locked --all-groups") < content.index(
        "../../scripts/test_oa_manifest.py -q -p no:cacheprovider"
    )


def test_P01_06_workflow_checks_scenario_catalog_after_sync() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert "scenario_manifest.py --check" in content
    assert "../../scripts/test_scenario_manifest.py -q -p no:cacheprovider" in content
    assert content.index("uv sync --locked --all-groups") < content.index(
        "../../scripts/test_scenario_manifest.py -q -p no:cacheprovider"
    )


def test_P01_07_workflow_checks_schedule_catalog_after_sync() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert "schedule_manifest.py --check" in content
    assert "../../scripts/test_schedule_manifest.py -q -p no:cacheprovider" in content
    assert content.index("uv sync --locked --all-groups") < content.index(
        "../../scripts/test_schedule_manifest.py -q -p no:cacheprovider"
    )


def test_P01_08_workflow_audits_source_badges_and_register() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert "python scripts/spi_trace_audit.py --check" in content
    assert "scripts/test_spi_trace_audit.py" in content


def test_P01_10_content_bundle_gate_follows_source_conformance() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert "python scripts/content_bundle.py --check" in content
    assert "python scripts/content_bundle.py --test-migrations" in content
    assert "python scripts/content_bundle.py --test-compatibility" in content
    assert "scripts/test_content_bundle.py" in content
    assert content.index("Validate rights inventory") < content.index(
        "Verify versioned content bundles and migration report"
    )
    assert content.index("Validate pinned upstream data") < content.index(
        "Verify versioned content bundles and migration report"
    )
    assert content.index("Run all locally runnable upstream tests") < content.index(
        "Verify versioned content bundles and migration report"
    )
    assert content.index(
        "Verify versioned content bundles and migration report"
    ) < content.index("Run registered content schema migration tests")
    assert content.index("Run registered content compatibility tests") < content.index(
        "Verify versioned content bundles and migration report"
    )
    compatibility = json.loads(
        (ROOT / "docs/data/content-bundle-compatibility.json").read_text(
            encoding="utf-8"
        )
    )
    for decision in compatibility["decisions"]:
        for test_path in decision["tests"]:
            assert test_path in content
