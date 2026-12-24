"""Compare independent lower charges to every retained clock, per block."""
from collections import Counter, defaultdict
import sys

from weights import rows


def score(name):
    by_key = {}
    for f in rows("forced-" + name):
        k = (f["id"], f["cap"])
        assert k not in by_key
        by_key[k] = f
    assert len(by_key) == 5 * {"train": 117, "held": 116, "distinct": 256}[name]
    fixed = set()
    totals = defaultdict(Counter)
    for observed in rows("l-" + name):
        key = observed["id"], observed["cap"]
        f = by_key[key]
        assert (f["n"], f["r"]) == (observed["n"], observed["r"])
        for price in ("fast", "serial"):
            cut = f["cut_" + price]
            near = f["near_" + price]
            assert max(near, cut) <= 10 * observed[price], (observed, f)
            tariff = 1330 if price == "fast" else 4450
            without_seeds = observed[price] - tariff * observed["forward"]
            assert cut <= 10 * without_seeds
            prev = 10 * observed["any_" + price]
            f["best_" + price] = max(cut, near, prev)
        if observed["rule"] == 0:
            assert key not in fixed
            fixed.add(key)
            totals[f["cap"]].update(f)
    assert len(fixed) == len(by_key)
    print(name, "H cut_fast near_fast best_fast cut_serial near_serial best_serial")
    for cap, total in sorted(totals.items()):
        print(cap, *(f"{total[k + '_' + price] / total['n'] / 10000:.6f}"
                     for price in ("fast", "serial") for k in ("cut", "near", "best")))


if __name__ == "__main__":
    for split in sys.argv[1:]:
        score(split)
