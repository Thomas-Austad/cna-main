"""Source, merge-contract, reference and failure tests for scenario imports."""

from __future__ import annotations

import csv
import hashlib
import json
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Any

import pytest
import scenario_manifest

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "vendor/cna/data"
GOLDEN_PATH = ROOT / "docs/evidence/P01-06-scenario-golden.json"
MANIFEST_PATH = ROOT / "docs/data/scenario-manifest.json"
GOLDEN = json.loads(GOLDEN_PATH.read_text(encoding="utf-8"))


def _sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _canonical_hash(value: Any) -> str:
    encoded = json.dumps(
        value, ensure_ascii=False, sort_keys=True, separators=(",", ":")
    ).encode("utf-8")
    return _sha256(encoded)


def _copy_data(tmp_path: Path) -> Path:
    tmp_path.mkdir(parents=True, exist_ok=True)
    destination = tmp_path / "data"
    shutil.copytree(DATA, destination)
    return destination


def _read(path: Path) -> dict[str, Any]:
    return json.loads(path.read_text(encoding="utf-8"))


def _write(path: Path, document: dict[str, Any]) -> None:
    path.write_text(
        json.dumps(document, ensure_ascii=False, indent=1) + "\n", encoding="utf-8"
    )


def _replace_first(value: Any, key: str, replacement: str) -> bool:
    if isinstance(value, dict):
        for child_key, child in value.items():
            if child_key == key:
                if isinstance(child, list):
                    assert child
                    child[0] = replacement
                else:
                    value[child_key] = replacement
                return True
            if _replace_first(child, key, replacement):
                return True
    elif isinstance(value, list):
        for child in value:
            if _replace_first(child, key, replacement):
                return True
    return False


def _cli(data_dir: Path, output: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [
            sys.executable,
            str(ROOT / "scripts/scenario_manifest.py"),
            "--data-dir",
            str(data_dir),
            "--output",
            str(output),
            *args,
        ],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )


def test_catalog_matches_independent_source_golden_and_file_ledger() -> None:
    manifest = scenario_manifest.load_catalog().manifest()
    assert manifest["source_pin"] == GOLDEN["source_pin"]
    assert manifest["merge_contract"] == GOLDEN["merge_contract"]
    assert [record["id"] for record in manifest["scenarios"]] == GOLDEN["scenario_ids"]
    assert manifest["summary"]["scenario_count"] == 9
    assert manifest["summary"]["resolved_scenario_count"] == 9
    assert manifest["summary"]["derived_scenario_count"] == sum(
        expected["extends"] is not None for expected in GOLDEN["scenarios"].values()
    )

    golden_input_hashes = GOLDEN["input_sha256"]
    observed_sources = {row["path"]: row["sha256"] for row in manifest["source_files"]}
    observed_validation = {
        row["path"]: row["sha256"] for row in manifest["validation_inputs"]
    }
    assert observed_sources == {
        f"data/scenarios/{scenario_id.removeprefix('scenario:')}.json": expected[
            "source_sha256"
        ]
        for scenario_id, expected in GOLDEN["scenarios"].items()
    }
    assert {
        path: digest
        for path, digest in observed_validation.items()
        if path in golden_input_hashes
    } == {
        path: golden_input_hashes[path]
        for path in observed_validation
        if path in golden_input_hashes
    }

    with (ROOT / "docs/evidence/P00-02-source-file-hashes.csv").open(
        encoding="utf-8-sig", newline=""
    ) as source:
        ledger = {row["path"]: row["sha256"] for row in csv.DictReader(source)}
    assert observed_sources | observed_validation == {
        path: ledger[path] for path in observed_sources | observed_validation
    }

    records = {record["id"]: record for record in manifest["scenarios"]}
    assert set(records) == set(GOLDEN["scenarios"])
    for scenario_id, expected in GOLDEN["scenarios"].items():
        record = records[scenario_id]
        scenario = record["scenario"]
        assert record["parent_id"] == expected["extends"]
        assert record["inheritance_chain"] == expected["inheritance_chain"]
        assert record["provided_blocks"] == expected["provided_blocks"]
        assert record["block_provenance"] == expected["block_provenance"]
        assert record["source_sha256"] == expected["source_sha256"]
        assert _canonical_hash(scenario) == expected["resolved_sha256"]
        assert scenario["group"] == expected["group"]
        assert scenario["start"] == expected["start"]
        assert scenario["end"] == expected["end"]
        assert (
            record["counts"]["deployment_blocks_by_side"]
            == expected["deployment_blocks_by_side"]
        )
        assert (
            record["counts"]["deployment_entry_count"] == expected["unit_entry_count"]
        )
        assert (
            record["counts"]["unit_reference_count"] == expected["unit_reference_count"]
        )
        assert (
            record["counts"]["formation_reference_count"]
            == expected["formation_reference_count"]
        )
        assert set(scenario) >= {
            "id",
            "name",
            "group",
            "sources",
            "start",
            "end",
            "initiative",
            "construction",
            "victory",
            "abstractions",
            "sides",
        }
        assert {"axis", "cw"} <= set(scenario["sides"])
        assert all("deployments" in side for side in scenario["sides"].values())

    assert manifest["runtime_consumer"] is None


def test_inheritance_replaces_named_blocks_without_recursive_or_list_merge() -> None:
    manifest = scenario_manifest.load_catalog().manifest()
    records = {record["id"]: record for record in manifest["scenarios"]}
    resolved_graziani = records["scenario:grazianis-offensive"]["scenario"]
    resolved_italian = records["scenario:italian-campaign"]["scenario"]
    assert resolved_italian["sides"] == resolved_graziani["sides"]
    assert (
        records["scenario:italian-campaign"]["block_provenance"]["sides"]
        == (records["scenario:grazianis-offensive"]["block_provenance"]["sides"])
    )

    parent = records["scenario:the-last-chance"]["scenario"]
    child = records["scenario:the-long-retreat"]["scenario"]
    authored_child = _read(DATA / "scenarios/the-long-retreat.json")
    assert child["victory"] == authored_child["victory"]
    assert (
        child["sides"]["axis"]["deployments"] == parent["sides"]["axis"]["deployments"]
    )
    for side in ("axis", "cw"):
        authored = authored_child["sides"][side]["reinforcements"]
        assert child["sides"][side]["reinforcements"] == authored
        assert (
            child["sides"][side]["reinforcements"]
            != parent["sides"][side]["reinforcements"]
        )
    assert (
        child["sides"]["axis"]["special"] == authored_child["sides"]["axis"]["special"]
    )
    assert child["sides"]["axis"]["special"] != parent["sides"]["axis"]["special"]
    assert (
        records["scenario:the-long-retreat"]["block_provenance"]["sides"]["axis"][
            "deployments"
        ]
        == "scenario:the-last-chance"
    )
    assert (
        records["scenario:the-long-retreat"]["block_provenance"]["sides"]["axis"][
            "reinforcements"
        ]
        == "scenario:the-long-retreat"
    )


def test_checked_in_manifest_matches_cli_and_repeated_generation(
    tmp_path: Path,
) -> None:
    scenario_manifest.check_output()
    data_dir = _copy_data(tmp_path)
    output = tmp_path / "generated/scenario-manifest.json"

    first = _cli(data_dir, output)
    assert first.returncode == 0, first.stdout + first.stderr
    first_bytes = output.read_bytes()
    second = _cli(data_dir, output)
    assert second.returncode == 0, second.stdout + second.stderr
    assert output.read_bytes() == first_bytes

    check = _cli(data_dir, output, "--check")
    assert check.returncode == 0, check.stdout + check.stderr
    assert output.read_bytes() == first_bytes


def test_unknown_parent_cycle_and_invalid_time_order_fail(tmp_path: Path) -> None:
    with pytest.raises(
        scenario_manifest.ScenarioManifestError, match="extends unknown"
    ):
        data_dir = _copy_data(tmp_path / "parent")
        path = data_dir / "scenarios/italian-campaign.json"
        document = _read(path)
        document["extends"] = "scenario:missing-parent"
        _write(path, document)
        scenario_manifest.load_catalog(data_dir)

    with pytest.raises(
        scenario_manifest.ScenarioManifestError, match="inheritance cycle"
    ):
        data_dir = _copy_data(tmp_path / "cycle")
        path = data_dir / "scenarios/grazianis-offensive.json"
        document = _read(path)
        document["extends"] = "scenario:italian-campaign"
        _write(path, document)
        scenario_manifest.load_catalog(data_dir)

    with pytest.raises(
        scenario_manifest.ScenarioManifestError, match="end precedes start"
    ):
        data_dir = _copy_data(tmp_path / "time")
        path = data_dir / "scenarios/grazianis-offensive.json"
        document = _read(path)
        document["start"] = {"game_turn": 7, "opstage": 1}
        _write(path, document)
        scenario_manifest.load_catalog(data_dir)


def test_incomplete_root_setup_is_rejected_as_an_explicit_blocker(
    tmp_path: Path,
) -> None:
    data_dir = _copy_data(tmp_path)
    path = data_dir / "scenarios/operation-crusader.json"
    document = _read(path)
    del document["victory"]
    _write(path, document)

    with pytest.raises(
        scenario_manifest.ScenarioManifestError,
        match="normalized setup is missing required blocks: victory",
    ):
        scenario_manifest.load_catalog(data_dir)


def test_unresolved_units_map_air_and_formation_references_fail_actionably(
    tmp_path: Path,
) -> None:
    data_dir = _copy_data(tmp_path)
    grazing_path = data_dir / "scenarios/grazianis-offensive.json"
    grazing = _read(grazing_path)
    for key, replacement in (
        ("unit", "unit:it:cna-missing-unit"),
        ("formation", "it:cna-missing-formation"),
        ("aircraft_id", "aircraft:it:cna-missing-aircraft"),
        ("fixed", "cna-missing-facility"),
        ("place", "cna-missing-place"),
        ("hexes", "A0000"),
    ):
        assert _replace_first(grazing, key, replacement), key
    _write(grazing_path, grazing)

    with pytest.raises(scenario_manifest.ScenarioManifestError) as failure:
        scenario_manifest.load_catalog(data_dir)
    message = str(failure.value)
    for expected in (
        "unknown unit unit:it:cna-missing-unit",
        "unknown formation it:cna-missing-formation",
        "unknown aircraft_id aircraft:it:cna-missing-aircraft",
        "unknown fixed air facility cna-missing-facility",
        "unknown place cna-missing-place",
        "unknown hex A0000",
    ):
        assert expected in message

    data_dir = _copy_data(tmp_path / "other-inputs")
    crusader_path = data_dir / "scenarios/operation-crusader.json"
    crusader = _read(crusader_path)
    assert _replace_first(crusader, "weapon", "weapon:cw:cna-missing-weapon")
    assert _replace_first(crusader, "road_hexsides_built", "A0000|A0001")
    _write(crusader_path, crusader)

    with pytest.raises(scenario_manifest.ScenarioManifestError) as failure:
        scenario_manifest.load_catalog(data_dir)
    message = str(failure.value)
    for expected in (
        "unknown weapon weapon:cw:cna-missing-weapon",
        "unknown hexside A0000|A0001",
    ):
        assert expected in message


@pytest.mark.parametrize("failure", ["missing", "tampered", "malformed-utf8"])
def test_cli_failure_preserves_existing_output(tmp_path: Path, failure: str) -> None:
    data_dir = _copy_data(tmp_path)
    output = tmp_path / "scenario-manifest.json"
    original = b"previous complete output\n"
    output.write_bytes(original)

    scenario_file = data_dir / "scenarios/grazianis-offensive.json"
    if failure == "missing":
        scenario_file.unlink()
    elif failure == "tampered":
        scenario = _read(scenario_file)
        assert _replace_first(scenario, "unit", "unit:it:cna-tampered-missing")
        _write(scenario_file, scenario)
    else:
        scenario_file.write_bytes(b"\xffnot valid UTF-8")

    result = _cli(data_dir, output)
    assert result.returncode == 1
    assert "Traceback" not in result.stderr
    assert output.read_bytes() == original
    if failure == "tampered":
        assert "unknown unit unit:it:cna-tampered-missing" in result.stdout
    elif failure == "malformed-utf8":
        assert "invalid or missing JSON" in result.stdout
    else:
        assert "expected files" in result.stdout


def test_stale_check_does_not_modify_output(tmp_path: Path) -> None:
    data_dir = _copy_data(tmp_path)
    output = tmp_path / "stale.json"
    original = b"stale artifact\n"
    output.write_bytes(original)

    result = _cli(data_dir, output, "--check")
    assert result.returncode == 1
    assert "stale generated scenario manifest" in result.stdout
    assert output.read_bytes() == original
