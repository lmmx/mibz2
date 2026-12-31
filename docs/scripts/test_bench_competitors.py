"""The i9 comparison's data (bench_competitors.py).

python3 docs/scripts/test_bench_competitors.py
"""

import json
import math
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench_competitors as bc  # noqa: E402

NOISE = [0.01, -0.01, 0.02, -0.02, 0.0]


class TestCompetitors(unittest.TestCase):
    """Made-up records, in temporary directories."""

    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.campaign, self.scaling = Path(self.tmp.name, "c"), Path(self.tmp.name, "s")
        self.campaign.mkdir()
        self.scaling.mkdir()

    def rows(self, key: str, secs: dict, corpus: str = "wikidata") -> list[dict]:
        """secs: (decoder, threads) -> seconds. 1 GB of output, so GB/s is 1 / seconds."""
        return [
            {
                key: d,
                "round": i,
                "corpus": corpus,
                "threads": t,
                "termination": "success",
                "wall": s * math.exp(n),
                "api_s": s * math.exp(n) / 2,
                "cpu": s,
                "rss_kb": 1024,
                "out": 10**9,
                "hash": "h",
            }
            for (d, t), s in secs.items()
            for i, n in enumerate(NOISE)
        ]

    def write(self, root: Path, name: str, meta: dict, rows: list[dict]) -> None:
        d = root / name
        d.mkdir()
        (d / "meta.json").write_text(json.dumps(meta))
        (d / "runs.jsonl").write_text("\n".join(map(json.dumps, rows)))

    def record(
        self, release: str, secs: dict, contract: str = "stream", cpu: str = "A", **kw
    ) -> None:
        meta = {
            "name": contract,
            "contract": contract,
            "time": "wall" if contract == "stream" else "api_s",
            "date": "2027-01-01",
            "cpu": cpu,
            "cores": 10,
            "cpus": 20,
            "release": release,
            "versions": {"mibz2": release, "lbzip2": "2.5"},
            "files": {"wikidata": {"sha256": "f"}},
        }
        self.write(
            self.campaign, f"{contract}-{release}-{cpu}", meta, self.rows("decoder", secs, **kw)
        )

    def earlier(self, release: str, secs: dict, sha256: str = "f") -> None:
        meta = {
            "date": "2026-12-31",
            "cpu": "A",
            "cores": 10,
            "cpus": 20,
            "ref": "mibz2",
            "arms": {"mibz2": release, "lbzip2": "lbzip2 2.5", "mibz2@old": "0.0.1"},
            "files": {"wikidata": {"sha256": sha256}},
        }
        self.write(self.scaling, release, meta, self.rows("arm", secs))

    def build(self) -> dict:
        return bc.build(self.campaign, self.scaling)

    def test_figures(self) -> None:
        self.record("1.0.0", {("mibz2", 1): 0.5, ("pbz2", 1): 1.0})
        cell = self.build()["cells"]["stream"]["wikidata"]["1"]
        self.assertAlmostEqual(cell["mibz2"]["gbps"][0], 2, places=3)
        self.assertAlmostEqual(cell["pbz2"]["over"][0], 2, places=3)
        self.assertTrue(cell["mibz2"]["gbps"][1] < 2 < cell["mibz2"]["gbps"][2])

    def test_whole_output_uses_its_own_time(self) -> None:
        self.record("1.0.0", {("mibz2", 1): 0.5}, contract="whole")
        self.assertAlmostEqual(
            self.build()["cells"]["whole"]["wikidata"]["1"]["mibz2"]["gbps"][0], 4, places=3
        )

    def test_newest_release_only(self) -> None:
        self.earlier("0.9.0", {("mibz2", 1): 0.5, ("lbzip2", 1): 1})
        self.earlier("0.10.0", {("mibz2", 2): 0.5, ("lbzip2", 2): 1, ("mibz2@old", 2): 9})
        data = self.build()
        self.assertEqual(data["release"], "0.10.0")
        self.assertEqual(list(data["cells"]["stream"]["wikidata"]), ["2"])
        self.assertEqual(set(data["cells"]["stream"]["wikidata"]["2"]), {"mibz2", "lbzip2"})

    def test_a_campaign_outranks_a_later_release_scaling_record(self) -> None:
        self.record("1.0.0", {("mibz2", 1): 0.5, ("pbz2", 1): 1.0})
        self.earlier("1.0.1", {("mibz2", 1): 0.1, ("lbzip2", 1): 1})
        data = self.build()
        self.assertEqual(data["release"], "1.0.0")
        self.assertNotIn("lbzip2", data["cells"]["stream"]["wikidata"]["1"])

    def test_earlier_lbzip2_joins_only_if_mibz2_agrees(self) -> None:
        self.record("1.0.0", {("mibz2", 1): 0.5, ("pbz2", 1): 1.0, ("mibz2", 2): 0.25})
        self.earlier(
            "1.0.0", {("mibz2", 1): 0.505, ("lbzip2", 1): 2.02, ("mibz2", 2): 0.3, ("lbzip2", 2): 1}
        )
        cells = self.build()["cells"]["stream"]["wikidata"]
        self.assertAlmostEqual(
            cells["1"]["lbzip2"]["over"][0], 4, places=3
        )  # (against its own rounds' mibz2)
        self.assertNotIn("lbzip2", cells["2"])

    def test_another_corpus_file_never_joins(self) -> None:
        self.record("1.0.0", {("mibz2", 1): 0.5, ("pbz2", 1): 1.0})
        self.earlier("1.0.0", {("mibz2", 1): 0.5, ("lbzip2", 1): 2}, sha256="other")
        self.assertNotIn("lbzip2", self.build()["cells"]["stream"]["wikidata"]["1"])

    def test_another_cpu_or_output_is_refused(self) -> None:
        self.record("1.0.0", {("mibz2", 1): 0.5})
        self.record("1.0.0", {("mibz2", 1): 0.5}, contract="whole", cpu="B")
        with self.assertRaises(SystemExit):
            self.build()
        rows = self.rows("decoder", {("mibz2", 1): 1, ("pbz2", 1): 1})
        rows[-1]["hash"] = "different"
        with self.assertRaises(SystemExit):
            bc.cells([{**r, "contract": "stream", "secs": r["wall"]} for r in rows], "x")

    def test_matrix(self) -> None:
        self.record(
            "1.0.0",
            {
                ("mibz2", 1): 0.5,
                ("pbz2", 1): 1.0,
                ("libbzip2", 1): 0.4,
                ("mibz2", 4): 0.2,
                ("pbz2", 4): 0.2,
            },
        )
        html = bc.matrix(self.build())
        self.assertIn('<strong>\u221220%</strong><b>#2 / 3</b><small class="cp-libbzip2">', html)
        self.assertIn("cp-close", html)
        self.assertIn("0/1 clear lead</strong><small>1/2 matched wins", html)
        self.assertEqual(
            html.count(">not run<"), 13
        )  # (every other corpus, and all of whole output)

    def test_verdicts(self) -> None:
        self.assertEqual(
            [bc.verdict(o) for o in ([2, 1.9, 2.1], [0.5, 0.4, 0.6], [1, 0.9, 1.1])],
            ["pos", "neg", "close"],
        )
        self.assertFalse(bc.clear([1.04, 1.03, 1.05]))
        self.assertTrue(bc.clear([1.06, 1.01, 1.1]))


if __name__ == "__main__":
    unittest.main()
