"""Check root CI configuration for pinned, read-only, cross-platform checks."""

from __future__ import annotations

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github/workflows/ci.yml"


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


def test_P02_05_workflow_checks_the_locked_rust_clock_on_both_platforms() -> None:
    content = WORKFLOW.read_text(encoding="utf-8")
    assert "os: [ubuntu-latest, windows-latest]" in content
    assert "working-directory: engine" in content
    assert "cargo fmt -- --check" in content
    assert "cargo test --locked" in content
    assert "cargo clippy --locked --all-targets -- -D warnings" in content
    assert "UV_PROJECT_ENVIRONMENT: ${{ github.workspace }}/.venv" in content
    assert content.index("Install locked upstream source dependencies") < content.index(
        "Check crash-safe headless persistence boundary"
    )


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
