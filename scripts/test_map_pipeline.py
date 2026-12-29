"""Audit the pinned map generation pipeline without changing vendor sources."""

from __future__ import annotations

import hashlib
import json
import re
import shutil
import subprocess
import sys
from collections import Counter
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
VENDOR = ROOT / "vendor" / "cna"
GOLDEN = json.loads(
    (ROOT / "docs/evidence/P01-04-map-golden.json").read_text(encoding="utf-8")
)
GENERATED_PATHS = tuple(GOLDEN["generated"]["canonical_text_sha256_by_path"])
RAW_SCAN = re.compile(r"scan:p[0-9]+\Z")


def _input_groups(vendor: Path) -> dict[str, list[Path]]:
    map_dir = vendor / "data" / "map"
    return {
        "raw_sheets": sorted((map_dir / "raw").glob("*.json")),
        "corrections": sorted((map_dir / "corrections").glob("M-*.json")),
        "sheets": [map_dir / "sheets.json"],
    }


def _manifest_sha256(vendor: Path, paths: list[Path]) -> str:
    entries = {
        path.relative_to(vendor).as_posix(): hashlib.sha256(
            path.read_bytes()
        ).hexdigest()
        for path in paths
    }
    encoded = json.dumps(entries, sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(encoded).hexdigest()


def _assert_input_snapshot(vendor: Path) -> None:
    audit_manifest = json.loads(
        (ROOT / "docs/planning/Audit_Manifest.json").read_text(encoding="utf-8")
    )
    assert audit_manifest["source_commit"] == GOLDEN["source_pin"]["commit"]
    assert audit_manifest["source_tree_sha1"] == GOLDEN["source_pin"]["tree"]

    groups = _input_groups(vendor)
    raw_paths = groups["raw_sheets"]
    expected_raw = GOLDEN["inputs"]["raw_sheets"]
    assert len(raw_paths) == expected_raw["files"] == 6
    assert _manifest_sha256(vendor, raw_paths) == expected_raw["manifest_sha256"]
    assert (
        hashlib.sha256(groups["sheets"][0].read_bytes()).hexdigest()
        == GOLDEN["inputs"]["sheets_sha256"]
    )

    actual_raw_counts: dict[str, dict[str, int]] = {}
    all_raw_sources: set[str] = set()
    for path in raw_paths:
        document = json.loads(path.read_text(encoding="utf-8"))
        actual_raw_counts[document["sheet"]] = {
            "hexes": len(document["hexes"]),
            "hexsides": len(document["hexsides"]),
        }
        all_raw_sources.update(document["sources"])
    assert actual_raw_counts == expected_raw["counts_by_sheet"]
    assert (
        sum(row["hexes"] for row in actual_raw_counts.values()) == expected_raw["hexes"]
    )
    assert (
        sum(row["hexsides"] for row in actual_raw_counts.values())
        == expected_raw["hexsides"]
    )
    assert all_raw_sources == {GOLDEN["provenance"]["raw_source"]}

    correction_paths = groups["corrections"]
    expected_corrections = GOLDEN["inputs"]["corrections"]
    assert len(correction_paths) == expected_corrections["files"] == 936
    assert (
        _manifest_sha256(vendor, correction_paths)
        == expected_corrections["manifest_sha256"]
    )
    corrections = [
        json.loads(path.read_text(encoding="utf-8")) for path in correction_paths
    ]
    assert [item["id"] for item in corrections] == [
        f"M-{number:03d}" for number in range(1, 937)
    ]
    assert (
        sum(not item["superseded"] for item in corrections)
        == expected_corrections["active"]
    )
    assert (
        sum(item["superseded"] for item in corrections)
        == expected_corrections["superseded"]
    )
    assert (
        sum(len(item["patches"]) for item in corrections)
        == expected_corrections["patch_operations"]
    )
    assert (
        dict(Counter(item["target"] for item in corrections))
        == expected_corrections["targets"]
    )
    assert all(RAW_SCAN.fullmatch(item["seen"]["scan"]) for item in corrections)
    assert all(
        operation["op"] in {"add", "remove", "replace"}
        for item in corrections
        for operation in item["patches"]
    )


def _canonical_output_hashes(vendor: Path) -> dict[str, str]:
    return {
        relative: hashlib.sha256(
            (vendor / relative).read_text(encoding="utf-8").encode("utf-8")
        ).hexdigest()
        for relative in GENERATED_PATHS
    }


def _assert_generated_snapshot(vendor: Path) -> None:
    expected = GOLDEN["generated"]
    assert _canonical_output_hashes(vendor) == expected["canonical_text_sha256_by_path"]
    map_dir = vendor / "data" / "map"
    assert (
        len(json.loads((map_dir / "hexes.json").read_text())["hexes"])
        == expected["hexes"]
    )
    assert (
        len(json.loads((map_dir / "hexsides.json").read_text())["hexsides"])
        == expected["hexsides"]
    )
    seams = json.loads((map_dir / "seams.json").read_text())["seams"]
    assert {
        f"{section['west']}-{section['east']}": len(section["pairs"])
        for section in seams
    } == expected["seam_pairs"]


def _copy_pipeline_tree(tmp_path: Path) -> Path:
    vendor = tmp_path / "vendor-cna"
    map_dir = vendor / "data" / "map"
    shutil.copytree(VENDOR / "data" / "map", map_dir)

    tools_dir = vendor / "tools"
    tools_dir.mkdir(parents=True)
    for name in ("map_build.py", "map_seams.py", "map_render.py", "map_geom.py"):
        shutil.copy2(VENDOR / "tools" / name, tools_dir / name)

    (vendor / "site").mkdir(parents=True)
    shutil.copy2(VENDOR / "site" / "map.md", vendor / "site" / "map.md")
    shutil.copytree(
        VENDOR / "site" / "public" / "map", vendor / "site" / "public" / "map"
    )
    return vendor


def _run(vendor: Path, tool: str, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, "-X", "utf8", str(vendor / "tools" / tool), *args],
        cwd=vendor,
        capture_output=True,
        check=False,
        text=True,
        encoding="utf-8",
    )


def _require_success(result: subprocess.CompletedProcess[str], command: str) -> None:
    assert result.returncode == 0, (
        f"{command} exited {result.returncode}\nstdout:\n{result.stdout}\n"
        f"stderr:\n{result.stderr}"
    )


def _run_pipeline(vendor: Path) -> None:
    _require_success(_run(vendor, "map_build.py", str(vendor / "data")), "map_build")
    _require_success(_run(vendor, "map_seams.py"), "map_seams")
    _require_success(_run(vendor, "map_render.py"), "map_render")


def test_pinned_map_inputs_and_existing_outputs_match_frozen_source_golden() -> None:
    _assert_input_snapshot(VENDOR)
    _assert_generated_snapshot(VENDOR)


def test_clean_copy_rebuild_matches_golden_and_is_repeatable(tmp_path: Path) -> None:
    vendor = _copy_pipeline_tree(tmp_path)
    _assert_input_snapshot(vendor)
    _assert_generated_snapshot(vendor)

    _require_success(
        _run(vendor, "map_build.py", "--check", str(vendor / "data")),
        "map_build --check (baseline)",
    )
    _require_success(_run(vendor, "map_seams.py", "--check"), "map_seams --check")
    _require_success(
        _run(vendor, "map_render.py", "--check"), "map_render --check (baseline)"
    )

    _run_pipeline(vendor)
    _assert_input_snapshot(vendor)
    _assert_generated_snapshot(vendor)
    _run_pipeline(vendor)
    _assert_generated_snapshot(vendor)
    _require_success(
        _run(vendor, "map_build.py", "--check", str(vendor / "data")),
        "map_build --check (rebuilt)",
    )
    _require_success(_run(vendor, "map_seams.py", "--check"), "map_seams --check")
    _require_success(
        _run(vendor, "map_render.py", "--check"), "map_render --check (rebuilt)"
    )


def test_builder_uses_raw_inputs_not_existing_generated_json(tmp_path: Path) -> None:
    vendor = _copy_pipeline_tree(tmp_path)
    map_dir = vendor / "data" / "map"
    for name in ("hexes.json", "hexsides.json"):
        (map_dir / name).write_text('{"tampered": true}\n', encoding="utf-8")

    _require_success(
        _run(vendor, "map_build.py", str(vendor / "data")),
        "map_build after output tamper",
    )
    _assert_generated_snapshot(vendor)
    first = _canonical_output_hashes(vendor)
    _require_success(
        _run(vendor, "map_build.py", str(vendor / "data")), "repeated map_build"
    )
    assert _canonical_output_hashes(vendor) == first


def test_stale_correction_fails_without_replacing_existing_map_outputs(
    tmp_path: Path,
) -> None:
    vendor = _copy_pipeline_tree(tmp_path)
    map_dir = vendor / "data" / "map"
    generated = (map_dir / "hexes.json", map_dir / "hexsides.json")
    before = {path: path.read_bytes() for path in generated}

    correction_path = map_dir / "corrections" / "M-001.json"
    correction: dict[str, Any] = json.loads(correction_path.read_text(encoding="utf-8"))
    correction["before"]["terrain"] = "stale-fixture"
    correction_path.write_text(
        json.dumps(correction, indent=1, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )

    result = _run(vendor, "map_build.py", str(vendor / "data"))
    assert result.returncode != 0
    assert "M-001" in result.stderr
    assert "'before' does not match raw" in result.stderr
    assert {path: path.read_bytes() for path in generated} == before


def test_runtime_adjacency_oracle():
    """Independent upstream geometry oracle, with clipped Malta col-zero boundary."""
    import importlib.util

    path = VENDOR / "tools/map_geom.py"
    spec = importlib.util.spec_from_file_location("source_map_geom", path)
    assert spec and spec.loader
    geom = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(geom)
    map_dir = VENDOR / "data/map"

    def read(name):
        return json.loads((map_dir / f"{name}.json").read_text(encoding="utf-8"))

    cells = {row["id"] for row in read("hexes")["hexes"]}
    sheets = read("sheets")["sheets"]

    def neighbors(hid):
        sheet, row, col = geom.parse_hex_id(hid, sheets)
        lo, hi = (
            (col, col + 1)
            if geom.row_shifted_east(row, sheets[sheet])
            else (col - 1, col)
        )
        coords = [
            (row, col - 1),
            (row, col + 1),
            (row - 1, lo),
            (row - 1, hi),
            (row + 1, lo),
            (row + 1, hi),
        ]
        result = {
            geom.format_hex_id(sheet, r, c, sheets)
            for r, c in coords
            if 0 <= r < 100 and 0 <= c < 100
        }
        if col > 0 and row > 0:
            assert result == geom.neighbours(hid, sheets)
        return result

    pairs = {tuple(sorted((a, b))) for a in cells for b in neighbors(a) if b in cells}
    assert len(pairs) == 20365
    assert sum(a.startswith("M") for a, _ in pairs) == 158
    side_rows = read("hexsides")["hexsides"]
    features = {
        tuple(sorted((e["a"], e["b"]))): (e["features"], e["up"])
        for e in side_rows
        if e["b"] is not None
    }
    assert set(features) <= pairs
    assert sum(e["b"] is None for e in side_rows) == 139
    for seam in read("seams")["seams"]:
        for e in seam["pairs"]:
            pair = tuple(sorted((e["west"], e["east"])))
            assert pair not in pairs
            pairs.add(pair)
            features[pair] = (e["features"], e.get("up"))
    assert len(pairs) == 20724
    assert all(a.startswith("M") == b.startswith("M") for a, b in pairs)
    rows = [
        [
            a,
            b,
            sorted(features.get((a, b), ([], None))[0]),
            features.get((a, b), ([], None))[1],
        ]
        for a, b in sorted(pairs)
    ]
    digest = hashlib.sha256(
        json.dumps(rows, separators=(",", ":"), ensure_ascii=False).encode()
    ).hexdigest()
    assert digest == "1b0ccfe32569269a21e2450636239272f9850c7138a276aa5c9b7ecd6aff21e0"
