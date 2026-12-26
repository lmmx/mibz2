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

    def test_chase_schedule(self) -> None:
        """The lane replay gives the turn count recorded in the film's EVIDENCE.md."""
        block = json.loads(rs.FILM_BLOCK.read_text())
        placed, rounds = rs.chase_schedule(block["parts"]["hops"], 12)
        self.assertEqual(rounds * 12 * 32, 118_656)
        self.assertEqual(len(placed), 96)
        self.assertEqual(rs.chase_schedule([32, 33, 1], 2), ([(0, 0, 1), (1, 0, 2), (0, 1, 1)], 2))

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

    def test_rust_shifted_line_passes_and_resolves(self) -> None:
        """Shifting a Rust function's line number does not fail check; write mode resolves it."""
        meta = json.loads((rs.RESULTS_DIR / "stage-pages-data.json").read_text())
        # Shift a real Rust function's recorded line far away from its actual line.
        shifted_meta = json.loads(json.dumps(meta))
        target_fn = next(
            fn
            for st in shifted_meta["stages"]
            if st["id"] == "pass-1"
            for fn in st["rust_functions"]
            if fn["name"] == "OutQMeta::push_slow"
        )
        actual_line = target_fn["line"]
        target_fn["line"] = 1  # stale line number

        errors: list[str] = []
        resolved = rs.verify_source_lines(shifted_meta, errors)
        self.assertEqual(errors, [], f"shifted Rust line should not fail: {errors}")
        self.assertEqual(resolved[(target_fn["file"], target_fn["name"])], actual_line)

        # Write mode regenerates the metadata line and the rendered Rust table link.
        blocks, write_errors = rs.build_blocks(resolve_rust_lines=True, meta=shifted_meta)
        self.assertEqual(write_errors, [])
        self.assertEqual(target_fn["line"], actual_line)
        self.assertIn(f"src/open/outq.rs#L{actual_line}", blocks["pass-1-rust-table"])

    def test_rust_missing_function_fails(self) -> None:
        """A disappeared or renamed Rust function still fails source verification."""
        bad_meta = {
            "stages": [
                {
                    "id": "pass-1",
                    "lean_symbols": [],
                    "rust_functions": [
                        {
                            "name": "OutQMeta::does_not_exist_anymore",
                            "file": "src/open/outq.rs",
                            "line": 1,
                            "role": "deleted function",
                        }
                    ],
                }
            ]
        }
        errors: list[str] = []
        rs.verify_source_lines(bad_meta, errors)
        self.assertTrue(
            any("OutQMeta::does_not_exist_anymore" in e for e in errors),
            errors,
        )

    def test_resolve_rust_function_line_impl_disambiguation(self) -> None:
        """Duplicate method names across impl blocks resolve to the matching impl."""
        sample = [
            "impl First {",
            "    fn push_slow(&self) {}",
            "}",
            "impl<'a, const C: usize> Second<'a, C> {",
            "    pub(super) fn push_slow(&mut self) {}",
            "}",
            "/* fn push_slow() {} */",
        ]
        self.assertEqual(rs.resolve_rust_function_line(sample, "First::push_slow"), 2)
        self.assertEqual(rs.resolve_rust_function_line(sample, "Second::push_slow"), 5)
        self.assertIsNone(rs.resolve_rust_function_line(sample, "Second::vanished"))


    def test_catalogue_table_renderers(self) -> None:
        """Catalogue renderers cover all 8 stages plus fallback-bwt-only primitives."""
        slugs = (
            "huffman",
            "mtf-and-runs",
            "pass-1",
            "induction",
            "wiring",
            "chase",
            "spelling",
            "settle",
        )
        entries = []
        for idx, slug in enumerate(slugs):
            entries.append(
                {
                    "arm": f"arm_{slug.replace('-', '_')}",
                    "primitive_id": f"prim_{slug.replace('-', '_')}",
                    "isa": "avx2_test" if idx % 2 == 0 else "scalar_ref",
                    "stages": [slug],
                    "provenance": {"project": f"proj-{slug}", "licence": "MIT"},
                    "ms_233_default": 10.0 + idx,
                    "ns_per_unit_default": 0.5 + idx * 0.1,
                    "ms_233_jcc32": 10.2 + idx,
                    "ns_per_unit_jcc32": 0.52 + idx * 0.1,
                    "paired_default": {"min": 0.84, "median": 0.85, "max": 0.86},
                }
            )
        entries.append(
            {
                "arm": "bipsi_rows",
                "primitive_id": "libsais_bipsi_symbol_rows",
                "isa": "portable_ref",
                "stages": ["fallback-bwt"],
                "provenance": {"project": "libsais", "licence": "Apache-2.0"},
                "ms_233_default": 290.1,
                "ns_per_unit_default": 1.38,
                "ms_233_jcc32": 291.0,
                "ns_per_unit_jcc32": 1.39,
                "paired_default": 1.0,
            }
        )
        catalogue = {
            "evidence_sha256": "abcd1234" * 8,
            "entries": entries,
        }
        blob_base = "https://github.com/lmmx/mibz2/blob/master"
        for slug in slugs:
            table = rs.render_stage_catalogue_table(slug, catalogue, blob_base)
            self.assertIn(f"proj-{slug} (MIT)", table)
            self.assertIn("0.850×", table)
            self.assertIn("Default ns/unit (ms)", table)
            self.assertIn("`jcc32` ns/unit (ms)", table)
            self.assertIn("catalogue_spec.py", table)
            self.assertIn("Catalogue.lean", table)
            self.assertIn("abcd1234abcd", table)

        overview = rs.render_overview_catalogue_table(catalogue, blob_base)
        self.assertIn("9 measured i9 arms", overview)
        self.assertIn("libsais_bipsi_symbol_rows", overview)
        self.assertIn("libsais (Apache-2.0)", overview)
        self.assertIn("primitive-catalogue.json", overview)
        for slug in slugs:
            self.assertIn(f"[{slug}.md]({slug}.md)", overview)


if __name__ == "__main__":
    unittest.main()
