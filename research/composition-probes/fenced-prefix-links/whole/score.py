"""Geometric ratios of matched fresh calls and resampled pair intervals."""

from collections import defaultdict
from math import exp, log
from pathlib import Path
from random import Random
from statistics import median
import sys

from cases import SUITE


def bootstrap(xs, n=20_000):
    """Deterministic ordinary paired bootstrap in log space."""
    r = Random(20261224)
    y = sorted(exp(sum(r.choices(xs, k=len(xs))) / len(xs)) for _ in range(n))
    return y[n // 40], y[n - 1 - n // 40]


def score(path):
    """Require all control, mechanism and alignment cells and all raw observations."""
    data = defaultdict(dict)
    for row in path.read_text().splitlines():
        key, name, route, *args = row.split()
        assert key == "time" and name in SUITE and route in ("direct", "public")
        workers, k, j, arm, used, n, ns = map(int, args)
        assert workers == (1 if name == "wikidata" else 4)
        assert 0 <= used <= workers and (route == "direct" or used == 0)
        assert j in (0, 1) and arm in (0, 1) and n > 0 and ns > 0
        assert arm == (list(SUITE).index(name) + int(route == "public") + k + j) % 2
        d = data[name, route]
        assert (k, arm) not in d
        d[k, arm] = (n, ns, used)

    print(
        "build corpus route pairs used stock_ms trial_ms trial/stock low95 high95 min_ratio max_ratio"
    )
    for name in SUITE:
        for route in ("direct", "public"):
            n = 12 if name == "x4" else 6
            d = data[name, route]
            assert len(d) == 2 * (n + 1)
            assert len({v[0] for v in d.values()}) == 1
            reach = sorted({v[2] for v in d.values()})
            if route == "direct" and name in ("wikidata", "x4", "distinct"):
                assert reach == [1 if name == "wikidata" else 4]
            vals = [[d[k, arm][1] for k in range(1, n + 1)] for arm in (0, 1)]
            ratios = [log(b / a) for a, b in zip(*vals, strict=True)]
            point = exp(sum(ratios) / n)
            bounds = bootstrap(ratios)
            print(
                path.stem,
                name,
                route,
                n,
                ",".join(map(str, reach)),
                *(f"{median(xs) / 1e6:.6f}" for xs in vals),
                *(f"{x:.6f}" for x in (point, *bounds, exp(min(ratios)), exp(max(ratios)))),
            )
    return data


def memory(path):
    """Compare high-water marks outside of timing, by corpus."""
    d = defaultdict(list)
    for l in path.read_text().splitlines()[1:]:
        name, i, arm, *rest = l.split()
        w, used, num_bytes, n, hwm, rss, peak = map(int, rest)
        assert w >= used and num_bytes > 0 and n > 0 and peak >= hwm and rss <= hwm
        assert len(d[name, arm]) == int(i)
        d[name, arm].append(hwm)
    print("corpus stock_KiB trial_KiB delta_MiB max_stock_KiB max_trial_KiB")
    for corpus in SUITE:
        a, b = d[corpus, "stock"], d[corpus, "trial"]
        assert len(a) == len(b) == 3
        print(corpus, median(a), median(b), f"{(median(b) - median(a)) / 1024:.3f}", max(a), max(b))


if __name__ == "__main__":
    for filename in sys.argv[1:]:
        p = Path(filename)
        if "memory" in p.stem:
            memory(p)
        else:
            score(p)
