"""Synthetic guardrails. No measurements or hardware assumptions."""

import json
import tempfile
import unittest
from pathlib import Path
from collections import Counter
from unittest.mock import patch

import physical as p
import timeline


class Test(unittest.TestCase):
    """Block malformed observations and test within-round arithmetic."""

    def test_design(self):
        """Every cell occurs once per position and every neighbour once."""
        plan = list(p.schedule())
        self.assertEqual(len(plan), 64)
        for j in range(0, 64, 16):
            rows = [[c for _, c in plan[k : k + 4]] for k in range(j, j + 16, 4)]
            for row in rows + list(zip(*rows, strict=True)):
                self.assertCountEqual(row, p.CELLS)
            self.assertEqual(len(Counter((x, y) for row in rows for x, y in zip(row, row[1:]))), 12)

    def test_waits(self):
        """An unavailable job, a pending job and the final drain are distinct."""
        with patch.object(timeline, "N", 2):
            events = [
                (2, "JobRecv"),
                (4, "Issued"),
                (6, "JobGot"),
                (10, "JobRecv"),
                (13, "Issued"),
                (16, "JobGot"),
                (18, "JobRecv"),
                (19, "ThreadEnd"),
            ]
            self.assertEqual(timeline.waits(events), dict(empty=5, pending=5, drain=1))

    def test_score(self):
        """Primary interaction uses paired savings. A missing trace cannot vote."""
        with tempfile.TemporaryDirectory() as d:
            out = Path(d)
            pin = "a" * 40
            h = dict(
                model="i9-10900K",
                vendor="GenuineIntel",
                cpus=list(range(20)),
                rust="rustc 1.99.1 (fixture)",
                hz=100,
                dirty="",
                smoke=False,
                pin=pin,
                binary="1" * 64,
                input=p.paid.INPUT,
                raw=p.paid.RAW,
            )
            (out / "commit.txt").write_text(pin)
            (out / "host.json").write_text(json.dumps(h))
            rows = []
            for r, c in [(0, x) for x in p.CELLS] + list(p.schedule()):
                t = c.endswith("T")
                rows.append(
                    dict(
                        round=r,
                        cell=c,
                        temp=48,
                        ns=dict(LC=160, LT=158, RC=142, RT=130)[c] * 10**6,
                        ticks=130 - 12 * t,
                        hwm=100,
                        calls=932,
                        tours=932 * t,
                        visits=106270324 * t,
                        capacity=int(t),
                        distinct=431,
                        store=50086174,
                    )
                )

            def scored(data):
                (out / "rows.jsonl").write_text("".join(json.dumps(x) + "\n" for x in data))
                return json.loads(p.score(out))

            result = scored(rows)
            self.assertEqual(result["gain_ms"], [10] * 3)
            self.assertEqual(result["interaction"], "material")
            self.assertTrue(result["mismatch_reproduced"])
            self.assertIn("trace_withheld", result)
            self.assertEqual(result["GB_per_pass"], "unavailable")
            for bad in [rows[:-1], rows[:1] * 2 + rows[2:], rows[::-1]]:
                with self.assertRaises(ValueError):
                    scored(bad)
            for k, v in (("visits", 0), ("temp", None), ("ticks", 0), ("calls", 930)):
                with self.assertRaises(ValueError):
                    scored(rows[:1] + [dict(rows[1], **{k: v})] + rows[2:])
            for x in rows:
                if x["cell"] == "RT":
                    x["ns"] = 141000000
            self.assertEqual(scored(rows)["interaction"], "unsupported")
            (out / "commit.txt").write_text("b" * 40)
            with self.assertRaises(ValueError):
                scored(rows)

    def test_traffic(self):
        """Reject partial panels and multiplexed counters."""

        def counts(v):
            return dict(
                seconds=1, perf="".join(f"{v},MiB,{e},100,100.00\n" for e in p.islands.EVENTS)
            )

        rows = [
            dict(round=r, cell=c, idle=counts(1), busy=counts(7))
            for r, c in list(p.schedule())[:12]
        ]
        self.assertAlmostEqual(p.traffic(rows)["LC"][0], 2 * 2**20 / 1e9)
        with self.assertRaises(ValueError):
            p.traffic(rows[:-1])
        rows[0]["busy"]["perf"] = rows[0]["busy"]["perf"].replace("100.00", "75.00")
        with self.assertRaises(ValueError):
            p.traffic(rows)


if __name__ == "__main__":
    unittest.main()
