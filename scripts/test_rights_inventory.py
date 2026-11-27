from __future__ import annotations

import csv

import pytest

from rights_inventory import (
    INVENTORY_PATH,
    ROOT,
    is_asset_path,
    load_inventory,
    tracked_asset_paths,
    validate_asset_paths,
)


def test_manifest_has_unique_complete_component_records() -> None:
    rows = load_inventory(INVENTORY_PATH)
    ids = {row["component_id"] for row in rows}
    assert len(ids) == len(rows)
    assert {
        "project-authored-work",
        "upstream-rules-and-rulings",
        "upstream-data",
        "upstream-code",
        "upstream-npm-dependencies",
        "upstream-python-dev-dependencies",
        "upstream-map-renders",
        "upstream-fonts",
        "project-original-art",
        "project-audio",
        "print-reference-archives",
        "project-title-and-marks",
    } <= ids


def test_malformed_extra_csv_field_has_actionable_error(tmp_path) -> None:
    with INVENTORY_PATH.open(encoding="utf-8-sig", newline="") as stream:
        records = list(csv.reader(stream))
    records[1].append("unexpected")
    malformed = tmp_path / "rights.csv"
    with malformed.open("w", encoding="utf-8", newline="") as stream:
        csv.writer(stream).writerows(records)

    with pytest.raises(ValueError, match="has extra fields"):
        load_inventory(malformed)


def test_current_tracked_media_has_inventory_coverage() -> None:
    rows = load_inventory(INVENTORY_PATH)
    validate_asset_paths(tracked_asset_paths(ROOT), rows)


def test_known_upstream_map_and_font_paths_are_classified() -> None:
    rows = load_inventory(INVENTORY_PATH)
    validate_asset_paths(
        [
            "vendor/cna/site/public/map/A.svg",
            "vendor/cna/site/.vitepress/dist/assets/inter-roman-latin.woff2",
            "vendor/cna/tests/golden/M.svg",
        ],
        rows,
    )


def test_untracked_unknown_asset_entry_is_rejected() -> None:
    rows = load_inventory(INVENTORY_PATH)
    with pytest.raises(ValueError, match="missing from Rights_Inventory.csv"):
        validate_asset_paths(["assets/new-box-art.png"], rows)


@pytest.mark.parametrize(
    "path",
    [
        "assets/catalog.json",
        "art/concept.psd",
        "fonts/game.woff2",
        "audio/ambience.flac",
        "textures/map-tile.blend",
    ],
)
def test_source_and_generated_asset_formats_are_scanned(path: str) -> None:
    assert is_asset_path(path)
