"""The journal's bibliography (bibliography.py): identifiers found in every kind of journal file,
curated metadata merged in, versions of one work shown once, author-year citations placed, and
the page built from the real journal.

    python3 docs/scripts/test_bibliography.py
"""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bibliography as bib  # noqa: E402

CURATED = """
screens = ["2026-01-02-screen"]
ignore_mentions = ["Lothaire's Words (2002)"]

[[work]]
ids = ["doi:10.1109/dcc.2012.18"]
title = "Slashing the Time for BWT Inversion"
authors = ["Juha Karkkainen", "Dominik Kempa", "Simon J. Puglisi"]
year = 2012
venue = "2012 Data Compression Conference"
source = "Crossref"

[[work]]
ids = ["arxiv:1908.09125"]
title = "When a Dollar Makes a BWT"
authors = ["Sara Giuliani", "Zsuzsanna Lipták", "Francesco Masillo", "Romeo Rizzi"]
year = 2019
source = "DataCite"

[[work]]
ids = ["doi:10.1016/j.tcs.2020.10.999"]
title = "When a dollar makes a BWT"
authors = ["Sara Giuliani", "Zsuzsanna Lipták", "Francesco Masillo", "Romeo Rizzi"]
year = 2021
venue = "Theoretical Computer Science"
source = "Crossref"

[[about]]
work = "doi:10.1109/dcc.2012.18"
aliases = ["KKP 2012"]
relations = [
  { kind = "shipped", evidence = "docs/scripts/bibliography.py", note = "interleaved traversals" },
  { kind = "obstruction", evidence = "no/such/path.md", note = "Precopy" },
  { kind = "measured", evidence = "research/x.hpp@45939f64a08db583b0d6ca61c4124495ac0c28cc", note = "kept on a research revision" },
]
note = "The super-alphabet is untested."
"""


class Identifiers(unittest.TestCase):
    def keys(self, text):
        return [k for k, _, _ in bib.identifiers(text)]

    def test_forms(self):
        self.assertEqual(self.keys("[x](https://arxiv.org/abs/2612.07135v1)"), ["arxiv:2612.07135"])
        self.assertEqual(self.keys("arXiv:math/0205057 v2"), ["arxiv:math/0205057"])
        self.assertEqual(
            self.keys("https://doi.org/10.48550/arXiv.1908.09125"), ["arxiv:1908.09125"]
        )
        self.assertEqual(
            self.keys("DOI 10.1109/DCC.2012.18, as given"), ["doi:10.1109/dcc.2012.18"]
        )
        self.assertEqual(
            self.keys("doi.org/10.1016/0004-3702(85)90063-3)."),
            ["doi:10.1016/0004-3702(85)90063-3"],
        )
        self.assertEqual(
            self.keys("https://doi.org/10.1016/S0065-2458%2808%2960520-3"),
            ["doi:10.1016/s0065-2458(08)60520-3"],
        )
        self.assertEqual(
            self.keys("10.1007/s00153-006-0030-2?utm_source=chatgpt.com"),
            ["doi:10.1007/s00153-006-0030-2"],
        )
        self.assertEqual(
            self.keys("https://www.combinatorics.org/ojs/index.php/eljc/article/view/v29i3p41"),
            ["ejc:v29i3p41"],
        )
        self.assertEqual(
            self.keys(
                "https://drops.dagstuhl.de/storage/00lipics/lipics-vol161-cpm2020/LIPIcs.CPM.2020.21/LIPIcs.CPM.2020.21.pdf"
            ),
            ["doi:10.4230/lipics.cpm.2020.21"],
        )
        self.assertEqual(
            self.keys("https://www.cambridge.org/core/books/x/ABC123?utm=1"),
            ["url:www.cambridge.org/core/books/x/ABC123"],
        )
        self.assertEqual(
            self.keys("https://github.com/lmmx/mibz2 and https://www.cambridge.org/"), []
        )

    def test_years_and_venues_from_identifiers(self):
        self.assertEqual(bib.year_from("arxiv:0801.0963"), 2008)
        self.assertEqual(bib.year_from("arxiv:math/0205057"), 2002)
        self.assertEqual(bib.year_from("ejc:v33i4p22"), 2026)
        self.assertEqual(
            bib.venue_from("ejc:v29i3p41"), "Electronic Journal of Combinatorics 29(3), P3.41"
        )
        self.assertEqual(bib.label_for("ejc:v29i3p41"), "EJC 29(3) P3.41")
        self.assertEqual(bib.label_for("ejc:v15i1r83"), "EJC 15(1) R83")
        self.assertEqual(bib.year_from("ejc:v17i1r164"), 2010)
        self.assertEqual(
            bib.clean_title("17 R164 — A Theory of Transformation Monoids", "ejc:v17i1r164"),
            "A Theory of Transformation Monoids",
        )


class Build(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.journal = root / "journal"
        (self.journal / "2026-01-01-reading").mkdir(parents=True)
        (self.journal / "2026-01-01-reading.md").write_text(
            "# Reading\n\n"
            "Kärkkäinen, Kempa & Puglisi (2012) slash the time; see DOI 10.1109/DCC.2012.18.\n"
            "The sentinel question is [When a dollar makes a BWT](https://arxiv.org/abs/1908.09125).\n"
            "Its journal version is https://doi.org/10.1016/j.tcs.2020.10.999 and Huffman (1952) is older.\n"
            "Lothaire's Words (2002) is a title, not a citation.\n",
            encoding="utf-8",
        )
        (self.journal / "2026-01-01-reading" / "works.csv").write_text(
            "key,title,authors_as_shown,year\n"
            "navarro2021,Indexing Highly Repetitive String Collections,G. Navarro,2021\n",
            encoding="utf-8",
        )
        (self.journal / "2026-01-01-reading" / "reader.json").write_text(
            '{"title": "Hall sets, Lazard sets and comma-free codes", "url": "https://arxiv.org/abs/1609.05438"}',
            encoding="utf-8",
        )
        (self.journal / "2026-01-03-walk.md").write_text(
            "The walk follows KKP 2012 (not KKP 20120).\n", encoding="utf-8"
        )
        (self.journal / "2026-01-02-screen.md").write_text(
            "| [33(4) P4.22 — Translating Between Representations](https://www.combinatorics.org/ojs/index.php/eljc/article/view/v33i4p22) | 5 |\n"
            "Navarro (2021) again.\n",
            encoding="utf-8",
        )
        self.curated = root / "bibliography.toml"
        self.curated.write_text(CURATED, encoding="utf-8")
        self.page = bib.build(self.journal, self.curated)

    def tearDown(self):
        self.tmp.cleanup()

    def section(self, name):
        part = self.page.split(f"## {name}\n", 1)[1]
        return part.split("\n## ", 1)[0]

    def test_curated_metadata_and_citing_entries(self):
        cited = self.section("Cited")
        self.assertIn(
            "**Slashing the Time for BWT Inversion**. Juha Karkkainen, Dominik Kempa, Simon J. Puglisi (2012).",
            cited,
        )
        self.assertIn(
            "[2026-01-01-reading](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-01-01-reading.md)",
            cited,
        )

    def test_versions_of_one_work_are_one_entry(self):
        cited = self.section("Cited")
        self.assertEqual(cited.lower().count("when a dollar makes a bwt"), 1)
        line = next(l for l in cited.splitlines() if "Dollar" in l or "dollar" in l)
        self.assertIn("doi:10.1016/j.tcs.2020.10.999", line)
        self.assertIn("arXiv:1908.09125", line)
        self.assertIn("Theoretical Computer Science", line)  # the published version leads

    def test_titles_from_structured_files(self):
        self.assertIn("**Hall sets, Lazard sets and comma-free codes**", self.page)
        self.assertIn(
            "**Indexing Highly Repetitive String Collections**. G. Navarro (2021).", self.page
        )

    def test_screened_only_works(self):
        screened = self.section("Screened")
        self.assertIn("**Translating Between Representations**", screened)
        self.assertIn("Electronic Journal of Combinatorics 33(4), P4.22", screened)
        self.assertNotIn("Translating", self.section("Cited"))

    def test_author_year_citations(self):
        named = self.section("Named by author and year, not yet identified")
        self.assertIn("Huffman (1952)", named)
        self.assertNotIn("Kärkkäinen", named)  # matched to Slashing despite the accents
        self.assertNotIn("Navarro (2021)", named)  # matched to the inventory row
        self.assertNotIn("Words (2002)", self.page)  # curated as not a citation (the whole string)
        screen_entry = "[2026-01-02-screen]"
        navarro = next(l for l in self.page.split("\n- ") if "Indexing Highly Repetitive" in l)
        self.assertIn(screen_entry, navarro)  # the mention's entry counts as citing it

    def test_aliases_count_as_citations(self):
        slashing = next(l for l in self.section("Cited").split("\n- ") if "**Slashing" in l)
        self.assertIn("[2026-01-03-walk]", slashing)

    def test_what_the_reading_led_to(self):
        led = self.section("What the reading led to")
        self.assertIn("**Slashing the Time for BWT Inversion** (2012)", led)
        self.assertLess(
            led.index("Shipped: interleaved"), led.index("Obstruction established: Precopy")
        )
        self.assertIn("(no/such/path.md (not found))", led)
        self.assertIn("blob/master/docs/scripts/bibliography.py", led)
        self.assertIn(
            "[research/x.hpp at 45939f64](https://github.com/lmmx/mibz2/blob/45939f64a08db583b0d6ca61c4124495ac0c28cc/research/x.hpp)",
            led,
        )
        self.assertNotIn("When a dollar", led)  # cited, but no record of what it led to
        self.assertIn("Note: The super-alphabet is untested.", self.section("Cited"))

    def test_deterministic(self):
        self.assertEqual(self.page, bib.build(self.journal, self.curated))


class RealJournal(unittest.TestCase):
    def test_builds(self):
        page = bib.build()
        self.assertIn("# Bibliography", page)
        self.assertIn("## Cited", page)


if __name__ == "__main__":
    unittest.main(verbosity=1)
