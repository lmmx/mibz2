"""A free block oracle for stop/go decisions.

No corpus-dependent prices. Nonnegative observations R[i,a] are whole
replacement / simultaneous stock ratios for block i, arm a. With one
machine price for each operation and stock allowances p[i], even a
zero-cost, clairvoyant selector cannot save more than

  sum_i p[i] * max(0, max_a (1 - R[i,a]))

on this table. No independence assumption or cross-build mixing. This
is a deterministic bound on a transfer model, never on actual i9 time.
"""

from math import isclose
from statistics import median
from panel import FIELDS
import cost


def oracle(prices, samples):
    assert all(p >= 0 for p in prices)
    rows = list(zip(prices, *samples, strict=True))
    assert all(min(rs) >= 0 for _, *rs in rows)
    best = [max(0.0, 1 - min(rs)) for _, *rs in rows]
    return sum(r > 0 for r in best), sum(p * r for p, r in zip(prices, best, strict=True))


def traffic(block):
    """Logical traffic units. No throughput model or cache claims here."""
    e = block["B"] + block["U"]
    c = (block["n"] + 15) // 16
    j = block["actions"]
    q = block["cuts"]
    r = block["repairs"]
    assert block["promoted"] == 0  # The ordinary no-spill formula for B
    assert block["multi"] <= q // 2
    assert j - 1 >= q
    g = block["gaps"]
    assert 4 * block["ticks"] <= e
    return {
        "base_events": e,
        "product_paths": block["B"],
        "product_bytes": e,
        "A_chart_slots": c + j,
        "A_lookups": e + r,
        # Every interior cut writes the right field. The second cut
        # additionally writes a ten-bit gap delta into the left field.
        "B_chart_slots": 2 * c + q + block["multi"],
        "B_lookups": 2 * e,
        "B_middle": block["gaps_read"],
        "C_roots": g,
        "C_groups": (g + 15) // 16,
        "C_lane_bytes": e,
        "C_lane_paths": block["B"],
        "C_full_ticks": block["ticks"],
        "C_drain": e - 4 * block["ticks"],
    }


def samples(file, original):
    for line, row in zip(file.read_text().splitlines(), original, strict=True):
        items = list(map(int, line.split()))
        head, ok, times = items[:6], items[6], items[7:]
        assert ok == 1 and head == [row[k] for k in ("index", "n", "m", "H", "B", "U")]
        assert len(times) == 26 and min(times) > 0
        yield median(times[2::2]), median(times[3::2])


def main():
    here = cost.HERE
    fields = FIELDS + ["promoted", "escaped", "gaps_read", "ticks"]
    blocks = [
        dict(zip(fields, map(int, line.split()), strict=True))
        for line in (here / "c/census").read_text().splitlines()
    ]
    check = [x for x in cost.rows(cost.MAP / "results/block-costs.tsv") if int(x["is_open"])]
    for item, ref in zip(blocks, check, strict=True):
        assert all(
            item[k] == int(ref[v])
            for k, v in zip(("H", "steps", "B"), ("strips", "steps", "bands"))
        )
    rates = [cost.X["stages"][k]["base_ns"] for k in cost.PARTS]
    prices = [
        sum(r * b[k] * 4e-6 for k, r in zip(("H", "steps", "B"), rates, strict=True))
        for b in blocks
    ]
    assert isclose(sum(prices), cost.CREDIT)
    print("x4_induction_core_ms", cost.fmt([sum(prices)]))
    events = [traffic(b) for b in blocks]
    print("logical_items_x1 train held all")
    for k in events[0]:
        print(k, *(sum(x[k] for x in events[s]) for _, s in cost.groups()))
    gate = cost.ceiling(0.97 * cost.WALL)
    print("layout arm held_ratio min_saved_work_pct more_x4_credit_ms after_free_pass1")
    passage = cost.X["stages"]["pass1"]["base_ms"]
    for mode in ("default", "jcc32"):
        ratios = []
        for arm in ("a", "b", "c"):
            times = list(samples(here / arm / (mode + ".pairs"), blocks))
            ratios.append([y / x for x, y in times])
            x, y = map(sum, zip(*times[117:], strict=True))
            r = y / x
            deficit = (r - gate) * cost.CREDIT
            print(mode, arm, cost.fmt([r, 100 * max(0, 1 - gate / r), deficit, deficit - passage]))
        print("layout split count selected credit_ms free_savings_ms percent_of_whole_wall")
        for key, s in cost.groups():
            selected, saved = oracle(prices[s], [v[s] for v in ratios])
            print(
                mode,
                key,
                len(prices[s]),
                selected,
                cost.fmt(
                    [sum(prices[s]), saved, 100 * (1 - cost.ALPHA) * cost.KAPPA * saved / cost.WALL]
                ),
            )
    assert oracle([1, 2, 3], [[3, 0, 1], [0.5, 1, 2]]) == (2, 2.5)


if __name__ == "__main__":
    main()
