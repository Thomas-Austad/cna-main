"""Fail-closed project policy for private-development and release readiness.

This module records policy logic only. Callers must provide evidence-backed
values; it does not infer rights, approval, or hardware results from files.
Any future packaging or release command must call ``release_is_allowed`` and
fail closed. There is no release command in the project today.
"""

from __future__ import annotations

from dataclasses import dataclass, fields


@dataclass(frozen=True)
class PrivateDevelopmentEvidence:
    approved_scope: bool
    source_snapshot_verified: bool
    reuse_assessment_complete: bool
    private_inventory_current: bool
    included_component_provenance_and_notices_verified: bool
    unresolved_assets_excluded_from_game_packages: bool
    repository_private_and_noncommercial: bool


@dataclass(frozen=True)
class ReleasePackageEvidence:
    exact_package_inventory_reviewed: bool
    required_notices_included: bool
    no_unresolved_or_unlicensed_assets_included: bool


@dataclass(frozen=True)
class HumanReleaseClearance:
    rights_review_complete: bool
    title_review_complete: bool
    distribution_authorized: bool
    evidence_reference: str


def private_development_is_allowed(evidence: PrivateDevelopmentEvidence) -> bool:
    """Allow private work only when every applicable readiness check is true."""
    return all(getattr(evidence, item.name) is True for item in fields(evidence))


def release_is_allowed(
    private_evidence: PrivateDevelopmentEvidence,
    package_evidence: ReleasePackageEvidence,
    human_clearance: HumanReleaseClearance,
) -> bool:
    """Require readiness, exact package evidence, and recorded human clearances."""
    return (
        private_development_is_allowed(private_evidence)
        and all(
            getattr(package_evidence, item.name) is True
            for item in fields(package_evidence)
        )
        and all(
            getattr(human_clearance, item.name) is True
            for item in fields(human_clearance)
            if item.name != "evidence_reference"
        )
        and bool(human_clearance.evidence_reference.strip())
    )
