from __future__ import annotations

import argparse
import csv
import fnmatch
import subprocess
from collections.abc import Iterable
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INVENTORY_PATH = ROOT / "docs/planning/Rights_Inventory.csv"
REQUIRED_COLUMNS = {
    "component_id",
    "component_type",
    "paths",
    "source_or_owner",
    "version_or_digest",
    "license_status",
    "attribution_or_notice",
    "current_use",
    "distribution_status",
    "next_action",
}
ASSET_TYPES = {"map-render", "font", "artwork", "audio", "image", "video"}
ASSET_EXTENSIONS = {
    ".3ds",
    ".aiff",
    ".ase",
    ".avif",
    ".blend",
    ".bmp",
    ".eps",
    ".flac",
    ".gif",
    ".jpeg",
    ".jpg",
    ".kra",
    ".mid",
    ".midi",
    ".mov",
    ".mp3",
    ".mp4",
    ".mpeg",
    ".mpg",
    ".ogg",
    ".otf",
    ".pdf",
    ".png",
    ".psd",
    ".svg",
    ".tif",
    ".tiff",
    ".ttf",
    ".wav",
    ".webm",
    ".webp",
    ".woff",
    ".woff2",
    ".xcf",
}
ASSET_DIRECTORIES = {
    "art",
    "artwork",
    "assets",
    "audio",
    "fonts",
    "images",
    "media",
    "sprites",
    "textures",
    "video",
}


def is_asset_path(path: str) -> bool:
    normalized = path.replace("\\", "/").removeprefix("./")
    return Path(normalized).suffix.lower() in ASSET_EXTENSIONS or bool(
        set(normalized.lower().split("/")) & ASSET_DIRECTORIES
    )


def load_inventory(path: Path = INVENTORY_PATH) -> list[dict[str, str]]:
    with path.open(encoding="utf-8-sig", newline="") as stream:
        reader = csv.DictReader(stream)
        fields = set(reader.fieldnames or ())
        missing = REQUIRED_COLUMNS - fields
        unexpected = fields - REQUIRED_COLUMNS
        if missing:
            raise ValueError(f"rights inventory is missing columns: {sorted(missing)}")
        if unexpected:
            raise ValueError(
                f"rights inventory has unexpected columns: {sorted(unexpected)}"
            )
        rows = list(reader)

    ids: set[str] = set()
    for index, row in enumerate(rows, start=2):
        component_id = row["component_id"].strip()
        if not component_id:
            raise ValueError(f"row {index} has no component_id")
        if component_id in ids:
            raise ValueError(f"duplicate component_id: {component_id}")
        ids.add(component_id)
        if None in row:
            raise ValueError(
                f"row {index} ({component_id}) has extra fields: {row[None]}"
            )
        for column in REQUIRED_COLUMNS - {"component_id"}:
            value = row.get(column)
            if value is None or not value.strip():
                raise ValueError(f"row {index} ({component_id}) has no {column}")
    return rows


def validate_asset_paths(
    candidate_paths: Iterable[str], rows: list[dict[str, str]]
) -> list[str]:
    patterns = [
        pattern.strip()
        for row in rows
        if row["component_type"] in ASSET_TYPES
        for pattern in row["paths"].split(";")
        if pattern.strip()
    ]
    unknown = [
        path.replace("\\", "/").removeprefix("./")
        for path in candidate_paths
        if not any(
            fnmatch.fnmatchcase(path.replace("\\", "/").removeprefix("./"), pattern)
            for pattern in patterns
        )
    ]
    if unknown:
        raise ValueError(f"asset paths missing from Rights_Inventory.csv: {unknown}")
    return []


def tracked_asset_paths(root: Path = ROOT) -> list[str]:
    result = subprocess.run(
        ["git", "ls-files"],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    )
    return [path for path in result.stdout.splitlines() if is_asset_path(path)]


def validate_inventory(
    path: Path = INVENTORY_PATH, root: Path = ROOT
) -> tuple[int, int]:
    rows = load_inventory(path)
    assets = tracked_asset_paths(root)
    validate_asset_paths(assets, rows)
    return len(rows), len(assets)


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Validate the project rights inventory."
    )
    parser.add_argument("validate", choices=["validate"])
    parser.add_argument(
        "--asset",
        action="append",
        default=[],
        help="also check an asset path being proposed, including an untracked file",
    )
    args = parser.parse_args()
    rows = load_inventory()
    assets = tracked_asset_paths()
    validate_asset_paths([*assets, *args.asset], rows)
    print(
        f"Rights inventory valid: {len(rows)} components; "
        f"{len(assets) + len(args.asset)} tracked/proposed assets reviewed. "
        "This check does not grant rights."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
