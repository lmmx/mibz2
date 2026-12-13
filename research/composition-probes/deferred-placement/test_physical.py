"""Adversarial checks of the complete-grid reducer without workstation timings."""

from itertools import permutations
from unittest import TestCase

import physical as x


def _fixture():
    host = dict(
        model=x.old.MODEL,
        vendor="GenuineIntel",
        cpus=list(range(20)),
        rust="rustc 1.99.1 (test)",
        input=x.old.INPUT,
        raw=x.old.RAW,
        smoke=False,
        dirty="",
    )
    rows = [
        dict(
            arm=a,
            round=i,
            ns=(100 + 9 * (a == "R") + 3 * (a == "J")) * 10**6,
            wait=32,
            read=1024,
            credit=300,
            work=1000,
            verify=590,
            bytes=x.old.N,
            fold=x.old.FOLD,
            ends=48,
            out=1,
            offsets=1,
            scratch=int(a in "TGJ"),
            cpu=10**8,
            before=50,
        )
        for i, order in enumerate(x.schedule(), 1)
        for a in order
    ]
    return host, rows


class TestGrid(TestCase):
    """Test what would and would not be eligible for a score."""

    def test_balance(self):
        """Each position sees each arm, and each ordered pair occurs once."""
        orders = x.schedule()
        self.assertEqual(len(orders), 12)
        self.assertEqual(orders[10], orders[11][::-1])
        for row in orders:
            self.assertCountEqual(row, x.ARMS)
        for col in zip(*orders[:10], strict=True):
            self.assertCountEqual(col, x.ARMS)
        pairs = [ab for r in orders[:10] for ab in zip(r, r[1:])]
        self.assertCountEqual(pairs, permutations(x.ARMS, 2))

    def test_boundary(self):
        """The interaction is computed per round before sorting, with exact thresholds."""
        host, rows = _fixture()
        self.assertEqual(
            x.score(host, rows)[-2:], ["interaction SUPPORTED", "strict reversal True"]
        )
        for row in rows:
            if row["arm"] == "R":
                row["ns"] -= 7_000_000
        self.assertEqual(x.score(host, rows)[-2], "interaction SUPPORTED")
        for row in rows:
            if row["arm"] == "R" and row["round"] < 4:
                row["ns"] -= 5_000_000
        self.assertEqual(
            x.score(host, rows)[-2:], ["interaction UNRESOLVED", "strict reversal False"]
        )
        for row in rows:
            if row["arm"] == "R":
                row["ns"] -= 1
        self.assertEqual(x.score(host, rows)[-2], "interaction BELOW")

    def test_regimes(self):
        """Reject partial tables, host substitution, temperature spread or order swap."""
        host, rows = _fixture()
        for wrong in (rows[:-1], rows[1:] + rows[:1], rows + [rows[0]]):
            with self.assertRaises(ValueError):
                x.score(host, wrong)
        for k, v in (
            ("cpus", list(range(2, 22))),
            ("model", "unverified"),
            ("smoke", True),
            ("input", "a"),
            ("raw", "b"),
            ("dirty", "M"),
            ("rust", "rustc 1.98.1"),
        ):
            with self.assertRaises(ValueError):
                x.score(dict(host, **{k: v}), rows)
        for row in rows:
            if row["arm"] == "K":
                row["before"] = 56
        with self.assertRaises(ValueError):
            x.score(host, rows)

    def test_rows(self):
        """Reject any bad parity, capacity, or time even at the last cell."""
        host, rows = _fixture()
        for k, v in (
            ("fold", 1),
            ("bytes", 0),
            ("ends", 47),
            ("before", None),
            ("wait", 10**12),
            ("ns", 0),
            ("work", 580),
            ("read", 10**10),
            ("credit", -1),
            ("cpu", -1),
            ("offsets", 0),
            ("out", 0),
            ("scratch", 1 - rows[-1]["scratch"]),
        ):
            with self.assertRaises(ValueError):
                x.score(host, rows[:-1] + [dict(rows[-1], **{k: v})])

    def test_counter_panel(self):
        """Require all three paired passes, valid counter units and no multiplexing."""
        _, rows = _fixture()

        def sample(events, seconds, obs):
            return dict(
                seconds=seconds,
                rows=obs,
                perf="".join(f"{events},B,{k},1,100\n" for k in x.old.EVENTS),
            )

        parts = []
        for i, a in x.panel():
            cell = next(r for r in rows if r["arm"] == a)
            parts.append(
                dict(
                    round=i,
                    arm=a,
                    idle=sample(250000000, 0.25, []),
                    busy=sample(2500000000, 1, [cell] * 4),
                )
            )
        self.assertEqual(x.imc(parts), {a: [0.75] * 3 for a in x.PANEL})
        with self.assertRaises(ValueError):
            x.imc(parts[1:])
        parts[1]["idle"]["perf"] = parts[1]["idle"]["perf"].replace(",100\n", ",98.5\n")
        with self.assertRaises(ValueError):
            x.imc(parts)
