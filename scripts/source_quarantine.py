"""Validate the typed, source-only inventory of unresolved P01-09 inputs."""

from __future__ import annotations

import argparse
import json
import sys
from collections.abc import Mapping
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
QUARANTINE = Path("docs/data/source-conflict-quarantine.json")
AUDIT_MANIFEST = Path("docs/planning/Audit_Manifest.json")
ALLOWED_STATES = {"unresolved", "unverified", "source_gap", "documented_non_weapon"}
ALLOWED_KINDS = {
    "ambiguous_source_reading",
    "conflicting_source_readings",
    "inferred_value",
    "missing_source_value",
    "secondary_source_only",
    "source_gap",
    "source_interpretation_conflict",
    "unverified_adaptation_value",
}


class QuarantineError(ValueError):
    """Raised when the quarantine inventory is incomplete or stale."""


def _read_json(path: Path, label: str) -> Any:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise QuarantineError(f"{label}: cannot read valid UTF-8 JSON: {exc}") from exc


def _pointer(document: Any, pointer: str, label: str) -> Any:
    if pointer == "":
        return document
    if not pointer.startswith("/"):
        raise QuarantineError(f"{label}: JSON pointer must start with '/'")
    value = document
    for token in pointer[1:].split("/"):
        token = token.replace("~1", "/").replace("~0", "~")
        try:
            if isinstance(value, list):
                value = value[int(token)]
            elif isinstance(value, dict):
                value = value[token]
            else:
                raise KeyError(token)
        except (IndexError, KeyError, TypeError, ValueError) as exc:
            raise QuarantineError(
                f"{label}: pointer {pointer!r} does not resolve"
            ) from exc
    return value


def validate_quarantine(
    root: Path = ROOT, document: Mapping[str, Any] | None = None
) -> dict[str, int]:
    root = root.resolve()
    quarantine = (
        dict(document)
        if document is not None
        else _read_json(root / QUARANTINE, str(QUARANTINE))
    )
    if set(quarantine) != {
        "schema_version",
        "stage",
        "scope",
        "runtime_calculation_guard",
        "source_pin",
        "evidence_path",
        "records",
    }:
        raise QuarantineError(
            "quarantine inventory has unknown or missing top-level fields"
        )
    if quarantine["schema_version"] != 1 or isinstance(
        quarantine["schema_version"], bool
    ):
        raise QuarantineError("quarantine inventory schema_version must be 1")
    if quarantine["stage"] != "P01-09A":
        raise QuarantineError("quarantine inventory stage must be P01-09A")
    if quarantine["scope"] != "source_conflict_inventory_only":
        raise QuarantineError(
            "P01-09A scope must remain source_conflict_inventory_only"
        )
    if quarantine["runtime_calculation_guard"] != "not_claimed_by_stage_P01-09A":
        raise QuarantineError(
            "runtime calculation guard is outside P01-09A stage acceptance"
        )

    manifest = _read_json(root / AUDIT_MANIFEST, str(AUDIT_MANIFEST))
    pin = {
        "commit": manifest.get("source_commit"),
        "tree": manifest.get("source_tree_sha1"),
    }
    if quarantine["source_pin"] != pin:
        raise QuarantineError(
            "quarantine inventory source pin differs from Audit_Manifest.json"
        )

    evidence_path = quarantine["evidence_path"]
    if (
        not isinstance(evidence_path, str)
        or evidence_path.startswith("/")
        or ".." in Path(evidence_path).parts
    ):
        raise QuarantineError("quarantine evidence path is unsafe")
    evidence_file = root / evidence_path
    if not evidence_file.is_file() or evidence_file.is_symlink():
        raise QuarantineError(
            f"quarantine evidence is missing or unsafe: {evidence_path}"
        )

    records = quarantine["records"]
    if not isinstance(records, list) or not records:
        raise QuarantineError("quarantine inventory records must be a nonempty list")
    ids: set[str] = set()
    total_observations = 0
    for index, record in enumerate(records):
        label = f"records[{index}]"
        if not isinstance(record, dict):
            raise QuarantineError(f"{label}: expected an object")
        if set(record) != {
            "id",
            "kind",
            "state",
            "summary",
            "observations",
            "evidence_anchor",
        }:
            raise QuarantineError(f"{label}: unknown or missing fields")
        record_id = record["id"]
        if not isinstance(record_id, str) or not record_id or record_id in ids:
            raise QuarantineError(f"{label}: id must be nonempty and unique")
        ids.add(record_id)
        if record["kind"] not in ALLOWED_KINDS:
            raise QuarantineError(f"{label}: unrecognized typed conflict kind")
        if record["state"] not in ALLOWED_STATES:
            raise QuarantineError(f"{label}: unrecognized or cleared quarantine state")
        if not isinstance(record["summary"], str) or not record["summary"].strip():
            raise QuarantineError(f"{label}: summary is required")
        if not isinstance(record["evidence_anchor"], str) or not record[
            "evidence_anchor"
        ].startswith("#"):
            raise QuarantineError(f"{label}: evidence_anchor must identify a section")
        observations = record["observations"]
        if not isinstance(observations, list):
            raise QuarantineError(f"{label}: observations must be a list")
        for obs_index, observation in enumerate(observations):
            obs_label = f"{label}.observations[{obs_index}]"
            if not isinstance(observation, dict):
                raise QuarantineError(f"{obs_label}: expected an object")
            if "path" in observation:
                if set(observation) not in (
                    {"path", "pointer", "expected"},
                    {"path", "pointer", "expected_fields"},
                ):
                    raise QuarantineError(
                        f"{obs_label}: invalid source observation fields"
                    )
                path = observation["path"]
                if (
                    not isinstance(path, str)
                    or path.startswith("/")
                    or ".." in Path(path).parts
                ):
                    raise QuarantineError(f"{obs_label}: unsafe source path")
                source_path = root / path
                if source_path.is_symlink() or not source_path.is_file():
                    raise QuarantineError(
                        f"{obs_label}: missing or unsafe source path {path}"
                    )
                source_document = _read_json(source_path, path)
                actual = _pointer(source_document, observation["pointer"], obs_label)
                expected_fields = observation.get("expected_fields")
                if expected_fields is not None:
                    if (
                        not isinstance(actual, dict)
                        or not isinstance(expected_fields, dict)
                        or not expected_fields
                        or any(
                            key not in actual or actual[key] != value
                            for key, value in expected_fields.items()
                        )
                    ):
                        raise QuarantineError(
                            f"{obs_label}: pinned source observation changed"
                        )
                elif actual != observation["expected"]:
                    raise QuarantineError(
                        f"{obs_label}: pinned source observation changed"
                    )
            elif set(observation) == {
                "collection_path",
                "pointer",
                "expected_count",
                "required_source",
            }:
                path = observation["collection_path"]
                if (
                    not isinstance(path, str)
                    or path.startswith("/")
                    or ".." in Path(path).parts
                ):
                    raise QuarantineError(f"{obs_label}: unsafe collection path")
                source_path = root / path
                if source_path.is_symlink() or not source_path.is_file():
                    raise QuarantineError(
                        f"{obs_label}: missing or unsafe collection path {path}"
                    )
                source_document = _read_json(source_path, path)
                collection = _pointer(
                    source_document, observation["pointer"], obs_label
                )
                if (
                    not isinstance(collection, list)
                    or len(collection) != observation["expected_count"]
                ):
                    raise QuarantineError(
                        f"{obs_label}: source collection count changed"
                    )
                if any(
                    observation["required_source"] not in row.get("sources", [])
                    for row in collection
                ):
                    raise QuarantineError(
                        f"{obs_label}: a collection row lost its required provenance"
                    )
            elif set(observation) == {"external_source", "sha256", "label", "values"}:
                if (
                    observation["external_source"]
                    != "verified_print_reference_archive_outside_git"
                    or observation["sha256"]
                    != "395f02643aac28e1973946356000829e695a2d749adf9b70baef3617c764a10e"
                ):
                    raise QuarantineError(
                        f"{obs_label}: external source identity is not the verified archive"
                    )
                if (
                    not isinstance(observation["values"], list)
                    or not observation["values"]
                ):
                    raise QuarantineError(
                        f"{obs_label}: external source values are required"
                    )
                if observation["values"] != [
                    {"group": "CW 01–48", "cpa": 25},
                    {"group": "DE 01–48", "cpa": 25},
                    {"group": "IT 01–48", "cpa": 20},
                ]:
                    raise QuarantineError(
                        f"{obs_label}: adaptation readings changed; keep them quarantined"
                    )
            elif set(observation) == {"source_case", "source_note"}:
                if (
                    observation["source_case"] != "20.67"
                    or "not present" not in observation["source_note"].lower()
                ):
                    raise QuarantineError(
                        f"{obs_label}: source gap must identify missing case 20.67 chart"
                    )
            else:
                raise QuarantineError(f"{obs_label}: malformed source observation")
            total_observations += 1

    required_ids = {
        "national-id-codes",
        "vv-toe-token",
        "german-c-d-cpa",
        "german-v-close-assault",
        "german-weapon-chart-rows",
        "br20-january-1942",
        "axis-coastal-ship-capacities",
        "commonwealth-fleet-ratings",
        "printed-flak-boxes",
        "sgsu-cpa",
        "italian-40-9-type",
        "axis-replacement-chart-20-67",
    }
    if ids != required_ids:
        missing = sorted(required_ids - ids)
        extra = sorted(ids - required_ids)
        raise QuarantineError(
            f"quarantine inventory coverage mismatch; missing={missing}, extra={extra}"
        )

    by_id = {record["id"]: record for record in records}
    if len(by_id["national-id-codes"]["observations"]) != 14:
        raise QuarantineError("national ID quarantine must enumerate all 14 null IDs")
    if len(by_id["commonwealth-fleet-ratings"]["observations"]) != 19:
        raise QuarantineError("Commonwealth fleet quarantine must cover all 19 ships")
    if (
        by_id["axis-coastal-ship-capacities"]["observations"]
        and len(by_id["axis-coastal-ship-capacities"]["observations"]) != 4
    ):
        raise QuarantineError(
            "coastal ship quarantine must enumerate all four counters"
        )
    if len(by_id["printed-flak-boxes"]["observations"]) != 4:
        raise QuarantineError("printed flak quarantine must enumerate all four boxes")

    return {"records": len(records), "observations": total_observations}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check",
        action="store_true",
        help="validate the checked-in quarantine inventory",
    )
    parser.parse_args()
    try:
        result = validate_quarantine()
    except QuarantineError as exc:
        print(f"source_quarantine: FAIL: {exc}", file=sys.stderr)
        return 1
    print(
        "source_quarantine: OK; "
        f"{result['records']} typed conflict groups / {result['observations']} source observations; "
        "runtime calculation guard is not claimed by this stage"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
