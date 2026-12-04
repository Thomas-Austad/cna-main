"""Regression checks for the source-derived product scope matrix."""

import json
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCENARIOS = ROOT / "vendor/cna/data/scenarios"
MATRIX = ROOT / "docs/planning/Product_Scope_Matrix.md"
README = ROOT / "README.md"
APPROVAL = ROOT / "docs/evidence/P00-01-owner-approval.md"


def markdown_cells(line):
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


class TestProductScope(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.doc = MATRIX.read_text(encoding="utf-8")
        cls.approval = APPROVAL.read_text(encoding="utf-8")
        cls.source = {
            item["id"]: item
            for path in SCENARIOS.glob("*.json")
            for item in [json.loads(path.read_text(encoding="utf-8"))]
        }

    def test_nine_scenario_mode_matrix_matches_source(self):
        rows = {}
        for line in self.doc.splitlines():
            if not line.startswith("| `scenario:"):
                continue
            cells = markdown_cells(line)
            scenario_id = cells[0].strip("`")
            rows[scenario_id] = cells

        self.assertEqual(len(self.source), 9)
        self.assertEqual(set(rows), set(self.source))
        self.assertEqual(len(rows), 9)
        for scenario_id, item in self.source.items():
            cells = rows[scenario_id]
            self.assertEqual(cells[1], item["name"], scenario_id)
            interval = (
                f"GT {item['start']['game_turn']}/{item['start']['opstage']}–"
                f"{item['end']['game_turn']}/{item['end']['opstage']}"
            )
            self.assertEqual(cells[2], interval, scenario_id)
            self.assertEqual(cells[3:7], ["Required"] * 4, scenario_id)

        alpha = [sid for sid, cells in rows.items() if cells[7] == "**In scope**"]
        self.assertEqual(alpha, ["scenario:grazianis-offensive"])
        self.assertEqual(sum(len(cells[3:7]) for cells in rows.values()), 36)

    def test_four_module_switches_are_unique_and_explicit(self):
        expected = {
            "Land only": ("Land on; Air off; Logistics off", "§32"),
            "Land + Air": ("Land on; Air on; Logistics off", "§47"),
            "Land + Logistics": ("Land on; Air off; Logistics on", "§58"),
            "Land + Air + Logistics": (
                "Land on; Air on; Logistics on",
                "full Air and Logistics",
            ),
        }
        actual = {}
        module_section = self.doc.split("### Module semantics", 1)[1].split(
            "## Release stages", 1
        )[0]
        for line in module_section.splitlines():
            if line.startswith("| Land"):
                cells = markdown_cells(line)
                actual[cells[0]] = (cells[1], cells[2])
        self.assertEqual(set(actual), set(expected))
        for mode, (switches, source_rule) in expected.items():
            self.assertEqual(actual[mode][0], switches)
            self.assertIn(source_rule.lower(), actual[mode][1].lower())
        self.assertEqual(len(actual), 4)

    def test_owner_approval_and_remaining_decisions_are_recorded(self):
        self.assertIn("Owner-approved engineering baseline (2026-12-04)", self.doc)
        self.assertIn("5a375a62ca2f8823155f1fc7276c535479ee9e77", self.doc)
        self.assertIn(
            "not legal rights/title, external-distribution, or playtest clearance",
            self.doc,
        )
        self.assertIn("does not identify the benchmark PC", self.doc)
        self.assertIn("Owner reply: “Approved”", self.approval)
        self.assertIn("did not identify the Windows benchmark PC", self.approval)
        self.assertRegex(
            self.doc,
            re.compile(
                r"human team sizes.*require source/product verification", re.IGNORECASE
            ),
        )
        self.assertIn("not a settled product claim", self.doc)
        self.assertIn("Product_Scope_Matrix.md", README.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
