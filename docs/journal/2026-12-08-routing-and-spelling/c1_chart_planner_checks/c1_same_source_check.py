"""Allow one physical copy to combine guarantees with the same source displacement."""

from collections import defaultdict
from pathlib import Path
from argparse import ArgumentParser

from c1_certificate_sweep import chart_lists, base_spans, native, rle1, replay, sweep


def fused_lists(base, charts):
    # The three sorted streams have multiplicity at most three. Reuse a slot
    # in the output streams after the final displacement unions are formed.
    inp = [base, *charts]
    cursor = [0] * len(inp)
    latest = {}
    joined = []
    while True:
        sources = [
            (group[cursor[i]][0], i) for i, group in enumerate(inp) if cursor[i] < len(group)
        ]
        if not sources:
            break
        _, i = min(sources)
        a, b, d = inp[i][cursor[i]]
        cursor[i] += 1
        latest = {shift: idx for shift, idx in latest.items() if joined[idx][1] >= a}
        # Separate arena stretches have already been coalesced in base_spans;
        # they may have distinct physical arena addresses, even when touching.
        if d is not None and d in latest and a <= joined[latest[d]][1]:
            j = latest[d]
            aa, bb, _ = joined[j]
            joined[j] = (aa, max(bb, b), d)
        else:
            if d is not None:
                latest[d] = len(joined)
            joined.append((a, b, d))
    layers = [[] for _ in inp]
    for rec in joined:
        for layer in layers:
            if not layer or layer[-1][1] <= rec[0]:
                layer.append(rec)
                break
        else:
            raise AssertionError("union increased overlap depth")
    return layers


def brute(t, base, charts):
    n = len(t)
    out = [0] + [n + 1] * n
    terms = defaultdict(set)
    for group in (base, *charts):
        for a, b, d in group:
            if d is None:
                for x in range(a, b):
                    terms[x].add(("arena", a, b))
            else:
                for x in range(a, b):
                    terms[x].add(d)
    for p in range(n):
        common = terms[p].copy()
        for j in range(p + 1, n + 1):
            common.intersection_update(terms[j - 1])
            if not common:
                break
            if any(isinstance(d, tuple) or j - p <= d for d in common):
                out[j] = min(out[j], 1 + out[p])
    return out[n]


def check():
    from random import Random

    rng = Random(33294)
    for _ in range(1000):
        n = rng.randint(10, 50)
        t = b"a" * n
        groups = []
        for k in range(3):
            g = []
            a = 0
            while a < n:
                b = min(n, a + rng.randint(1, 6))
                if k == 0 or (a and rng.randrange(2)):
                    g.append(
                        (
                            a,
                            b,
                            None if (not a or (k == 0 and rng.randrange(2))) else rng.randint(1, a),
                        )
                    )
                a = b
            groups.append(g)
        merged = fused_lists(groups[0], groups[1:])
        prog = sweep(n, merged[0], merged[1:])
        assert len(prog) == brute(t, groups[0], groups[1:])
        replay(t, prog)
    print("1000 independent displacement-union optimum checks")


if __name__ == "__main__":
    ap = ArgumentParser(description=__doc__)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("paths", nargs="*")
    args = ap.parse_args()
    if args.check:
        check()
    for path in args.paths:
        t = rle1(Path(path).read_bytes()[:200000])
        ev = native(t)
        charts = chart_lists(t)
        for packed in (False, True):
            base = base_spans(ev, packed)
            layers = fused_lists(base, charts)
            plan = sweep(len(t), layers[0], layers[1:])
            replay(t, plan)
            print(
                path,
                "packed",
                packed,
                "before/after cross-provenance fusion",
                len(sweep(len(t), base, charts)),
                len(plan),
            )
