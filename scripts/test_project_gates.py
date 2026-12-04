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


def test_p00_07_proposal_keeps_hardware_and_release_review_pending():
    proposal = (ROOT / "docs/planning/P00-07-architecture-proposal.md").read_text(
        encoding="utf-8"
    )
    entry = (ROOT / "prototype/renderer-benchmark/index.html").read_text(
        encoding="utf-8"
    )
    javascript = (ROOT / "prototype/renderer-benchmark/benchmark.js").read_text(
        encoding="utf-8"
    )

    assert "final stack/version and hardware decisions remain open" in proposal
    assert (
        "Target PC, display resolution, minimum memory, performance budget" in proposal
    )
    assert "no target measurement" in proposal
    assert "mandatory pre-release gate" in proposal
    assert "Start 30-second run" in entry
    assert "Measurements describe this browser and machine only" in javascript
    assert "fetch(" not in javascript
    assert "XMLHttpRequest" not in javascript
