"""Exercise the four-way rule without treating any local timing as evidence."""

import json
import tempfile
import unittest
from pathlib import Path

import physical as p


def fixture(arm):
    binary, rnd, cell = arm
    tour = cell[0] == "T"
    return dict(
        round=rnd,
        binary=binary,
        mode=cell[0],
        route=cell[1:],
        window=int(cell[1:]),
        workers=8,
        lazy="true",
        calls=932,
        tours=932 if tour else 0,
        visits=106270324 if tour else 0,
        capacity=int(tour),
        before=42,
        hwm=123,
        ticks=123 if tour else 135,
        bytes=838800784,
        blocks=1724,
        fold=2207528678264994632,
        ms={"T8": 190, "C8": 200, "C32": 160, "T32": 158}[cell],
    )


class TestReader(unittest.TestCase):
    def test_balance(self):
        arms = list(p.plan())
        self.assertEqual(len(arms), 72)
        for n in range(8, 72, 16):
            for j in range(4):
                self.assertEqual({a[2] for a in arms[n + j : n + 16 : 4]}, set(p.CELLS))

    def test_routes(self):
        arm = ("ledger", 13, "T8")
        for key in (
            "window",
            "fold",
            "workers",
            "tours",
            "capacity",
            "visits",
            "binary",
            "mode",
            "route",
        ):
            with self.assertRaises(ValueError):
                p.validate(dict(fixture(arm), **{key: 0}), arm)

    def test_offline(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)
            h = dict(
                smoke=False,
                dirty="",
                model="i9-10900K",
                vendor="GenuineIntel",
                rust="rustc 1.99.1 test",
                cpus=list(range(20)),
                input=p.old.INPUT,
                raw=p.old.RAW,
                pin="a" * 40,
                tick_hz=100,
                paired="a" * 64,
                stock="b" * 64,
                paid="c" * 64,
                ledger="d" * 64,
            )
            (path / "commit.txt").write_text(h["pin"])
            (path / "host.json").write_text(json.dumps(h))

            def write(rows):
                (path / "rows.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))

            rows = [fixture(arm) for arm in p.plan()]
            write(rows)
            result = json.loads(p.score(path))
            self.assertEqual(result["exposure"], "supported")
            self.assertTrue(result["transport"])
            self.assertEqual(result["credit_mediation"], "withheld")
            for row in rows:
                if row["route"] == "8" and row["mode"] == "T":
                    row["ms"] = 198
            write(rows)
            self.assertEqual(json.loads(p.score(path))["exposure"], "unsupported")
            for invalid in (rows[:-1], rows[::-1], rows + rows[:1]):
                write(invalid)
                with self.assertRaises(ValueError):
                    p.score(path)
            write(rows)
            (path / "commit.txt").write_text("f" * 40)
            with self.assertRaises(ValueError):
                p.score(path)


if __name__ == "__main__":
    unittest.main()
