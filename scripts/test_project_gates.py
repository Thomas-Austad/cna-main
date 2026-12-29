"""Regression tests for the owner's private-work and pre-release gate split."""

from __future__ import annotations

import json
from dataclasses import fields, replace
from pathlib import Path

from project_gates import (
    HumanReleaseClearance,
    PrivateDevelopmentEvidence,
    ReleasePackageEvidence,
    private_development_is_allowed,
    release_is_allowed,
)

ROOT = Path(__file__).resolve().parents[1]


def private_ready() -> PrivateDevelopmentEvidence:
    return PrivateDevelopmentEvidence(
        approved_scope=True,
        source_snapshot_verified=True,
        reuse_assessment_complete=True,
        private_inventory_current=True,
        included_component_provenance_and_notices_verified=True,
        unresolved_assets_excluded_from_game_packages=True,
        repository_private_and_noncommercial=True,
    )


def package_ready() -> ReleasePackageEvidence:
    return ReleasePackageEvidence(
        exact_package_inventory_reviewed=True,
        required_notices_included=True,
        no_unresolved_or_unlicensed_assets_included=True,
    )


def human_clearance() -> HumanReleaseClearance:
    return HumanReleaseClearance(
        rights_review_complete=True,
        title_review_complete=True,
        distribution_authorized=True,
        evidence_reference="human-review-record",
    )


def test_private_development_requires_every_applicable_readiness_check() -> None:
    evidence = private_ready()
    assert private_development_is_allowed(evidence)

    for item in fields(evidence):
        assert not private_development_is_allowed(
            replace(evidence, **{item.name: False})
        ), item.name


def test_pending_external_review_does_not_block_private_work() -> None:
    # Human release clearance is a separate input and is not required for
    # private development once its applicable readiness evidence is complete.
    assert private_development_is_allowed(private_ready())
    assert not release_is_allowed(
        private_ready(),
        package_ready(),
        HumanReleaseClearance(False, False, False, ""),
    )


def test_release_fails_closed_without_each_human_clearance() -> None:
    clearance = human_clearance()
    for item in fields(clearance):
        if item.name == "evidence_reference":
            changed = replace(clearance, evidence_reference=" ")
        else:
            changed = replace(clearance, **{item.name: False})
        assert not release_is_allowed(private_ready(), package_ready(), changed)


def test_release_fails_closed_without_complete_package_evidence() -> None:
    package = package_ready()
    for item in fields(package):
        assert not release_is_allowed(
            private_ready(), replace(package, **{item.name: False}), human_clearance()
        )


def test_release_fails_closed_if_private_readiness_is_lost() -> None:
    evidence = replace(private_ready(), repository_private_and_noncommercial=False)
    assert not release_is_allowed(evidence, package_ready(), human_clearance())


def test_release_passes_only_when_all_package_and_human_evidence_is_present() -> None:
    assert release_is_allowed(private_ready(), package_ready(), human_clearance())


def test_canonical_policy_keeps_p00_05_review_at_release_and_allows_private_p00_07():
    decision = (ROOT / "docs/evidence/P00-05-owner-gate-decision.md").read_text(
        encoding="utf-8"
    )
    rights = (ROOT / "docs/evidence/P00-05-rights-inventory.md").read_text(
        encoding="utf-8"
    )
    roadmap = (ROOT / "docs/planning/Development_Roadmap.md").read_text(
        encoding="utf-8"
    )
    draft = (ROOT / "docs/agent/issue-drafts/P00-07.md").read_text(encoding="utf-8")
    benchmark = (ROOT / "docs/evidence/P00-07-owner-benchmark-deferral.md").read_text(
        encoding="utf-8"
    )
    dependencies = json.loads(
        (ROOT / "docs/agent/issue-drafts/dependencies.json").read_text(encoding="utf-8")
    )

    assert "Continue privately; require review before release" in decision
    assert "mandatory pre-release gate" in decision
    assert "P00-05 (#5) remains open" in decision
    assert "G0 is not declared passed" in decision
    assert "not a pass of G0" in rights
    assert "pre-release gate" in roadmap
    assert "external rights/title and distribution review" in draft
    assert dependencies["P00-07"] == ["P00-03", "P00-04"]
    assert "Bypass the benchmark and resume the autonomous development" in benchmark
    assert "no longer a prerequisite for private work" in benchmark
    assert "explicitly unverified" in benchmark
    for task_id, prerequisites in dependencies.items():
        if task_id.startswith("P01-"):
            assert "P00-05" not in prerequisites
            assert "P00-07" not in prerequisites
    for task_id in ("P12-01", "P12-02", "P12-04", "P12-05", "P12-07"):
        assert "P00-05" in dependencies[task_id]


def test_p00_07_proposal_pins_private_stack_and_defers_hardware_acceptance():
    proposal = (ROOT / "docs/planning/P00-07-architecture-proposal.md").read_text(
        encoding="utf-8"
    )
    manifest = json.loads((ROOT / "client/package.json").read_text(encoding="utf-8"))
    lock = json.loads((ROOT / "client/package-lock.json").read_text(encoding="utf-8"))
    vite_config = (ROOT / "client/vite.config.ts").read_text(encoding="utf-8")
    client_sources = "\n".join(
        path.read_text(encoding="utf-8")
        for path in (ROOT / "client/src").glob("*")
        if path.is_file()
    )
    entry = (ROOT / "prototype/renderer-benchmark/index.html").read_text(
        encoding="utf-8"
    )
    javascript = (ROOT / "prototype/renderer-benchmark/benchmark.js").read_text(
        encoding="utf-8"
    )

    assert (
        "target-PC renderer measurements and performance-budget measurement" in proposal
    )
    assert "not prerequisites to private engineering" in proposal
    assert (
        "No target-PC run, memory budget or performance acceptance is recorded"
        in proposal
    )
    assert "mandatory human P00-05 release gate" in proposal
    assert manifest["dependencies"]["react"] == "19.3.1"
    assert manifest["devDependencies"]["typescript"] == "7.0.2"
    assert manifest["devDependencies"]["vite"] == "8.4.1"
    assert manifest["packageManager"] == "npm@11.21.3"
    assert lock["lockfileVersion"] == 3
    assert ".node-version" in vite_config or "127.0.0.1" in vite_config
    assert "https://" not in client_sources
    # The private local hotseat bridge may use only its fixed same-origin loopback
    # endpoints. Nearby is a read-only, session-bound source preview. Keep arbitrary
    # fetch targets out of the browser client.
    assert client_sources.count('fetch("/api/view"') == 1
    assert client_sources.count('fetch("/api/apply"') == 1
    assert client_sources.count('fetch("/api/nearby"') == 1
    assert client_sources.count('fetch("/api/map-sheet"') == 1
    without_local_bridge_fetches = (
        client_sources.replace('fetch("/api/view"', "")
        .replace('fetch("/api/apply"', "")
        .replace('fetch("/api/nearby"', "")
        .replace('fetch("/api/map-sheet"', "")
    )
    assert "fetch(" not in without_local_bridge_fetches
    assert "XMLHttpRequest" not in client_sources
    assert "WebSocket" not in client_sources
    assert "Start 30-second run" in entry
    assert "Measurements describe this browser and machine only" in javascript
    assert "fetch(" not in javascript
    assert "XMLHttpRequest" not in javascript
