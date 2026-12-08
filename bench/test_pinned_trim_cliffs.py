"""The pre-data adoption decision on synthetic complete and invalid runs."""

import unittest

import pinned_trim_cliffs as trim


class ScoreTests(unittest.TestCase):
    def setUp(self):
        self.refs = {name: {"out": 128, "hash": "abcd"} for name in ("wikidata", *trim.GUARDS)}
        self.rows = []
        for corpus, affinity, threads in trim.CELLS:
            for rd in range(trim.ROUNDS):
                for arm in ("base", "head"):
                    changed = corpus == "wikidata" and affinity == "pinned" and arm == "head"
                    row = dict(
                        corpus=corpus,
                        affinity=affinity,
                        threads=threads,
                        round=rd,
                        variant=arm,
                        position=rd % 2 if arm == "base" else 1 - rd % 2,
                        termination="success",
                        wall=0.70 if changed and threads == 7 else 1.0,
                        rss_kb=40 if changed and threads in (7, 9) else 100,
                        out=128,
                        hash="abcd",
                    )
                    self.rows.append(row)

    def verdict(self):
        return trim.score(self.rows, self.refs)["verdict"]

    def test_complete_and_unchanged_null(self):
        for row in self.rows:
            if row["affinity"] == "unpinned" and row["variant"] == "head":
                row["rss_kb"] *= 2
        self.assertEqual(self.verdict(), "PASS")

    def test_guard_loss(self):
        for row in self.rows:
            if row["corpus"] == "records" and row["variant"] == "head" and row["threads"] == 9:
                row["wall"] *= 1.04
        self.assertEqual(self.verdict(), "STOP")

    def test_primary_monotonicity(self):
        for row in self.rows:
            if row["threads"] == 6 and row["variant"] == "head":
                row["wall"] = 0.65
        self.assertEqual(self.verdict(), "STOP")

    def test_both_primary_thresholds(self):
        for threads, metric, failing in [
            (7, "rss_kb", 46),
            (7, "wall", 0.76),
            (9, "rss_kb", 93),
            (9, "wall", 1.03),
        ]:
            with self.subTest(threads=threads, metric=metric):
                rows = [dict(r) for r in self.rows]
                for r in rows:
                    if (r["corpus"], r["affinity"], r["threads"], r["variant"]) == (
                        "wikidata",
                        "pinned",
                        threads,
                        "head",
                    ):
                        r[metric] = failing
                self.assertEqual(trim.score(rows, self.refs)["verdict"], "STOP")

    def test_invalid_observations(self):
        for change in [
            {"position": 1},
            {"hash": "wrong"},
            {"termination": "exit 1"},
            {"out": 127},
            {"rss_kb": -1},
            {"wall": float("nan")},
        ]:
            with self.subTest(change=change), self.assertRaises(trim.InvalidRun):
                trim.score([dict(self.rows[0], **change), *self.rows[1:]], self.refs)
        for rows in [self.rows[:-1], self.rows + [self.rows[-1]]]:
            with self.assertRaises(trim.InvalidRun):
                trim.score(rows, self.refs)


if __name__ == "__main__":
    unittest.main()
