import unittest

import physical as m


def grid():
    host = {
        "smoke": False,
        "model": m.MODEL,
        "vendor": "GenuineIntel",
        "cpus": list(range(20)),
        "rust": "rustc 1.99.1 (test)",
        "dirty": "",
        "input": m.INPUT,
        "raw": m.RAW,
    }
    rows = [
        {
            "round": r,
            "arm": a,
            "ns": 30_000_000 if a == "P" else 60_000_000,
            "wait": 1,
            "groups": 933 if a in "GPFS" else 1724,
            "bytes": m.N,
            "fold": m.FOLD,
            "loans": 10,
            "temp": 0 if a in "CPFS" else 9,
            "before": 40,
        }
        for r in range(1, 13)
        for a in m.schedule(r)
    ]
    return host, rows


class Trial(unittest.TestCase):
    def test_sign(self):
        h, rows = grid()
        outcome = m.score(h, rows)
        self.assertIn("lower destination at 40 ms True", outcome)
        self.assertIn("lower destination at 30 ms False", outcome)
        self.assertIn("IP/GC 0.50000 [0.50000, 0.50000]", outcome)
        for x in rows:
            if x["arm"] == "P" and x["round"] <= 3:
                x["ns"] = 51_000_000
        self.assertIn("material opportunity False", m.score(h, rows))

    def test_grid(self):
        h, rows = grid()
        for bad in (rows[1:], rows[::-1], rows + rows[:1], rows[:-1] + rows[:1]):
            with self.assertRaises(ValueError):
                m.score(h, bad)

    def test_checks(self):
        for name, invalid in (
            ("ns", 0),
            ("wait", -1),
            ("groups", 1),
            ("bytes", 1),
            ("fold", 1),
            ("before", None),
            ("loans", 0),
            ("temp", -1),
        ):
            h, rows = grid()
            rows[0][name] = invalid
            with self.assertRaises(ValueError):
                m.score(h, rows)
        h, rows = grid()
        for x in rows:
            if x["arm"] == "P":
                x["before"] += 6
        with self.assertRaises(ValueError):
            m.score(h, rows)

    def test_host(self):
        for name, invalid in (
            ("model", "Xeon"),
            ("dirty", "changed"),
            ("cpus", []),
            ("smoke", True),
            ("rust", "rustc 1.98.1"),
        ):
            h, rows = grid()
            h[name] = invalid
            with self.assertRaises(ValueError):
                m.score(h, rows)

    def test_counter(self):
        data = "2,MiB,uncore_imc/data_reads/,1000,100.00\n1,,uncore_imc/data_writes/,1000,100.00"
        self.assertEqual(m.parse_imc(data), 2**21 + 64)
        for x in (
            data.splitlines()[0],
            data.replace("100.00", "99.50"),
            data.replace("MiB", "other"),
            data.replace("2,", "nan,"),
            data + "\n" + data,
        ):
            with self.assertRaises(ValueError):
                m.parse_imc(x)
        with self.assertRaises(ValueError):
            m.counter_score([])


if __name__ == "__main__":
    unittest.main()
