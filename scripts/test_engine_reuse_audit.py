from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
AUDIT = ROOT / "docs/evidence/P00-03-engine-reuse.md"
EXPECTED_DECISIONS = {
    "R-001": 1,
    "R-009": 1,
    "R-011": 1,
    "R-012": 2,
    "R-015": 2,
    "R-018": 2,
}


def source_decision_option(ruling_id: str) -> int:
    text = (ROOT / "vendor/cna/rulings" / f"{ruling_id}.md").read_text(encoding="utf-8")
    decision = text.split("## Decision", maxsplit=1)[1]
    match = re.search(r"^Option (\d+)\.", decision, flags=re.MULTILINE)
    assert match is not None, f"{ruling_id} must start its Decision with an option"
    return int(match.group(1))


def audit_rows() -> dict[str, tuple[tuple[int, ...], int, int, str]]:
    rows = {}
    for line in AUDIT.read_text(encoding="utf-8").splitlines():
        if not line.startswith("| R-"):
            continue
        cells = [cell.strip() for cell in line.strip("|").split("|")]
        options = tuple(int(value.strip()) for value in cells[1].split(","))
        rows[cells[0]] = (options, int(cells[2]), int(cells[3]), cells[4])
    return rows


def test_audited_switch_defaults_match_current_ruling_decisions() -> None:
    rows = audit_rows()
    assert rows.keys() == EXPECTED_DECISIONS.keys()

    for ruling_id, expected in EXPECTED_DECISIONS.items():
        options, candidate_default, recorded_decision, result = rows[ruling_id]
        assert options == tuple(range(1, len(options) + 1))
        assert candidate_default == expected
        assert source_decision_option(ruling_id) == expected
        assert recorded_decision == expected
        assert result == "yes"


def test_audit_marks_source_pin_and_build_limitations() -> None:
    text = AUDIT.read_text(encoding="utf-8")
    assert "d4fa30aaba400ea3a199aa20569b94c628dbb413" in text
    assert "c8769224721feb252cef530a2099cb44efbd6f28" in text
    assert "still has no `cargo` or `rustc`" in text
    assert "still returns GitHub API 422" in text
