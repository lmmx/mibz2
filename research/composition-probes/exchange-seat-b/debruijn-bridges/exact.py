"""Full public-class minimax for the first de Bruijn cycle at four usable lengths."""
from collections import Counter
from pathlib import Path
import sys

from check import column, first_cycle, records_for

probe_root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(probe_root / "exchange-seat-a/excess-growth"))
from gen import columns, decide, excess


def minimax(first, pool, q, upper):
    low = 0
    while low < upper:
        mid = (low + upper) // 2
        if decide(first, pool, q, mid):
            upper = mid
        else:
            low = mid + 1
    assert decide(first, pool, q, low)
    return low


if __name__ == "__main__":
    for order in range(2, 6):
        last = column(first_cycle(order), order)
        k, _, _ = records_for(last)
        n = len(last)
        base = sum(k) - max(k)
        pools = columns(n, k)
        counts = Counter(excess(f, pool, q, k) for f, pool in pools.items() for q in range(n))
        first = "".join(sorted(last))
        actual = pools[first]
        assert any(candidate == last for candidate, _ in actual)
        upper = sum(k) - min(k)
        print("order", order, "k", k, "public classes by positive-part excess", dict(sorted(counts.items())),
              "all columns", sum(map(len, pools.values())), "matched-histogram columns", len(actual),
              "two-cheapest budget", base, "matched minimax at q=0,c",
              minimax(first, actual, 0, upper), minimax(first, actual, n - 1, upper), flush=True)
