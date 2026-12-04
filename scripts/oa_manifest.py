"""Validate and catalog the pinned organisation-sheet unit records."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import tempfile
from collections import Counter
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import table_manifest

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "vendor" / "cna" / "data"
OUTPUT_PATH = ROOT / "docs" / "data" / "oa-manifest.json"
AUDIT_MANIFEST_PATH = ROOT / "docs" / "planning" / "Audit_Manifest.json"
NATIONS = ("cw", "de", "it")
NON_WEAPON_NOTE = "The Italian 'vv' is not a weapon name"
NON_WEAPON_EXCEPTION = ("it", "unit:it:recam-hq", "vv")


class OAManifestError(ValueError):
    """Actionable organization-sheet schema or cross-reference failure."""


@dataclass(frozen=True)
class OARecord:
    unit_id: str
    name: str
    nation: str
    formation_id: str
    formation_name: str
    source_file: str
    source_references: tuple[str, ...]
    payload: dict[str, Any]
    characteristics_ref: str | None
    weapon_refs: tuple[dict[str, Any], ...]
    special_kind: str | None


@dataclass(frozen=True)
class OACatalog:
    source_pin: dict[str, str]
    source_files: tuple[dict[str, Any], ...]
    validation_tables: tuple[dict[str, str], ...]
    formations: tuple[dict[str, Any], ...]
    records: tuple[OARecord, ...]
    unresolved_weapon_names: tuple[dict[str, str], ...]
    counts: dict[str, Any]

    def manifest(self) -> dict[str, Any]:
        return {
            "schema_version": 1,
            "source_pin": self.source_pin,
            "source_files": list(self.source_files),
            "validation_tables": list(self.validation_tables),
            "summary": self.counts,
            "formations": list(self.formations),
            "records": [
                {
                    "id": record.unit_id,
                    "name": record.name,
                    "nation": record.nation,
                    "formation_id": record.formation_id,
                    "formation_name": record.formation_name,
                    "source_file": record.source_file,
                    "source_references": list(record.source_references),
                    "characteristics_ref": record.characteristics_ref,
                    "weapon_refs": list(record.weapon_refs),
                    "special_kind": record.special_kind,
                    "unit": record.payload,
                }
                for record in self.records
            ],
            "unresolved_weapon_names": list(self.unresolved_weapon_names),
            "runtime_consumer": None,
            "runtime_disposition": "Validated source catalog; no game runtime consumes it yet.",
        }


def _sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _read_json(path: Path, label: str) -> dict[str, Any]:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise OAManifestError(f"{label}: invalid or missing JSON: {exc}") from exc
    if not isinstance(value, dict):
        raise OAManifestError(f"{label} /: expected an object")
    return value


def _load_table(table_id: str, data_dir: Path) -> dict[str, Any]:
    try:
        table = table_manifest.load_table(table_id, data_dir=data_dir)
    except table_manifest.TableLoadError as exc:
        raise OAManifestError(str(exc)) from exc
    return dict(table.document)


def _special_kind(unit: dict[str, Any], label: str) -> str | None:
    kinds = [key for key in ("commander", "raider", "blockship") if key in unit]
    if len(kinds) > 1:
        raise OAManifestError(f"{label}: conflicting special record kinds {kinds}")
    return kinds[0] if kinds else None


def load_catalog(data_dir: Path = DATA) -> OACatalog:
    """Schema-validate and resolve every OA record without applying defaults."""
    data_dir = Path(data_dir)
    oa_dir = data_dir / "oa"
    if not oa_dir.is_dir():
        raise OAManifestError("oa/: directory is missing")
    paths = sorted(oa_dir.glob("*.json"))
    if {path.stem for path in paths} != set(NATIONS):
        actual = sorted(path.stem for path in paths)
        raise OAManifestError(
            f"oa/: expected nation files {list(NATIONS)}, found {actual}"
        )

    schema_dir = data_dir / "schema"
    documents: list[tuple[Path, dict[str, Any]]] = []
    for path in paths:
        label = f"oa/{path.name}"
        document = _read_json(path, label)
        try:
            table_manifest.validate_table_document("oa", document, schema_dir)
        except table_manifest.TableLoadError as exc:
            raise OAManifestError(f"{label}: {exc}") from exc
        if document["nation"] != path.stem:
            raise OAManifestError(
                f"{label}: nation {document['nation']!r} does not match filename"
            )
        documents.append((path, document))

    characteristics = _load_table("unit-characteristics", data_dir)
    weapon_systems = _load_table("weapon-systems", data_dir)
    formation_org = _load_table("formation-organisation", data_dir)
    max_attachments = _load_table("max-attachments", data_dir)
    breakdowns = _load_table("breakdown-adjustments", data_dir)
    validation_tables = tuple(
        {
            "path": f"data/tables/{table_id}.json",
            "sha256": _sha256(data_dir / "tables" / f"{table_id}.json"),
        }
        for table_id in (
            "unit-characteristics",
            "weapon-systems",
            "formation-organisation",
            "max-attachments",
            "breakdown-adjustments",
        )
    )

    characteristic_rows: dict[tuple[str, str], dict[str, Any]] = {}
    for row in characteristics["rows"]:
        key = (row["nation"], row["id_code"])
        if key in characteristic_rows:
            raise OAManifestError(f"unit-characteristics: duplicate key {key}")
        characteristic_rows[key] = row

    weapon_rows = {row["id"]: row for row in weapon_systems["rows"]}
    weapon_aliases = weapon_systems["oa_names"]
    org_units = set(formation_org["units"])
    part_slots = set(formation_org["part_slots"])
    org_rows = {(row["nation"], row["parent"]) for row in formation_org["rows"]}
    attachment_rows = {
        (row["nation"], row["parent"]) for row in max_attachments["rows"]
    }
    breakdown_classes = {row["vehicle"] for row in breakdowns["rows"]}
    weapon_notes = [str(note) for note in weapon_systems.get("notes", [])]
    non_weapon_note = next(
        (note for note in weapon_notes if NON_WEAPON_NOTE in note), None
    )

    errors: list[str] = []
    units: dict[str, tuple[str, dict[str, Any]]] = {}
    formation_rows: list[dict[str, Any]] = []
    records: list[OARecord] = []
    unresolved: list[dict[str, str]] = []
    counts_by_nation: dict[str, dict[str, int]] = {}
    arrivals_by_nation: dict[str, dict[str, int]] = {}
    source_files: list[dict[str, Any]] = []
    parent_count = replace_count = assign_count = shift_count = 0
    pending_attachments: list[tuple[str, dict[str, Any]]] = []
    null_id_code_ids: list[str] = []
    specials: dict[str, list[str]] = {
        "commander": [],
        "raider": [],
        "blockship": [],
    }

    for path, document in documents:
        nation = document["nation"]
        source_file = f"data/oa/{path.name}"
        source_sha = _sha256(path)
        source_files.append(
            {
                "path": source_file,
                "sha256": source_sha,
                "nation": nation,
                "formation_count": len(document["formations"]),
                "record_count": sum(
                    len(formation["units"]) for formation in document["formations"]
                ),
                "source_references": sorted(set(document["sources"])),
            }
        )
        nation_formations = 0
        nation_records = 0
        arrival_counts = Counter({"deployed": 0, "scheduled": 0, "not_printed": 0})
        formation_keys: set[str] = set()

        for formation in document["formations"]:
            formation_label = f"{source_file} formation {formation['id']}"
            if formation["id"] in formation_keys:
                errors.append(f"{formation_label}: duplicate formation ID")
            formation_keys.add(formation["id"])
            nation_formations += 1
            formation_source_refs = sorted(
                set(document["sources"]) | set(formation["sources"])
            )
            unit_ids: list[str] = []
            for unit in formation["units"]:
                unit_id = unit["id"]
                unit_label = f"{source_file}: {unit_id}"
                if not unit_id.startswith(f"unit:{nation}:"):
                    errors.append(f"{unit_label}: ID does not match nation {nation}")
                if unit_id in units:
                    errors.append(f"{unit_label}: duplicate unit ID")
                else:
                    units[unit_id] = (nation, unit)
                unit_ids.append(unit_id)
                nation_records += 1
                arrival = unit["arrives"]
                if arrival == "deployed":
                    arrival_counts["deployed"] += 1
                elif arrival is None:
                    arrival_counts["not_printed"] += 1
                else:
                    # The schema has already checked the game-turn / OpStage
                    # shape and range; preserve the original source value.
                    arrival_counts["scheduled"] += 1
                parent_count += unit["parent"] is not None
                replace_count += "replaces" in unit
                assign_count += len(unit.get("assigns", []))
                shift_count += len(unit.get("shifts", []))

                code = unit["id_code"]
                if code is None:
                    null_id_code_ids.append(unit_id)
                    characteristic = None
                else:
                    characteristic = characteristic_rows.get((nation, code))
                    if characteristic is None:
                        errors.append(
                            f"{unit_label}: unknown {nation} unit-characteristics ID code {code!r}"
                        )
                expected_by_unit = bool(
                    characteristic and characteristic.get("equivalent") == "by-unit"
                )
                if ("equivalent" in unit) != expected_by_unit:
                    errors.append(
                        f"{unit_label}: equivalent must be present exactly for a by-unit characteristics row"
                    )
                is_hq = bool(
                    characteristic and characteristic.get("unit_type") == "Headquarters"
                )
                if ("echelon" in unit) != is_hq:
                    errors.append(
                        f"{unit_label}: echelon must be present exactly for a headquarters row"
                    )
                if unit.get("echelon") == "division" and unit["parent"] is not None:
                    errors.append(f"{unit_label}: division HQ must be independent")
                is_recon = bool(
                    characteristic and "Rec" in characteristic.get("unit_type", "")
                )
                if ("vehicle" in unit) != is_recon:
                    errors.append(
                        f"{unit_label}: vehicle class must be present exactly for a reconnaissance row"
                    )
                if unit.get("vehicle") not in breakdown_classes | {"none", None}:
                    errors.append(
                        f"{unit_label}: unknown breakdown vehicle class {unit['vehicle']!r}"
                    )
                if "infantry_type" in unit and not (
                    characteristic
                    and characteristic.get("unit_type", "").startswith("Infantry")
                ):
                    errors.append(
                        f"{unit_label}: infantry_type requires an infantry characteristics row"
                    )

                for slot in unit["fills"]:
                    if slot not in org_units:
                        errors.append(f"{unit_label}: unknown formation slot {slot!r}")
                for slot in unit.get("fills_part", []):
                    if slot not in org_units or slot not in part_slots:
                        errors.append(
                            f"{unit_label}: unknown partial formation slot {slot!r}"
                        )
                if (
                    unit.get("organisation") is not None
                    and (
                        nation,
                        unit["organisation"],
                    )
                    not in org_rows
                ):
                    errors.append(
                        f"{unit_label}: unknown {nation} organisation row {unit['organisation']!r}"
                    )
                for parent in unit.get("attachment_parent", []):
                    if (nation, parent) not in attachment_rows:
                        errors.append(
                            f"{unit_label}: unknown {nation} attachment row {parent!r}"
                        )

                special_kind = _special_kind(unit, unit_label)
                if special_kind:
                    specials[special_kind].append(unit_id)
                    if code is not None:
                        errors.append(
                            f"{unit_label}: special record must preserve its null ID code"
                        )

                weapon_refs: list[dict[str, Any]] = []
                for toe_row in unit["toe"]:
                    weapon_name = toe_row["weapon"]
                    weapon_id = weapon_aliases.get(nation, {}).get(weapon_name)
                    disposition = "resolved"
                    if weapon_id is None:
                        exception = (nation, unit_id, weapon_name)
                        if exception != NON_WEAPON_EXCEPTION or non_weapon_note is None:
                            errors.append(
                                f"{unit_label}: unknown TOE weapon name {weapon_name!r}"
                            )
                            disposition = "unresolved-invalid"
                        else:
                            disposition = "documented-non-weapon"
                            unresolved.append(
                                {
                                    "kind": "toe-value",
                                    "unit_id": unit_id,
                                    "value": weapon_name,
                                    "source_file": source_file,
                                    "status": "explicitly documented as an ID code, not a weapon name",
                                    "source_note": non_weapon_note,
                                }
                            )
                    elif weapon_id not in weapon_rows:
                        errors.append(
                            f"{unit_label}: TOE weapon {weapon_name!r} maps to missing row {weapon_id!r}"
                        )
                    weapon_refs.append(
                        {
                            "source_name": weapon_name,
                            "weapon_id": weapon_id,
                            "points": toe_row["points"],
                            "disposition": disposition,
                        }
                    )

                records.append(
                    OARecord(
                        unit_id=unit_id,
                        name=unit["name"],
                        nation=nation,
                        formation_id=formation["id"],
                        formation_name=formation["name"],
                        source_file=source_file,
                        source_references=tuple(formation_source_refs),
                        payload=unit,
                        characteristics_ref=(
                            f"unit-characteristics:{nation}:{code}"
                            if characteristic is not None
                            else None
                        ),
                        weapon_refs=tuple(weapon_refs),
                        special_kind=special_kind,
                    )
                )

            formation_rows.append(
                {
                    "id": formation["id"],
                    "nation": nation,
                    "name": formation["name"],
                    "basic_morale": formation["basic_morale"],
                    "basic_morale_alt": formation.get("basic_morale_alt"),
                    "source_file": source_file,
                    "source_references": formation_source_refs,
                    "unit_ids": unit_ids,
                    "attached": formation.get("attached", []),
                }
            )

            pending_attachments.extend(
                (formation_label, attachment)
                for attachment in formation.get("attached", [])
            )
        counts_by_nation[nation] = {
            "formations": nation_formations,
            "records": nation_records,
        }
        arrivals_by_nation[nation] = dict(arrival_counts)

    for formation_label, attachment in pending_attachments:
        for ref in (attachment["unit"], attachment["to"]):
            if ref not in units:
                errors.append(
                    f"{formation_label}: attached-unit reference {ref!r} is missing"
                )

    relation_targets: Counter[str] = Counter()
    assignment_targets: Counter[str] = Counter()
    parent_by_id: dict[str, str | None] = {}
    for unit_id, (nation, unit) in units.items():
        label = f"oa/{nation}.json: {unit_id}"
        parent = unit["parent"]
        parent_by_id[unit_id] = parent
        if parent is not None and parent not in units:
            errors.append(f"{label}: unknown parent {parent}")
        if "assigns" in unit and "replaces" not in unit:
            errors.append(f"{label}: assigns without replaces")
        for ref in [unit["replaces"]] if "replaces" in unit else []:
            relation_targets[ref] += 1
            if ref == unit_id:
                errors.append(f"{label}: cannot replace itself")
            if ref not in units:
                errors.append(f"{label}: replaces unknown unit {ref}")
        for ref in unit.get("assigns", []):
            assignment_targets[ref] += 1
            if ref == unit_id:
                errors.append(f"{label}: cannot assign itself")
            if ref not in units:
                errors.append(f"{label}: assigns unknown unit {ref}")
        held = [parent]
        for shift in unit.get("shifts", []):
            if shift["from"] not in held:
                errors.append(
                    f"{label}: shift from {shift['from']!r} is neither the sheet parent nor a prior shift target"
                )
            if shift["from"] == shift["to"]:
                errors.append(f"{label}: shift cannot move a unit to the same parent")
            for ref in (shift["from"], shift["to"]):
                if ref is not None and ref not in units:
                    errors.append(f"{label}: shift references unknown unit {ref}")
            held.append(shift["to"])

    for target, count in relation_targets.items():
        if count > 1:
            errors.append(f"replacement target {target} is named {count} times")
    for target, count in assignment_targets.items():
        if count > 1:
            errors.append(f"assignment target {target} is named {count} times")

    complete: set[str] = set()
    for start in parent_by_id:
        chain: set[str] = set()
        current: str | None = start
        while (
            current is not None and current in parent_by_id and current not in complete
        ):
            if current in chain:
                errors.append(f"parent cycle includes {current}")
                break
            chain.add(current)
            current = parent_by_id[current]
        complete.update(chain)

    if errors:
        raise OAManifestError("\n".join(errors))

    audit = _read_json(AUDIT_MANIFEST_PATH, "docs/planning/Audit_Manifest.json")
    counts = {
        "formation_count": len(formation_rows),
        "record_count": len(records),
        "record_count_by_nation": counts_by_nation,
        "arrival_counts_by_nation": arrivals_by_nation,
        "null_id_code_count": len(null_id_code_ids),
        "null_id_code_ids": sorted(null_id_code_ids),
        "special_record_ids": {kind: sorted(ids) for kind, ids in specials.items()},
        "relationship_counts": {
            "parent_references": parent_count,
            "replacement_references": replace_count,
            "assignment_references": assign_count,
            "shift_records": shift_count,
        },
        "unit_characteristics_rows": len(characteristic_rows),
        "weapon_system_rows": len(weapon_rows),
        "unresolved_weapon_name_count": len(unresolved),
    }
    return OACatalog(
        source_pin={
            "commit": audit["source_commit"],
            "tree": audit["source_tree_sha1"],
        },
        source_files=tuple(source_files),
        validation_tables=validation_tables,
        formations=tuple(formation_rows),
        records=tuple(sorted(records, key=lambda record: record.unit_id)),
        unresolved_weapon_names=tuple(unresolved),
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
        raise OAManifestError(f"{path}: manifest is missing: {exc}") from exc
    if current != manifest_text(data_dir):
        raise OAManifestError(f"{path}: stale generated OA manifest")


def write_manifest(path: Path = OUTPUT_PATH, data_dir: Path = DATA) -> None:
    """Validate the full catalog first, then replace the output atomically."""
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
            print("oa-manifest --check: OK")
        else:
            write_manifest(args.output, args.data_dir)
            print(f"wrote {args.output}")
    except OAManifestError as exc:
        print(f"oa-manifest: {exc}")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
