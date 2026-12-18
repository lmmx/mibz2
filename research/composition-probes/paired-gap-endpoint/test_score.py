"""Guard tests on constructed rows only."""

import random
import unittest

from gap_score import ARMS, analyse, decide, runner, study


def rows(i):
    """Synthesize a strict win with perfect paired controls."""
    data = []
    t = (2, 10)[i]
    for r in range(24):
        order = list(ARMS[i])
        random.Random((15122026 + i) * 1000 + r).shuffle(order)
        for j, name in enumerate(order):
            speed = 1 if "stock" in name else 0.92
            row = dict(
                round=r,
                order=j,
                position=r * 2 + j,
                arm=name,
                observed=name,
                termination="success",
                requested_threads=t,
                workers=t - 1,
                window=4 * (t - 1),
                out=209700196 * (1, 4)[i],
                loans=431 * (1, 4)[i],
                hash=study.INPUTS[("vm", "i9")[i]][3],
                wall=0.25 * speed,
                maxrss_kib=20000,
                child_peak_kib=19000,
                user_s=0.15,
                sys_s=0.04,
                perf={
                    "scope": "timed-pass",
                    "events": {
                        k: {"enabled_pct": 100, "value": 500} for k in runner.PERF_EVENTS.split(",")
                    },
                },
            )
            if not i:
                row["counters"] = [
                    int(60_000_000 * speed),
                    233,
                    233,
                    755021,
                    209697662,
                    1802974,
                    2668970,
                    26567581,
                ]
            data.append(row)
    return data


class TestScore(unittest.TestCase):
    """Every incomplete or misidentified grid must fail before scoring."""

    def test_ok(self):
        """Distinguish local wins, transfer and loss."""
        loc, paid = (analyse(rows(i), i, True) for i in (0, 1))
        self.assertTrue(decide(loc, paid).startswith("ADVANCE"))
        paid["wall"]["interval"] = [0.91, 0.98, 1.01]
        self.assertTrue(decide(loc, paid).startswith("LOCAL"))
        paid["wall"]["interval"] = [1.01, 1.02, 1.03]
        self.assertTrue(decide(loc, paid).startswith("STOP"))
        paid["wall"]["interval"] = [0.91, 0.95, 0.99]
        loc["endpoint"]["interval"] = [0.98, 1.0, 1.02]
        self.assertTrue(decide(loc, paid).startswith("UNRESOLVED"))

    def test_incomplete(self):
        """A recovered worker or missing pair invalidates even an exact output."""
        sample = rows(0)
        with self.assertRaises(ValueError):
            analyse(sample[:-1], 0, True)
        sample[0]["counters"][2] -= 1
        with self.assertRaises(ValueError):
            analyse(sample, 0, True)

    def test_labels(self):
        """Reject a changed input, arm or ordering."""
        for key, value in [
            ("observed", "bad"),
            ("order", -1),
            ("hash", "bad"),
            ("workers", 1),
            ("loans", 431),
        ]:
            sample = rows(1)
            sample[3][key] = value
            with self.assertRaises(ValueError):
                analyse(sample, 1, True)

    def test_telemetry(self):
        """A bad measurement is never silently dropped."""
        sample = rows(0)
        sample[0]["perf"]["events"]["cycles"]["enabled_pct"] = 94
        with self.assertRaises(ValueError):
            analyse(sample, 0, True)
        sample = rows(1)
        for a in sample:
            if "stock" in a["arm"] and a["round"] >= 12:
                a["wall"] *= 2
        with self.assertRaises(ValueError):
            analyse(sample, 1, True)


if __name__ == "__main__":
    unittest.main()
