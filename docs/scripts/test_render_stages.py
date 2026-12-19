#!/usr/bin/env python3
"""Tests for docs/scripts/render_stages.py."""

from __future__ import annotations

import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "docs" / "scripts"))
import render_stages as rs  # noqa: E402


class RenderStagesTests(unittest.TestCase):
    """Verify stage-page rendering, drift detection, and repo sync."""

    def test_build_blocks_clean(self) -> None:
        """All data files and source line references build cleanly with zero errors."""
        blocks, errors = rs.build_blocks()
        self.assertEqual(errors, [], f"unexpected data/source errors: {errors}")
        self.assertIn("overview-stacked-svg", blocks)
        self.assertIn("overview-stage-table", blocks)
        self.assertIn("overview-headroom-table", blocks)
        self.assertIn("overview-counts-table", blocks)

        meta = json.loads((rs.RESULTS_DIR / "stage-pages-data.json").read_text())
        lean_base = meta["lean_docs_base"]
        self.assertEqual(len(meta["stages"]), 8)
        for st in meta["stages"]:
            slug = st["slug"]
            for suffix in (
                "summary",
                "cost-table",
                "substage-table",
                "lean-table",
                "rust-table",
                "levers-table",
            ):
                self.assertIn(f"{slug}-{suffix}", blocks)
            self.assertIn(lean_base, blocks[f"{slug}-lean-table"])
            self.assertIn("i9 planner headroom", blocks[f"{slug}-summary"])

    def test_drift_detection(self) -> None:
        """Mutating a rendered block is detected when re-applying fresh data."""
        blocks, errors = rs.build_blocks()
        self.assertEqual(errors, [])
        sample = (
            "Before\n"
            "<!-- stages:begin huffman-summary -->\n"
            "stale number 99.9%\n"
            "<!-- stages:end huffman-summary -->\n"
            "After\n"
        )
        check_errors: list[str] = []
        rendered = rs.apply_blocks(sample, blocks, "test.md", check_errors)
        self.assertEqual(check_errors, [])
        self.assertNotEqual(rendered, sample)
        self.assertIn(blocks["huffman-summary"], rendered)

    def test_unknown_block_errors(self) -> None:
        """An unrecognised marker id is reported as an error."""
        blocks, _ = rs.build_blocks()
        sample = (
            "<!-- stages:begin nonexistent-block -->\nx\n"
            "<!-- stages:end nonexistent-block -->\n"
        )
        check_errors: list[str] = []
        rs.apply_blocks(sample, blocks, "test.md", check_errors)
        self.assertTrue(any("nonexistent-block" in e for e in check_errors))

    def test_repo_pages_in_sync(self) -> None:
        """Every committed stage page under docs/site/stages/ matches the data files."""
        blocks, errors = rs.build_blocks()
        self.assertEqual(errors, [])
        pages = sorted(rs.STAGES_DIR.glob("*.md"))
        self.assertEqual(len(pages), 9, "expected overview index.md plus 8 stage pages")
        for page in pages:
            old = page.read_text()
            page_errors: list[str] = []
            new = rs.apply_blocks(old, blocks, str(page.relative_to(ROOT)), page_errors)
            self.assertEqual(page_errors, [], f"errors in {page.name}: {page_errors}")
            self.assertEqual(
                old,
                new,
                f"{page.relative_to(ROOT)} disagrees with research/cost-map/results/; "
                "run python3 docs/scripts/render_stages.py",
            )

    def test_verify_source_lines_checks_kind(self) -> None:
        """Lean source verification rejects a mismatched declaration kind on a cited line."""
        meta = json.loads((rs.RESULTS_DIR / "stage-pages-data.json").read_text())
        bad_meta = {
            "stages": [
                {
                    "id": "pass-1",
                    "lean_symbols": [
                        {
                            "name": "LeanBwt.lf",
                            "kind": "theorem",  # actual kind is abbrev
                            "file": "research/lean-bwt/LeanBwt/BWT.lean",
                            "line": next(
                                s["line"]
                                for st in meta["stages"]
                                if st["id"] == "pass-1"
                                for s in st["lean_symbols"]
                                if s["name"] == "LeanBwt.lf"
                            ),
                        }
                    ],
                    "rust_functions": [],
                }
            ]
        }
        errors: list[str] = []
        rs.verify_source_lines(bad_meta, errors)
        self.assertTrue(any("Lean theorem LeanBwt.lf" in e for e in errors), errors)

    def test_verify_source_lines_checks_namespace(self) -> None:
        """Lean source verification rejects a wrong namespace qualification on a cited line."""
        meta = json.loads((rs.RESULTS_DIR / "stage-pages-data.json").read_text())
        bad_meta = {
            "stages": [
                {
                    "id": "induction",
                    "lean_symbols": [
                        {
                            "name": "LeanBwt.WordIET.elimToWidth",  # actual namespace is LeanBwt
                            "kind": "def",
                            "file": "research/lean-bwt/LeanBwt/Cost.lean",
                            "line": next(
                                s["line"]
                                for st in meta["stages"]
                                if st["id"] == "induction"
                                for s in st["lean_symbols"]
                                if s["name"] == "LeanBwt.elimToWidth"
                            ),
                        }
                    ],
                    "rust_functions": [],
                }
            ]
        }
        errors: list[str] = []
        rs.verify_source_lines(bad_meta, errors)
        self.assertTrue(any("Lean namespace mismatch" in e for e in errors), errors)


if __name__ == "__main__":
    unittest.main()
