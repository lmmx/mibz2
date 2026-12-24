#!/usr/bin/env python3
"""Tests for docs/scripts/build_lean_docs.py."""

from __future__ import annotations

import json
import sqlite3
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "docs" / "scripts"))
import build_lean_docs as bld  # noqa: E402


class BuildLeanDocsTests(unittest.TestCase):
    """Verify doc-gen4 Path B helpers: discovery, DB seeding, link rewriting, and anchor checks."""

    def test_read_toolchain_and_discover_modules(self) -> None:
        """Toolchain tag and all LeanBwt modules are discovered from research/lean-bwt/."""
        tag = bld.read_toolchain_tag()
        self.assertTrue(tag.startswith("v4."), tag)
        modules = dict(bld.discover_lean_modules())
        lean_root = ROOT / "research/lean-bwt"
        expected = {"LeanBwt"} | {
            ".".join(p.relative_to(lean_root).with_suffix("").parts)
            for p in (lean_root / "LeanBwt").rglob("*.lean")
        }
        self.assertEqual(set(modules), expected)
        for mod in (
            "LeanBwt",
            "LeanBwt.BWT",
            "LeanBwt.Cost",
            "LeanBwt.Elimination",
            "LeanBwt.FirstReturn",
            "LeanBwt.IET",
            "LeanBwt.Inversion",
            "LeanBwt.TwoStepSelection",
        ):
            self.assertIn(mod, modules)

    def test_parse_mathlib_index_filters_namespaces(self) -> None:
        """Mathlib/Init declarations map to module names; LeanBwt and unknown roots are skipped."""
        payload = {
            "declarations": {
                "Equiv.Perm": {
                    "docLink": "./Mathlib/GroupTheory/Perm/Basic.html#Equiv.Perm",
                    "kind": "def",
                },
                "Nat.find": {
                    "docLink": "./Init/Classical.html#Nat.find",
                    "kind": "def",
                },
                "LeanBwt.lf": {
                    "docLink": "./LeanBwt/BWT.html#LeanBwt.lf",
                    "kind": "abbrev",
                },
                "CustomPkg.foo": {
                    "docLink": "./CustomPkg/Foo.html#CustomPkg.foo",
                    "kind": "def",
                },
            }
        }
        parsed = bld.parse_mathlib_index(payload)
        self.assertEqual(
            parsed,
            {
                "Equiv.Perm": "Mathlib.GroupTheory.Perm.Basic",
                "Nat.find": "Init.Classical",
            },
        )

    def test_seed_mathlib_links_in_db(self) -> None:
        """Seeding keeps only LeanBwt import edges and adds external declarations as render=0."""
        with tempfile.TemporaryDirectory() as tmp:
            db_path = Path(tmp) / "api-docs.db"
            conn = sqlite3.connect(str(db_path))
            conn.executescript(
                """
                CREATE TABLE modules (name TEXT PRIMARY KEY, source_url TEXT);
                CREATE TABLE module_imports (importer TEXT NOT NULL, imported TEXT NOT NULL, PRIMARY KEY (importer, imported));
                CREATE TABLE name_info (
                    module_name TEXT NOT NULL, position INTEGER NOT NULL, kind TEXT,
                    name TEXT NOT NULL, type BLOB NOT NULL, sorried INTEGER NOT NULL,
                    render INTEGER NOT NULL, PRIMARY KEY (module_name, position)
                );
                INSERT INTO modules VALUES ('LeanBwt.BWT', 'https://github.com/lmmx/mibz2/blob/master/research/lean-bwt/LeanBwt/BWT.lean');
                INSERT INTO module_imports VALUES ('LeanBwt', 'LeanBwt.BWT');
                INSERT INTO module_imports VALUES ('LeanBwt.BWT', 'Mathlib.Data.Fin.Tuple.Sort');
                INSERT INTO name_info VALUES ('LeanBwt.BWT', 0, 'abbrev', 'LeanBwt.lf', X'00', 0, 1);
                """
            )
            conn.commit()
            conn.close()

            inserted = bld.seed_mathlib_links_in_db(
                db_path,
                {
                    "Equiv.Perm": "Mathlib.GroupTheory.Perm.Basic",
                    "Tuple.sort": "Mathlib.Data.Fin.Tuple.Sort",
                    "LeanBwt.lf": "LeanBwt.BWT",  # must not overwrite existing
                },
            )
            self.assertEqual(inserted, 2)

            conn = sqlite3.connect(str(db_path))
            imports = list(conn.execute("SELECT importer, imported FROM module_imports"))
            self.assertEqual(imports, [("LeanBwt", "LeanBwt.BWT")])
            ext_rows = dict(
                conn.execute("SELECT name, module_name FROM name_info WHERE render = 0")
            )
            self.assertEqual(
                ext_rows,
                {
                    "Equiv.Perm": "Mathlib.GroupTheory.Perm.Basic",
                    "Tuple.sort": "Mathlib.Data.Fin.Tuple.Sort",
                },
            )
            conn.close()

    def test_rewrite_external_links_preserves_local_links(self) -> None:
        """Relative Mathlib/Init links are rewritten to mathlib4_docs while LeanBwt links stay local."""
        with tempfile.TemporaryDirectory() as tmp:
            doc_dir = Path(tmp)
            (doc_dir / "LeanBwt").mkdir()
            page = doc_dir / "LeanBwt" / "BWT.html"
            page.write_text(
                '<a href="../Mathlib/GroupTheory/Perm/Basic.html#Equiv.Perm">Perm</a>'
                '<a href="../Init/Prelude.html#Nat">Nat</a>'
                '<a href="../LeanBwt/IET.html#LeanBwt.WordIET">WordIET</a>'
                '<a href="../foundational_types.html">Type</a>',
                encoding="utf-8",
            )
            rewritten = bld.rewrite_external_links(doc_dir)
            self.assertEqual(rewritten, 2)
            out = page.read_text(encoding="utf-8")
            self.assertIn(
                f'href="{bld.MATHLIB_DOCS_BASE}/Mathlib/GroupTheory/Perm/Basic.html#Equiv.Perm"',
                out,
            )
            self.assertIn(f'href="{bld.MATHLIB_DOCS_BASE}/Init/Prelude.html#Nat"', out)
            self.assertIn('href="../LeanBwt/IET.html#LeanBwt.WordIET"', out)
            self.assertIn('href="../foundational_types.html"', out)

    def test_verify_lean_docs_checks_stage_anchors_and_no_mathlib_tree(self) -> None:
        """Verification confirms all stage-page Lean anchors and rejects emitted Mathlib directories."""
        meta = json.loads(bld.STAGE_DATA.read_text(encoding="utf-8"))
        modules = bld.discover_lean_modules()
        with tempfile.TemporaryDirectory() as tmp:
            out_dir = Path(tmp)
            (out_dir / "LeanBwt").mkdir()
            (out_dir / "index.html").write_text("<h1>LeanBwt</h1>", encoding="utf-8")
            # Build minimal HTML containing every anchor referenced in stage-pages-data.json.
            anchors_by_file: dict[str, set[str]] = {}
            for st in meta["stages"]:
                for sym in st["lean_symbols"]:
                    rel = (
                        Path(sym["file"].removeprefix("research/lean-bwt/"))
                        .with_suffix(".html")
                        .as_posix()
                    )
                    anchors_by_file.setdefault(rel, set()).add(sym["name"])
            for _mod, rel_lean in modules:
                rel_html = rel_lean.with_suffix(".html").as_posix()
                ids = anchors_by_file.get(rel_html, set())
                body = "".join(f'<div id="{name}"></div>' for name in sorted(ids))
                body += f'<a href="{bld.MATHLIB_DOCS_BASE}/Init/Prelude.html#Nat">Nat</a>'
                target = out_dir / rel_html
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(body, encoding="utf-8")

            self.assertEqual(bld.verify_lean_docs(out_dir, modules), [])

            # Emitting a Mathlib directory violates Path B.
            (out_dir / "Mathlib").mkdir()
            errs = bld.verify_lean_docs(out_dir, modules)
            self.assertTrue(any("Mathlib/" in e for e in errs), errs)


if __name__ == "__main__":
    unittest.main()
