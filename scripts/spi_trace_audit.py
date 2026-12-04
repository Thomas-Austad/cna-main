"""Audit SPI coverage badges against the canonical case list and trace register."""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
from collections import Counter
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
VENDOR_ROOT = ROOT / "vendor" / "cna"
CASES_PATH = VENDOR_ROOT / "data" / "spi-cases.json"
RULES_DIR = VENDOR_ROOT / "rules"
REGISTER_PATH = ROOT / "docs" / "planning" / "Rule_Traceability_Register.csv"
AUDIT_MANIFEST_PATH = ROOT / "docs" / "planning" / "Audit_Manifest.json"
GOLDEN_PATH = ROOT / "docs" / "evidence" / "P01-08-spi-golden.json"

BADGE = re.compile(r"^\s{0,3}:::\s+(spi|spi-ref|spi-omit)\s+(.*?)\s*$")
CASE_ID = re.compile(r"^\d{1,2}\.\d{1,2}$")
OMISSION_KINDS = {
    "covered_elsewhere",
    "digital_ui_or_reporting",
    "documentary",
    "source_data_blocked",
}
TRACE_COLUMNS = {
    "case",
    "source_disposition",
    "source_path",
    "source_line",
    "omission_reason",
    "implementation_status",
    "module",
    "requirement_kind",
    "rule_version",
}


class TraceAuditError(ValueError):
    """Actionable source coverage or trace-register failure."""


def _read_json(path: Path, label: str) -> dict[str, Any]:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as exc:
        raise TraceAuditError(f"{label}: unable to read valid JSON: {exc}") from exc
    if not isinstance(value, dict):
        raise TraceAuditError(f"{label}: expected a JSON object")
    return value


def _sha256(path: Path, label: str) -> str:
    try:
        return hashlib.sha256(path.read_bytes()).hexdigest()
    except OSError as exc:
        raise TraceAuditError(f"{label}: unable to read input: {exc}") from exc


def _source_module(source_path: str) -> str:
    parts = Path(source_path).parts
    if len(parts) < 2 or parts[0] != "rules" or not source_path.endswith(".md"):
        raise TraceAuditError(f"{source_path}: expected a vendor rules Markdown path")
    if len(parts) > 2 and parts[1] in {"air", "logistics", "scenarios"}:
        return parts[1]
    return "core"


def parse_badges(rules_dir: Path) -> dict[str, list[dict[str, Any]]]:
    badges_by_file: dict[str, list[dict[str, Any]]] = {}
    try:
        paths = sorted(rules_dir.rglob("*.md"))
    except OSError as exc:
        raise TraceAuditError(
            f"{rules_dir}: unable to enumerate rule files: {exc}"
        ) from exc
    if not paths:
        raise TraceAuditError(f"{rules_dir}: no rule Markdown files found")
    for path in paths:
        try:
            content = path.read_text(encoding="utf-8")
            relative = path.relative_to(VENDOR_ROOT).as_posix()
        except (OSError, UnicodeError, ValueError) as exc:
            raise TraceAuditError(f"{path}: unable to read rule source: {exc}") from exc
        badges: list[dict[str, Any]] = []
        for line_number, line in enumerate(content.splitlines(), start=1):
            match = BADGE.match(line)
            if match is None:
                continue
            kind, remainder = match.groups()
            reason = None
            if kind == "spi-omit":
                parts = re.split(r"\s+(?:—|--)\s+", remainder, maxsplit=1)
                remainder = parts[0]
                reason = parts[1].strip() if len(parts) > 1 else None
            cases = remainder.split()
            if not cases:
                raise TraceAuditError(
                    f"{relative}:{line_number}: {kind} badge has no case IDs"
                )
            badges.append(
                {
                    "kind": kind,
                    "cases": cases,
                    "reason": reason,
                    "line": line_number,
                }
            )
        badges_by_file[relative] = badges
    return badges_by_file


def read_register(path: Path) -> list[dict[str, str]]:
    try:
        with path.open(encoding="utf-8-sig", newline="") as stream:
            reader = csv.DictReader(stream)
            fields = set(reader.fieldnames or [])
            missing = TRACE_COLUMNS - fields
            if missing:
                raise TraceAuditError(
                    f"{path}: missing trace columns: {', '.join(sorted(missing))}"
                )
            rows = list(reader)
    except TraceAuditError:
        raise
    except (OSError, UnicodeError, csv.Error) as exc:
        raise TraceAuditError(f"{path}: unable to read trace register: {exc}") from exc
    for line_number, row in enumerate(rows, start=2):
        if None in row or any(value is None for value in row.values()):
            raise TraceAuditError(f"{path} row {line_number}: malformed CSV row")
    return rows


def hash_register_rows(rows: list[dict[str, str]]) -> str:
    """Hash the parsed register independently of checkout newline conventions."""
    canonical = json.dumps(
        rows, ensure_ascii=False, sort_keys=True, separators=(",", ":")
    ).encode("utf-8")
    return hashlib.sha256(canonical).hexdigest()


def _normal_badges(
    badges_by_file: dict[str, list[dict[str, Any]]], case_ids: set[str]
) -> tuple[
    dict[str, list[dict[str, Any]]],
    dict[str, list[dict[str, Any]]],
    list[str],
    list[dict[str, Any]],
]:
    primary: dict[str, list[dict[str, Any]]] = {}
    omitted: dict[str, list[dict[str, Any]]] = {}
    references: list[str] = []
    normalized: list[dict[str, Any]] = []
    for source_path, badges in sorted(badges_by_file.items()):
        if not source_path.startswith("rules/") or not source_path.endswith(".md"):
            raise TraceAuditError(f"{source_path}: badge source is outside rules/")
        for badge in badges:
            kind = badge.get("kind")
            cases = badge.get("cases")
            line = badge.get("line")
            reason = badge.get("reason")
            if kind not in {"spi", "spi-ref", "spi-omit"}:
                raise TraceAuditError(
                    f"{source_path}:{line}: unknown badge kind {kind}"
                )
            if not isinstance(line, int) or line < 1:
                raise TraceAuditError(f"{source_path}: badge has invalid source line")
            if not isinstance(cases, list) or not cases:
                raise TraceAuditError(
                    f"{source_path}:{line}: {kind} badge has no cases"
                )
            if kind == "spi-omit" and (
                not isinstance(reason, str) or not reason.strip()
            ):
                raise TraceAuditError(
                    f"{source_path}:{line}: spi-omit badge requires a reason"
                )
            normalized.append(
                {
                    "path": source_path,
                    "line": line,
                    "kind": kind,
                    "cases": cases,
                    "reason": reason,
                }
            )
            for case in cases:
                if not isinstance(case, str) or CASE_ID.fullmatch(case) is None:
                    raise TraceAuditError(
                        f"{source_path}:{line}: invalid case ID {case!r}"
                    )
                if case not in case_ids:
                    raise TraceAuditError(
                        f"{source_path}:{line}: unknown SPI case {case}"
                    )
                event = {
                    "source_path": source_path,
                    "source_line": line,
                    "reason": reason,
                }
                if kind == "spi":
                    primary.setdefault(case, []).append(event)
                elif kind == "spi-omit":
                    omitted.setdefault(case, []).append(event)
                else:
                    references.append(case)
    duplicates = {case: events for case, events in primary.items() if len(events) != 1}
    if duplicates:
        case = min(duplicates)
        raise TraceAuditError(f"SPI case {case} has duplicate primary badges")
    return primary, omitted, references, normalized


def build_audit(
    cases_document: dict[str, Any],
    badges_by_file: dict[str, list[dict[str, Any]]],
    trace_rows: list[dict[str, str]],
    source_pin: dict[str, Any],
    inputs_sha256: dict[str, str],
) -> dict[str, Any]:
    cases = cases_document.get("cases")
    if not isinstance(cases, list) or not cases:
        raise TraceAuditError("data/spi-cases.json: expected a nonempty cases array")
    case_ids: list[str] = []
    for index, case in enumerate(cases):
        case_id = case.get("id") if isinstance(case, dict) else None
        if not isinstance(case_id, str) or CASE_ID.fullmatch(case_id) is None:
            raise TraceAuditError(f"data/spi-cases.json/cases/{index}/id: invalid ID")
        case_ids.append(case_id)
    if len(case_ids) != len(set(case_ids)):
        raise TraceAuditError("data/spi-cases.json: duplicate canonical case IDs")
    canonical_ids = set(case_ids)

    primary, omitted, references, _normalized = _normal_badges(
        badges_by_file, canonical_ids
    )
    missing_ids = canonical_ids - set(primary) - set(omitted)
    if missing_ids:
        raise TraceAuditError(
            "unclassified SPI cases: "
            + ", ".join(sorted(missing_ids, key=_case_sort_key)[:12])
        )
    active_omitted = set(omitted) - set(primary)
    overlap = set(omitted) & set(primary)

    if len(trace_rows) != len(canonical_ids):
        raise TraceAuditError(
            f"trace register has {len(trace_rows)} rows for {len(canonical_ids)} cases"
        )
    rows_by_case: dict[str, dict[str, str]] = {}
    for row in trace_rows:
        case_id = row["case"].strip()
        if case_id not in canonical_ids:
            raise TraceAuditError(f"trace register contains unknown case {case_id!r}")
        if case_id in rows_by_case:
            raise TraceAuditError(f"trace register duplicates case {case_id}")
        rows_by_case[case_id] = row
    missing_rows = canonical_ids - set(rows_by_case)
    if missing_rows:
        raise TraceAuditError(
            "trace register is missing cases: "
            + ", ".join(sorted(missing_rows, key=_case_sort_key)[:12])
        )

    source_commit = source_pin.get("commit")
    source_tree = source_pin.get("source_tree_sha1") or source_pin.get("tree_sha1")
    if not isinstance(source_commit, str) or not isinstance(source_tree, str):
        raise TraceAuditError(
            "Audit_Manifest.json: pinned source commit/tree is missing"
        )
    rule_version = f"cna-main@{source_commit}"

    for case_id in sorted(canonical_ids, key=_case_sort_key):
        row = rows_by_case[case_id]
        module = _source_module(row["source_path"])
        if row["module"] != module:
            raise TraceAuditError(
                f"trace register {case_id}: module {row['module']!r} does not match {module!r}"
            )
        if row["rule_version"] != rule_version:
            raise TraceAuditError(
                f"trace register {case_id}: rule_version does not match pinned source"
            )
        if not row["implementation_status"].strip():
            raise TraceAuditError(
                f"trace register {case_id}: implementation_status is blank"
            )
        if case_id in primary:
            event = primary[case_id][0]
            if row["source_disposition"] != "restated":
                raise TraceAuditError(
                    f"trace register {case_id}: primary source badge must be restated"
                )
            if row["source_path"] != event["source_path"] or row["source_line"] != str(
                event["source_line"]
            ):
                raise TraceAuditError(
                    f"trace register {case_id}: primary source location differs from badge"
                )
            if row["omission_reason"].strip():
                raise TraceAuditError(
                    f"trace register {case_id}: restated case has an omission reason"
                )
            if row["requirement_kind"] != "restated_rule":
                raise TraceAuditError(
                    f"trace register {case_id}: primary case must be restated_rule"
                )
        else:
            if row["source_disposition"] != "omitted":
                raise TraceAuditError(
                    f"trace register {case_id}: omission badge must be classified omitted"
                )
            matches = [
                event
                for event in omitted[case_id]
                if row["source_path"] == event["source_path"]
                and row["source_line"] == str(event["source_line"])
            ]
            if not matches:
                raise TraceAuditError(
                    f"trace register {case_id}: omission source location differs from badge"
                )
            reason = matches[0]["reason"]
            expected_reason = f"{row['source_path']}:{row['source_line']}: {reason}"
            if row["omission_reason"] != expected_reason:
                raise TraceAuditError(
                    f"trace register {case_id}: omission reason differs from badge"
                )
            if row["requirement_kind"] not in OMISSION_KINDS:
                raise TraceAuditError(
                    f"trace register {case_id}: omission is not classified documentary, "
                    "covered, UI/reporting, or source-blocked"
                )

    omissions = []
    for case_id in sorted(active_omitted, key=_case_sort_key):
        row = rows_by_case[case_id]
        event = next(
            event
            for event in omitted[case_id]
            if row["source_path"] == event["source_path"]
            and row["source_line"] == str(event["source_line"])
        )
        omissions.append(
            {
                "case": case_id,
                "source_path": event["source_path"],
                "source_line": event["source_line"],
                "reason": event["reason"],
                "requirement_kind": row["requirement_kind"],
            }
        )

    classifications = Counter(item["requirement_kind"] for item in omissions)
    return {
        "schema_version": 1,
        "source_pin": {"commit": source_commit, "tree_sha1": source_tree},
        "inputs_sha256": inputs_sha256,
        "summary": {
            "case_count": len(case_ids),
            "primary_case_count": len(primary),
            "omitted_case_count": len(active_omitted),
            "primary_duplicate_case_count": 0,
            "primary_omission_overlap_count": len(overlap),
            "omission_badge_case_count": len(omitted),
            "cross_reference_badge_count": len(references),
            "cross_reference_unique_case_count": len(set(references)),
            "uncovered_case_count": len(missing_ids),
            "omission_classifications": dict(sorted(classifications.items())),
        },
        "omissions": omissions,
    }


def _case_sort_key(case_id: str) -> tuple[int, int]:
    major, minor = case_id.split(".", maxsplit=1)
    return int(major), int(minor)


def build_report() -> dict[str, Any]:
    cases_document = _read_json(CASES_PATH, "data/spi-cases.json")
    audit_manifest = _read_json(AUDIT_MANIFEST_PATH, "Audit_Manifest.json")
    source_pin = {
        "commit": audit_manifest.get("source_commit"),
        "source_tree_sha1": audit_manifest.get("source_tree_sha1"),
    }
    badges_by_file = parse_badges(RULES_DIR)
    trace_rows = read_register(REGISTER_PATH)
    normalized = []
    for path, badges in sorted(badges_by_file.items()):
        for badge in badges:
            normalized.append(
                {
                    "path": path,
                    "line": badge["line"],
                    "kind": badge["kind"],
                    "cases": badge["cases"],
                    "reason": badge["reason"],
                }
            )
    normalized_hash = hashlib.sha256(
        json.dumps(
            normalized, ensure_ascii=False, sort_keys=True, separators=(",", ":")
        ).encode("utf-8")
    ).hexdigest()
    inputs_sha256 = {
        "data/spi-cases.json": _sha256(CASES_PATH, "data/spi-cases.json"),
        "normalized_trace_register_rows": hash_register_rows(trace_rows),
        "rules/coverage.md": _sha256(
            VENDOR_ROOT / "rules" / "coverage.md", "rules/coverage.md"
        ),
        "normalized_badges": normalized_hash,
    }
    return build_audit(
        cases_document, badges_by_file, trace_rows, source_pin, inputs_sha256
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check", action="store_true", help="compare to the frozen golden"
    )
    parser.parse_args()
    try:
        actual = build_report()
        expected = _read_json(GOLDEN_PATH, "P01-08 golden fixture")
        if actual != expected:
            raise TraceAuditError(
                "SPI trace audit differs from the frozen golden fixture; review source and "
                "trace changes before updating the evidence"
            )
    except TraceAuditError as exc:
        parser.exit(1, f"SPI trace audit failed: {exc}\n")
    summary = actual["summary"]
    print(
        "SPI trace audit valid: "
        f"{summary['case_count']} cases; "
        f"{summary['primary_case_count']} primary; "
        f"{summary['omitted_case_count']} classified omissions; "
        f"{summary['cross_reference_badge_count']} references; "
        f"{summary['uncovered_case_count']} unclassified."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
