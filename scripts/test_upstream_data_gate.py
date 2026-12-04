"""Prove that the pinned upstream validator rejects a tampered JSON input."""

from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
UPSTREAM = ROOT / "vendor/cna"
DATA = UPSTREAM / "data"
CHECKER = UPSTREAM / "tools/check_data.py"


def test_upstream_data_validator_rejects_tampered_json(tmp_path: Path) -> None:
    copied_data = tmp_path / "data"
    shutil.copytree(DATA, copied_data)
    table = min((copied_data / "tables").glob("*.json"))
    table.write_text('{"rows":[', encoding="utf-8")

    result = subprocess.run(
        [sys.executable, str(CHECKER), str(copied_data)],
        cwd=UPSTREAM,
        check=False,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )

    assert result.returncode == 1
    assert f"tables/{table.name}: invalid JSON" in result.stdout
    assert "check_data: FAIL" in result.stdout
