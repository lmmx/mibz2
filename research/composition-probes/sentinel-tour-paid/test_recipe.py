import unittest

import physical as m


def case():
    h = dict(
        smoke=False,
        cpus=list(range(20)),
        rust="rustc 1.99.1 (test)",
        model="Intel Core i9-10900K",
        vendor="GenuineIntel",
        input=m.INPUT,
        raw=m.RAW,
        pin="e" * 40,
        stock="a" * 64,
        paired="b" * 64,
        tick_hz=100,
        dirty="",
    )

    def x(r, route, j, mode):
        w = {"seq": 0, "w3": 3, "d10": 8}[route]
        active = mode == "T"
        return dict(
            round=r,
            route=route,
            mode=mode,
            order=j,
            ms=90.0 if mode == m.PRIMARY else 100.0,
            ticks=92,
            hwm=50000,
            bytes=838800784,
            blocks=1724,
            fold=2207528678264994632,
            workers=w,
            lazy="true" if w else "false",
            window=4 * w,
            calls=0 if mode == "S" else 932,
            tours=932 if active else 0,
            visits=106270324 if active else 0,
            capacity=469824 if active else 0,
            before=49.5,
        )

    return (
        h,
        [x(0, s, i, a) for s in m.ROUTES for i, a in enumerate(m.MODES)],
        [x(*a) for a in m.schedule()],
    )


class Score(unittest.TestCase):
    def test_outcome(self):
        h, v, d = case()
        self.assertIn("continue True", m.score(h, v, d))
        for x in d:
            if x["mode"] == m.PRIMARY and x["round"] <= 3 and x["route"] == "d10":
                x["ms"] = 100.0
        self.assertIn("continue False", m.score(h, v, d))
        for x in d:
            if x["mode"] == m.PRIMARY:
                x.update(hwm=54001, ms=85.0)
        self.assertIn("wall True RSS False continue False", m.score(h, v, d))

    def test_checks(self):
        for field, bad in [
            ("round", -1),
            ("order", 5),
            ("before", 0),
            ("bytes", 0),
            ("ticks", 0),
            ("ms", float("nan")),
            ("visits", 22),
            ("workers", 22),
            ("lazy", "bad"),
            ("hwm", 0),
            ("fold", 0),
            ("calls", 99),
        ]:
            h, v, d = case()
            d[0][field] = bad
            with self.assertRaises(ValueError, msg=field):
                m.score(h, v, d)
        h, v, d = case()
        with self.assertRaises(ValueError):
            m.score(h, v, d[:-1])
        with self.assertRaises(ValueError):
            m.score(h, v[1:], d)
        with self.assertRaises(ValueError):
            m.score(h, v, d[::-1])
        for x in d:
            if x["mode"] == m.PRIMARY:
                x["before"] += 5.1
        with self.assertRaises(ValueError):
            m.score(h, v, d)
        for key, value in [
            ("pin", "q" * 40),
            ("cpus", []),
            ("smoke", True),
            ("stock", "b" * 64),
            ("model", "Xeon"),
            ("rust", "rustc 1.90.0"),
            ("raw", "0" * 64),
            ("input", "0" * 64),
            ("dirty", "M trial"),
        ]:
            h, v, d = case()
            h[key] = value
            with self.assertRaises(ValueError, msg=key):
                m.score(h, v, d)

    def test_balanced(self):
        _, _, d = case()
        for route in m.ROUTES:
            for a in m.MODES:
                for j in range(len(m.MODES)):
                    self.assertEqual(
                        sum(
                            x["route"] == route and x["mode"] == a and x["order"] == j
                            for x in d
                        ),
                        m.ROUNDS // len(m.MODES),
                    )


if __name__ == "__main__":
    unittest.main()
