"""Validate, resolve, and catalog the pinned scenario inheritance graph."""

from __future__ import annotations

import argparse
import copy
import hashlib
import json
import os
import re
import tempfile
from collections import Counter
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import table_manifest

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "vendor" / "cna" / "data"
OUTPUT_PATH = ROOT / "docs" / "data" / "scenario-manifest.json"
AUDIT_MANIFEST_PATH = ROOT / "docs" / "planning" / "Audit_Manifest.json"
NATIONS = ("cw", "de", "it")
SCENARIO_IDS = (
    "scenario:campaign-game",
    "scenario:desert-fox-campaign",
    "scenario:grazianis-offensive",
    "scenario:italian-campaign",
    "scenario:operation-crusader",
    "scenario:rommels-arrival",
    "scenario:short-campaign-game",
    "scenario:the-last-chance",
    "scenario:the-long-retreat",
)
BLOCK_FIELDS = ("initiative", "construction", "victory", "abstractions")
SIDES = ("axis", "cw")
HEX_KEYS = {
    "entry_hex",
    "hex",
    "hexes",
    "minefields",
    "of",
    "railroad_ends",
    "west_of",
}
HEXSIDE_KEYS = {"road_hexsides_built", "railroad_hexsides_built"}
HEX_ID = re.compile(r"^[A-EM][0-9]{4}$")
UNIT_ID = re.compile(r"^unit:(cw|de|it):[a-z0-9][a-z0-9-]*$")


class ScenarioManifestError(ValueError):
    """Actionable scenario-schema, inheritance, or reference failure."""


@dataclass(frozen=True)
class ScenarioRecord:
    scenario_id: str
    source_file: str
    source_sha256: str
    parent_id: str | None
    inheritance_chain: tuple[str, ...]
    provided_blocks: tuple[str, ...]
    effective: dict[str, Any]
    block_provenance: dict[str, Any]
    counts: dict[str, Any]


@dataclass(frozen=True)
class ScenarioCatalog:
    source_pin: dict[str, str]
    source_files: tuple[dict[str, Any], ...]
    validation_inputs: tuple[dict[str, str], ...]
    records: tuple[ScenarioRecord, ...]
    counts: dict[str, Any]

    def manifest(self) -> dict[str, Any]:
        return {
            "schema_version": 1,
            "source_pin": self.source_pin,
            "merge_contract": {
                "metadata": "Each scenario supplies its own id/name/group/sources/start/end and optional notes; parent metadata does not flow into a child.",
                "top_level_blocks": "initiative, construction, victory and abstractions are whole-block replacements; missing blocks inherit as whole values.",
                "sides": "Merge the axis/cw side maps, then replace each named side-level block as a whole. Do not recursively merge or concatenate values inside a block.",
            },
            "source_files": list(self.source_files),
            "validation_inputs": list(self.validation_inputs),
            "summary": self.counts,
            "scenarios": [
                {
                    "id": record.scenario_id,
                    "source_file": record.source_file,
                    "source_sha256": record.source_sha256,
                    "parent_id": record.parent_id,
                    "inheritance_chain": list(record.inheritance_chain),
                    "provided_blocks": list(record.provided_blocks),
                    "block_provenance": record.block_provenance,
                    "counts": record.counts,
                    "scenario": record.effective,
                }
                for record in self.records
            ],
            "runtime_consumer": None,
            "runtime_disposition": "Validated source catalog; no game runtime consumes it yet.",
        }


def _sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _read_json(path: Path, label: str) -> dict[str, Any]:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as exc:
        raise ScenarioManifestError(f"{label}: invalid or missing JSON: {exc}") from exc
    if not isinstance(value, dict):
        raise ScenarioManifestError(f"{label} /: expected an object")
    return value


def _load_table(table_id: str, data_dir: Path) -> dict[str, Any]:
    try:
        table = table_manifest.load_table(table_id, data_dir=data_dir)
    except table_manifest.TableLoadError as exc:
        raise ScenarioManifestError(str(exc)) from exc
    return dict(table.document)


def _pointer(parent: str, token: str | int) -> str:
    escaped = str(token).replace("~", "~0").replace("/", "~1")
    return f"{parent}/{escaped}"


def _load_references(data_dir: Path) -> dict[str, Any]:
    schema_dir = data_dir / "schema"
    unit_ids: set[str] = set()
    formations: set[str] = set()
    for nation in NATIONS:
        path = data_dir / "oa" / f"{nation}.json"
        label = f"oa/{path.name}"
        document = _read_json(path, label)
        try:
            table_manifest.validate_table_document("oa", document, schema_dir)
        except table_manifest.TableLoadError as exc:
            raise ScenarioManifestError(f"{label}: {exc}") from exc
        if document["nation"] != nation:
            raise ScenarioManifestError(
                f"{label}: nation {document['nation']!r} does not match filename"
            )
        for formation in document["formations"]:
            formations.add(f"{nation}:{formation['id']}")
            for unit in formation["units"]:
                if unit["id"] in unit_ids:
                    raise ScenarioManifestError(
                        f"{label}: duplicate unit ID {unit['id']}"
                    )
                unit_ids.add(unit["id"])

    map_dir = data_dir / "map"
    hexes = {
        row["id"]
        for row in _read_json(map_dir / "hexes.json", "map/hexes.json")["hexes"]
    }
    hexsides = {
        row["key"]
        for row in _read_json(map_dir / "hexsides.json", "map/hexsides.json")[
            "hexsides"
        ]
    }
    places = {
        row["id"]
        for row in _read_json(map_dir / "places.json", "map/places.json")["places"]
    }

    aircraft = {
        row["id"]: row
        for row in _load_table("aircraft-characteristics", data_dir)["rows"]
    }
    air_distances = _load_table("air-off-map-distances", data_dir)
    fixed_air = {
        row["id"] for row in _load_table("fixed-air-facilities", data_dir)["rows"]
    }
    fixed_air.update(row["id"] for row in air_distances.get("commonwealth_bases", []))
    weapons = {row["id"] for row in _load_table("weapon-systems", data_dir)["rows"]}
    return {
        "units": unit_ids,
        "formations": formations,
        "hexes": hexes,
        "hexsides": hexsides,
        "places": places,
        "aircraft": set(aircraft),
        "aircraft_rows": aircraft,
        "fixed_air": fixed_air,
        "weapons": weapons,
    }


def _validate_references(
    scenario_id: str, document: dict[str, Any], references: dict[str, Any]
) -> None:
    errors: list[str] = []

    def walk(value: Any, key: str = "", path: str = "") -> None:
        if isinstance(value, dict):
            for child_key, child in value.items():
                walk(child, child_key, _pointer(path, child_key))
            return
        if isinstance(value, list):
            for index, child in enumerate(value):
                walk(child, key, _pointer(path, index))
            return
        if not isinstance(value, str):
            return

        label = path or "/"
        if UNIT_ID.fullmatch(value) and value not in references["units"]:
            errors.append(f"{scenario_id} {label}: unknown unit {value}")
        elif key == "formation" and value not in references["formations"]:
            errors.append(f"{scenario_id} {label}: unknown formation {value}")
        elif key == "aircraft_id":
            row = references["aircraft_rows"].get(value)
            if row is None:
                errors.append(f"{scenario_id} {label}: unknown aircraft_id {value}")
            elif "alternative_of" in row:
                errors.append(
                    f"{scenario_id} {label}: aircraft_id {value} is an alternative row"
                )
        elif key == "fixed" and value not in references["fixed_air"]:
            errors.append(f"{scenario_id} {label}: unknown fixed air facility {value}")
        elif key == "weapon" and value not in references["weapons"]:
            errors.append(f"{scenario_id} {label}: unknown weapon {value}")
        elif key == "place" and value not in references["places"]:
            errors.append(f"{scenario_id} {label}: unknown place {value}")
        elif (
            key in HEX_KEYS
            and HEX_ID.fullmatch(value)
            and value not in references["hexes"]
        ):
            errors.append(f"{scenario_id} {label}: unknown hex {value}")
        elif key in HEXSIDE_KEYS and value not in references["hexsides"]:
            errors.append(f"{scenario_id} {label}: unknown hexside {value}")

    walk(document)
    if errors:
        raise ScenarioManifestError("\n".join(errors))


def _validate_complete_setup(scenario_id: str, document: dict[str, Any]) -> None:
    required_blocks = (*BLOCK_FIELDS, "sides")
    missing = [block for block in required_blocks if block not in document]
    if missing:
        raise ScenarioManifestError(
            f"{scenario_id}: normalized setup is missing required blocks: "
            f"{', '.join(missing)}"
        )
    sides = document["sides"]
    missing_sides = [side for side in SIDES if side not in sides]
    if missing_sides:
        raise ScenarioManifestError(
            f"{scenario_id}: normalized setup is missing sides: "
            f"{', '.join(missing_sides)}"
        )
    for side in SIDES:
        if "deployments" not in sides[side]:
            raise ScenarioManifestError(
                f"{scenario_id} /sides/{side}: normalized setup is missing deployments"
            )


def _block_names(document: dict[str, Any]) -> tuple[str, ...]:
    result = [field for field in BLOCK_FIELDS if field in document]
    for side in SIDES:
        for block in sorted(document.get("sides", {}).get(side, {})):
            result.append(f"sides.{side}.{block}")
    return tuple(sorted(result))


def _resolve_all(
    documents: dict[str, dict[str, Any]],
) -> tuple[
    dict[str, dict[str, Any]], dict[str, tuple[str, ...]], dict[str, dict[str, Any]]
]:
    resolved: dict[str, dict[str, Any]] = {}
    chains: dict[str, tuple[str, ...]] = {}
    provenances: dict[str, dict[str, Any]] = {}
    visiting: list[str] = []

    def resolve(scenario_id: str) -> dict[str, Any]:
        if scenario_id in resolved:
            return resolved[scenario_id]
        if scenario_id in visiting:
            cycle = " -> ".join([*visiting, scenario_id])
            raise ScenarioManifestError(f"scenario inheritance cycle: {cycle}")
        visiting.append(scenario_id)
        source = documents[scenario_id]
        parent_id = source.get("extends")
        parent = resolve(parent_id) if parent_id is not None else {}
        parent_chain = chains[parent_id] if parent_id is not None else ()
        parent_provenance = provenances.get(parent_id, {}) if parent_id else {}

        effective = {
            key: copy.deepcopy(source[key])
            for key in ("id", "name", "group", "sources", "notes", "start", "end")
            if key in source
        }
        block_provenance: dict[str, Any] = {}
        for field in BLOCK_FIELDS:
            if field in source:
                effective[field] = copy.deepcopy(source[field])
                block_provenance[field] = scenario_id
            elif field in parent:
                effective[field] = copy.deepcopy(parent[field])
                block_provenance[field] = parent_provenance[field]

        side_values = copy.deepcopy(parent.get("sides", {}))
        parent_side_sources = parent_provenance.get("sides", {})
        side_sources = copy.deepcopy(parent_side_sources)
        for side in SIDES:
            child_blocks = source.get("sides", {}).get(side, {})
            if not child_blocks and side not in side_values:
                continue
            side_values.setdefault(side, {})
            side_sources.setdefault(side, {})
            for block_name, block_value in child_blocks.items():
                side_values[side][block_name] = copy.deepcopy(block_value)
                side_sources[side][block_name] = scenario_id
        if side_values:
            effective["sides"] = side_values
            block_provenance["sides"] = side_sources

        chain = (*parent_chain, scenario_id)
        resolved[scenario_id] = effective
        chains[scenario_id] = chain
        provenances[scenario_id] = block_provenance
        visiting.pop()
        return effective

    for scenario_id in sorted(documents):
        resolve(scenario_id)
    return resolved, chains, provenances


def _scenario_counts(document: dict[str, Any]) -> dict[str, Any]:
    deployments: dict[str, int] = {}
    deployment_entries = 0
    unit_references = 0
    formation_references = 0
    for side, side_document in sorted(document.get("sides", {}).items()):
        blocks = side_document.get("deployments", [])
        deployments[side] = len(blocks)
        for block in blocks:
            entries = block.get("units", [])
            deployment_entries += len(entries)
            unit_references += sum("unit" in entry for entry in entries)
            formation_references += sum("formation" in entry for entry in entries)
    return {
        "deployment_blocks_by_side": deployments,
        "deployment_entry_count": deployment_entries,
        "unit_reference_count": unit_references,
        "formation_reference_count": formation_references,
    }


def load_catalog(data_dir: Path = DATA) -> ScenarioCatalog:
    """Validate all nine source scenarios and resolve their explicit inheritance."""
    data_dir = Path(data_dir)
    scenario_dir = data_dir / "scenarios"
    if not scenario_dir.is_dir():
        raise ScenarioManifestError("scenarios/: directory is missing")
    paths = sorted(scenario_dir.glob("*.json"))
    if {path.stem for path in paths} != {
        scenario_id.split(":", 1)[1] for scenario_id in SCENARIO_IDS
    }:
        actual = sorted(path.stem for path in paths)
        raise ScenarioManifestError(
            f"scenarios/: expected files {sorted(scenario_id.split(':', 1)[1] for scenario_id in SCENARIO_IDS)}, found {actual}"
        )

    schema_dir = data_dir / "schema"
    documents: dict[str, dict[str, Any]] = {}
    source_rows: list[dict[str, Any]] = []
    for path in paths:
        label = f"scenarios/{path.name}"
        document = _read_json(path, label)
        try:
            table_manifest.validate_table_document("scenario", document, schema_dir)
        except table_manifest.TableLoadError as exc:
            raise ScenarioManifestError(f"{label}: {exc}") from exc
        scenario_id = document["id"]
        if scenario_id != f"scenario:{path.stem}":
            raise ScenarioManifestError(
                f"{label}: id {scenario_id!r} does not match filename"
            )
        if scenario_id in documents:
            raise ScenarioManifestError(f"{label}: duplicate scenario ID {scenario_id}")
        documents[scenario_id] = document
        source_rows.append(
            {
                "id": scenario_id,
                "path": f"data/scenarios/{path.name}",
                "sha256": _sha256(path),
                "parent_id": document.get("extends"),
                "top_level_keys": sorted(document),
            }
        )

    if set(documents) != set(SCENARIO_IDS):
        raise ScenarioManifestError(
            f"scenarios/: unexpected ID set {sorted(documents)}"
        )
    for scenario_id, document in documents.items():
        parent_id = document.get("extends")
        if parent_id is not None and parent_id not in documents:
            raise ScenarioManifestError(
                f"{scenario_id}: extends unknown scenario {parent_id}"
            )
        start = document["start"]
        end = document["end"]
        if (end["game_turn"], end["opstage"]) < (
            start["game_turn"],
            start["opstage"],
        ):
            raise ScenarioManifestError(f"{scenario_id}: end precedes start")

    references = _load_references(data_dir)
    for scenario_id, document in documents.items():
        _validate_references(scenario_id, document, references)

    effective, chains, provenances = _resolve_all(documents)
    records: list[ScenarioRecord] = []
    for scenario_id in sorted(documents):
        document = documents[scenario_id]
        normalized = effective[scenario_id]
        _validate_complete_setup(scenario_id, normalized)
        _validate_references(scenario_id, normalized, references)
        records.append(
            ScenarioRecord(
                scenario_id=scenario_id,
                source_file=f"data/scenarios/{scenario_id.split(':', 1)[1]}.json",
                source_sha256=_sha256(
                    scenario_dir / f"{scenario_id.split(':', 1)[1]}.json"
                ),
                parent_id=document.get("extends"),
                inheritance_chain=chains[scenario_id],
                provided_blocks=_block_names(document),
                effective=normalized,
                block_provenance=provenances[scenario_id],
                counts=_scenario_counts(normalized),
            )
        )

    audit = _read_json(AUDIT_MANIFEST_PATH, "docs/planning/Audit_Manifest.json")
    validation_paths = [
        *(f"data/oa/{nation}.json" for nation in NATIONS),
        "data/map/hexes.json",
        "data/map/hexsides.json",
        "data/map/places.json",
        "data/tables/aircraft-characteristics.json",
        "data/tables/air-off-map-distances.json",
        "data/tables/fixed-air-facilities.json",
        "data/tables/weapon-systems.json",
        "data/schema/scenario.schema.json",
        "data/schema/common.schema.json",
        "data/schema/oa.schema.json",
        "data/schema/aircraft-characteristics.schema.json",
        "data/schema/air-off-map-distances.schema.json",
        "data/schema/fixed-air-facilities.schema.json",
        "data/schema/weapon-systems.schema.json",
    ]
    validation_inputs = tuple(
        {"path": path, "sha256": _sha256(data_dir / path.removeprefix("data/"))}
        for path in validation_paths
    )
    by_group = Counter(record.effective["group"] for record in records)
    counts = {
        "scenario_count": len(records),
        "derived_scenario_count": sum(
            record.parent_id is not None for record in records
        ),
        "scenario_count_by_group": {
            str(group): by_group[group] for group in sorted(by_group)
        },
        "maximum_inheritance_depth": max(
            len(record.inheritance_chain) - 1 for record in records
        ),
        "resolved_scenario_count": len(records),
        "deployment_entry_count_by_scenario": {
            record.scenario_id: record.counts["deployment_entry_count"]
            for record in records
        },
    }
    return ScenarioCatalog(
        source_pin={
            "commit": audit["source_commit"],
            "tree": audit["source_tree_sha1"],
        },
        source_files=tuple(source_rows),
        validation_inputs=validation_inputs,
        records=tuple(records),
        counts=counts,
    )


def manifest_text(data_dir: Path = DATA) -> str:
    return (
        json.dumps(load_catalog(data_dir).manifest(), indent=2, ensure_ascii=False)
        + "\n"
    )


def check_output(path: Path = OUTPUT_PATH, data_dir: Path = DATA) -> None:
    path = Path(path)
    try:
        current = path.read_text(encoding="utf-8")
    except OSError as exc:
        raise ScenarioManifestError(f"{path}: manifest is missing: {exc}") from exc
    if current != manifest_text(data_dir):
        raise ScenarioManifestError(f"{path}: stale generated scenario manifest")


def write_manifest(path: Path = OUTPUT_PATH, data_dir: Path = DATA) -> None:
    """Validate first, then replace the normalized catalog atomically."""
    path = Path(path)
    text = manifest_text(data_dir)
    path.parent.mkdir(parents=True, exist_ok=True)
    temp_name: str | None = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w",
            encoding="utf-8",
            newline="\n",
            dir=path.parent,
            prefix=f".{path.name}.",
            suffix=".tmp",
            delete=False,
        ) as stream:
            temp_name = stream.name
            stream.write(text)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temp_name, path)
    finally:
        if temp_name is not None and Path(temp_name).exists():
            Path(temp_name).unlink()


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify output freshness")
    parser.add_argument("--data-dir", type=Path, default=DATA)
    parser.add_argument("--output", type=Path, default=OUTPUT_PATH)
    args = parser.parse_args(argv)
    try:
        if args.check:
            check_output(args.output, args.data_dir)
            print("scenario-manifest --check: OK")
        else:
            write_manifest(args.output, args.data_dir)
            print(f"wrote {args.output}")
    except ScenarioManifestError as exc:
        print(f"scenario-manifest: {exc}")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
