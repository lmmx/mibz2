"""The pre-data memory-gain decision on synthetic complete and invalid runs."""

import unittest

import segmented_scratch_i9 as seg
from forward_adopt_rescue import InvalidRun


class ScoreTests(unittest.TestCase):
    def setUp(self):
        names = ("wikidata", "text", *seg.SECONDARY)
        self.refs = {name: {"out": 128, "hash": "abcd"} for name in names}
        self.rows = []
        for corpus, threads in seg.CELLS:
            for rd in range(seg.ROUNDS):
                for arm in ("base", "head"):
                    jitter = 1 + 0.002 * ((rd * 7 + threads) % 5 - 2)
                    rss = 100.0
                    if arm == "head" and corpus == "text":
                        rss = 84.0 * jitter
                    self.rows.append(
                        dict(
                            corpus=corpus,
                            threads=threads,
                            round=rd,
                            variant=arm,
                            position=rd % 2 if arm == "base" else 1 - rd % 2,
                            termination="success",
                            wall=1.0 * (jitter if arm == "head" else 1),
                            rss_kb=rss,
                            out=128,
                            hash="abcd",
                        )
                    )

    def scaled(self, pred, field, factor):
        for row in self.rows:
            if row["variant"] == "head" and pred(row):
                row[field] *= factor

    def verdict(self):
        return seg.score(self.rows, self.refs)["verdict"]

    def test_memory_gain_passes(self):
        self.assertEqual(self.verdict(), "PASS")

    def test_no_memory_gain_stops(self):
        self.scaled(lambda r: r["corpus"] == "text", "rss_kb", 0.91 / 0.84)
        self.assertEqual(self.verdict(), "STOP")

    def test_gain_at_one_registered_count_suffices(self):
        self.scaled(lambda r: r["corpus"] == "text" and r["threads"] != 8, "rss_kb", 1 / 0.84)
        self.assertEqual(self.verdict(), "PASS")

    def test_gain_only_at_unregistered_counts_stops(self):
        self.scaled(lambda r: r["corpus"] == "text" and r["threads"] in (1, 8), "rss_kb", 1 / 0.84)
        self.assertEqual(self.verdict(), "STOP")

    def test_noisy_gain_interval_must_clear(self):
        for row in self.rows:
            if row["variant"] == "head" and row["corpus"] == "text":
                row["rss_kb"] = 86.0 if row["round"] % 2 else 95.0
        self.assertEqual(self.verdict(), "STOP")

    def test_primary_wall_loss_stops(self):
        for corpus in seg.PRIMARY:
            with self.subTest(corpus=corpus):
                self.setUp()
                self.scaled(lambda r: r["corpus"] == corpus and r["threads"] == 4, "wall", 1.02)
                self.assertEqual(self.verdict(), "STOP")

    def test_secondary_wall_bound(self):
        self.scaled(lambda r: r["corpus"] == "random" and r["threads"] == 8, "wall", 1.045)
        self.assertEqual(self.verdict(), "PASS")
        self.scaled(lambda r: r["corpus"] == "random" and r["threads"] == 8, "wall", 1.02)
        self.assertEqual(self.verdict(), "STOP")

    def test_memory_growth_stops(self):
        self.scaled(lambda r: r["corpus"] == "runs" and r["threads"] == 1, "rss_kb", 1.11)
        self.assertEqual(self.verdict(), "STOP")

    def test_invalid_runs(self):
        cases = {
            "missing": lambda rows: rows.pop(),
            "duplicate": lambda rows: rows.append(dict(rows[0])),
            "order": lambda rows: rows[0].update(position=1 - rows[0]["position"]),
            "bytes": lambda rows: rows[0].update(hash="ffff"),
            "termination": lambda rows: rows[0].update(termination="signal"),
            "cell": lambda rows: rows[0].update(threads=6),
        }
        for name, damage in cases.items():
            with self.subTest(name=name):
                self.setUp()
                damage(self.rows)
                with self.assertRaises(InvalidRun):
                    seg.score(self.rows, self.refs)


class GuardTests(unittest.TestCase):
    def test_inputs(self):
        seg.check_inputs("src/bwt.rs\nsrc/coop.rs\n")
        for bad in ("", "src/bwt.rs\nsrc/open.rs", "Cargo.toml"):
            with self.subTest(bad=bad), self.assertRaises(InvalidRun):
                seg.check_inputs(bad)

    def test_allocator(self):
        self.assertIn("glibc", seg.check_allocator_env({}))
        for env in ({"GLIBC_TUNABLES": "glibc.malloc.mmap_threshold=1"}, {"MALLOC_ARENA_MAX": "1"}):
            with self.subTest(env=env), self.assertRaises(InvalidRun):
                seg.check_allocator_env(env)

    def test_registered_cells(self):
        self.assertEqual(len(seg.CELLS), 18)
        self.assertEqual(seg.ROUNDS, 16)
        self.assertEqual(len(seg.BASE), 40)


if __name__ == "__main__":
    unittest.main()
