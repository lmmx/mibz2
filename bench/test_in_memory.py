"""bench/in_memory.py's release-run record: ab's four in-memory arms paired by round.

python3 bench/test_in_memory.py
"""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import in_memory  # noqa: E402

ARMS = {"mibz2-inmem": 0.90, "mibz2-inmem-lent": 0.85, "mibz2-mem": 1.0, "mibz2-mem-lent": 0.99}
NOISE = [0.01, -0.01, 0.02, -0.02, 0.0, 0.015]


def rows(hash_of=lambda arm: "h", spans=True):
    out = []
    for r, n in enumerate(NOISE):
        for arm, f in ARMS.items():
            row = {
                "round": r,
                "corpus": "wikidata",
                "threads": 10,
                "arm": arm,
                "out": 200_000_000,
                "wall": 0.2 * f * (1 + n) + 0.01,
                "cpu": 1.0 * f,
                "rss_kb": 100_000,
                "hash": hash_of(arm),
                "err": "",
            }
            if spans:
                row["read_s"], row["last_byte_s"] = 0.01, 0.01 + 0.04 * f * (1 + n)
            out.append(row)
    return out


class Record(unittest.TestCase):
    def test_cells_are_spans_paired_by_round(self):
        (c,) = in_memory.record_runs(rows(), {"wikidata": "wikidata"})
        self.assertEqual((c["corpus"], c["threads"], c["bytes"]), ("wikidata", 10, 200_000_000))
        # 200 MB over the in-memory span (last_byte_s - read_s), not over wall
        self.assertAlmostEqual(c["mbps"]["mem"], 200 / 0.04, delta=60)
        self.assertAlmostEqual(c["change"]["lent"][0], (0.85 / 0.99 - 1) * 100, places=1)
        self.assertAlmostEqual(c["change"]["read"][0], -10.0, places=1)
        self.assertEqual(c["cpu_ratio"]["read"], 0.9)

    def test_outputs_must_agree(self):
        with self.assertRaises(SystemExit):
            in_memory.record_runs(rows(hash_of=lambda arm: arm), {})

    def test_a_row_without_its_span_is_refused(self):
        with self.assertRaises(SystemExit):
            in_memory.record_runs(rows(spans=False), {})


if __name__ == "__main__":
    unittest.main()
