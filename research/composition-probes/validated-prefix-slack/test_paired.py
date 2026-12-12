"""Small exact tests independent of any workstation run."""

import itertools
import json
import random
import tempfile
import unittest
from fractions import Fraction
from pathlib import Path

from paired import MS, TOUR, Graph, Job, Trace, graph, paired, rank_weights, tour


def toy(span):
    """The first publish is early at its reader and binding on the same worker."""
    p = 1 + span
    return Trace(
        [
            Job(0, 0, 0, 1, None, 1, p, p, 15, 15, post=span),
            Job(1, 1, 0, 2, 0, p, p + 20, p + 20, 15, p + 20),
        ],
        p + 20,
        p + 20,
    )


def partition(lines, rank):
    """Exact rational reference, sorting all inputs between every crossing."""
    cuts = {Fraction(0), Fraction(1)}
    for (x, y), (u, v) in itertools.combinations([*lines, (0, 0)], 2):
        if (x - u) * (y - v) < 0:
            cuts.add(Fraction(y - v, y - v - x + u))
    ordered = sorted(cuts)
    result = [Fraction(0)] * len(lines)
    if rank > len(lines):
        return result
    for a, b in itertools.pairwise(ordered):
        values = [y + (x - y) * (a + b) / 2 for x, y in lines]
        r = sorted(values)[-rank]
        if r > 0:
            for i, v in enumerate(values):
                if v == r:
                    result[i] += (b - a) / values.count(r)
    return result


class Account(unittest.TestCase):
    """Check the reduction, including path changes and refusal conditions."""

    def test_reuse(self):
        """Transmit a hidden publication solely through its next worker job."""
        r = paired(toy(10), toy(5))
        self.assertEqual(r["early_with_reuse"], 1)
        self.assertEqual(r["endpoint_ms"], 5 / MS)
        self.assertEqual(r["routes"]["caller"]["post_ms"], 0)
        self.assertEqual(r["routes"]["reuse"]["post_ms"], 5 / MS)
        self.assertEqual(r["bands"]["post"]["width_ms"], 0)

    def test_slot_credit(self):
        """Release a later issue even when the next worker is independent."""
        x, y = toy(10), toy(5)
        for z in (x, y):
            a, b = z.jobs
            a.request = 1
            a.taken = a.publish
            b.prev = None
            b.slot, b.issue = a.taken, a.taken + 1
            b.request, b.start = a.taken, b.issue
            z.endpoint = z.final_request = b.end = b.publish = b.taken = b.start + 20
        result = graph(x, y, window=1).account()
        self.assertEqual(result["routes"]["caller"]["post_ms"], 5 / MS)
        self.assertEqual(result["routes"]["reuse"]["post_ms"], 0)
        self.assertEqual(result["endpoint_ms"], 5 / MS)

    def test_join(self):
        """Check every combination of four small integer clocks."""
        for a, b, c, d in itertools.product(range(4), repeat=4):
            g = Graph()
            p = g.move(0, a, b, scan=(a, b))
            q = g.move(0, c, d, other=(c, d))
            v = g.nodes[g.join(p, q)]
            self.assertEqual(v.delta, max(a, c) - max(b, d))
            self.assertAlmostEqual(sum(w * g.nodes[i].delta for i, w in v.parents), v.delta)
            if a == c and b == d:
                self.assertEqual(v.parents[0][1], 0.5)

    def test_switch_extrema(self):
        """Enumerate all choices on a graph with a shared ancestor."""
        g = Graph()
        x, y, z = [g.move(0, a, b, scan=(a, b)) for a, b in [(4, 13), (6, 5), (15, 2)]]
        first = g.free(x, y)
        second = g.free(first, z)
        g.join(g.free(y, first), second)
        values = []
        for choices in itertools.product((0, 1), repeat=3):
            it = iter(choices)
            val = []
            for v in g.nodes:
                if v.switch:
                    val.append(val[v.parents[next(it)][0]])
                else:
                    val.append(v.local.get("scan", 0) + sum(val[i] * w for i, w in v.parents))
            values.append(val[-1])
        self.assertEqual(g.bounds(("scan",)), (min(values), max(values)))
        self.assertLess(min(values), max(values))
        with self.assertRaises(ValueError):
            g.bounds(("assignment",))

    def test_invalid(self):
        """Reject anticipatory clocks, cycles and different target populations."""
        for attr, bad in (
            ("start", 0),
            ("slot", 2),
            ("prev", 0),
            ("request", 24),
            ("fold", 42),
            ("post", None),
            ("post", 12),
            ("inp", 2),
            ("publish", 10),
        ):
            a = toy(10)
            setattr(a.jobs[0], attr, bad)
            with self.subTest(attr=attr), self.assertRaises(ValueError):
                graph(a, toy(5))
        with self.assertRaises(ValueError):
            graph(toy(10), toy(5), window=1)

    def test_rank(self):
        """Compare interval sweeps with exact rational partitions, including ties."""
        cases = itertools.product(list(itertools.product(range(-1, 2), repeat=2)), repeat=3)
        rng = random.Random(672)
        samples = [
            [tuple(rng.randrange(-100, 100) for _ in range(2)) for _ in range(6)]
            for _ in range(100)
        ]
        for lines in itertools.chain(cases, samples):
            for rank in range(1, len(lines) + 2):
                actual = rank_weights(lines, rank)
                expected = partition(lines, rank)
                for a, b in zip(actual, expected, strict=True):
                    self.assertAlmostEqual(a, float(b), places=12)

    def test_gate_order(self):
        """An idle worker alone cannot receive the third FIFO job immediately."""
        tr = Trace(
            [
                Job(0, 0, 0, 1, None, 1, 10, 10, 1, 10, received=1),
                Job(1, 1, 0, 2, 0, 10, 40, 40, 10, 40, received=10),
                Job(2, 2, 0, 3, None, 100, 110, 110, 40, 110, received=100),
            ],
            110,
            110,
        )
        for capacity in (None, 2):
            self.assertEqual(graph(tr, tr, capacity=capacity).account()["endpoint_ms"], 0)
        tr.jobs[2].received = 5
        graph(tr, tr)
        with self.assertRaisesRegex(ValueError, "receipt order"):
            graph(tr, tr, capacity=2)

    def test_frozen_gate(self):
        """Withhold secondary readings when the primary diagnostic fails."""
        with tempfile.TemporaryDirectory() as d:
            out = Path(d)
            (out / "commit.txt").write_text(TOUR)
            ratios = dict.fromkeys(("LC", "LT", "RC", "RT"), 1.0)
            score = dict(trace_ratio=ratios, diagnostic_flags={})
            for bad in (
                dict(trace_withheld="bad"),
                dict(trace_ratio={**ratios, "RT": 1.11}),
                dict(trace_ratio={"LC": 1.0}),
            ):
                (out / "outcome.txt").write_text(json.dumps({**score, **bad}))
                with self.assertRaisesRegex(ValueError, "trace gate"):
                    tour(out)


if __name__ == "__main__":
    unittest.main()
