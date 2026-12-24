"""Reprice the frozen suffix-union proof on fresh 0.5.35 decode_parallel.

No new census. See README.md, "Fresh output", for the two counting arguments.
Run with ordinary Python, as for price.py. Keep the old gate and replay intact.
"""

import math
import sys
from pathlib import Path

import price

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "cost-map"))
from plan import CostPlanner, IdeaSpec  # noqa: E402


def check_links(row):
    """Count joins in scatter, including suffix crops and scalar fallback."""
    n, strict, closed = (row[k] for k in ("steps", "strict", "self"))
    groups, fallback, edits = (row[k] for k in ("groups", "fallback", "edits"))
    assert 0 <= closed <= fallback <= groups <= n
    ties = n - strict - closed
    # Each tie outside fallback replaces its bottom name. Even if all
    # non-self fallbacks were ties, the other ties still force this many edits.
    assert edits >= ties - (fallback - closed)
    joins, odd = divmod(row["links"], 2)
    assert not odd
    # Each accepted cell donates its name once. Each changed opposite
    # anchor incurs one additional join. The rest are the end crops
    # (one or two per group), or two, three or four joins on fallback
    # including the one already counted in n.
    extra = joins - n - edits
    assert groups <= extra <= 2 * groups + fallback - closed
    assert joins >= n + ties + groups


def main():
    records = price.read()
    for arms in records.values():
        for row in arms.values():
            check_links(row)
    print("Validated", sum(map(len, records.values())), "rows")
    mode = "10t_direct"
    planner = CostPlanner(release="0.5.35")
    # Get the conversion from one marginal CPU ms per input copy to
    # fresh x4 wall. Exactly one stage changes. No cross-stage discount.
    probe = planner.predict(IdeaSpec(name="unit", extra_ms_x1=1), mode)
    wall = probe["baseline"]["wall_ms"]
    rate = probe["delta"]["wall_ms"]
    assert math.isclose(rate, 4 * wall / probe["baseline"]["total_cpu_ms"])
    print("Stale elimination price:", planner.stale_stages(mode)["elimination"])
    print(f"Baseline {wall:.6f} ms, marginal {rate:.6f}, 3% gate {0.03 * wall:.6f} ms")
    names = ("elim_step_l2_v6", "rand_hop_l1_32k", "rand_hop_l2_128k")
    _, unit = planner.price_ops_ms_x1(dict.fromkeys(names, 1_000_000), mode)
    geometry, l1, l2 = (unit[k] for k in names)
    assert (geometry, l1, l2) == (price.GEOMETRY, price.L1, price.L2)
    base = price.aggregate(records, (0, 0), "all")
    steps = base["steps"]
    wins = [int(planner.c1[k]) for k in ("top_wins", "bot_wins")]
    assert sum(wins) == base["strict"]
    assert base["self"] == 0
    ties = steps - base["strict"]
    assert ties == int(planner.c1["equal"])
    assert all(arms[0, 0]["steps"] > 0 for arms in records.values())
    print(f"At least {2 * (steps + ties + len(records))} logical scatter link stores x1")
    # The scope is two fresh chains per batch, including oracle batches.
    levels = steps - min(wins)
    refund = steps * geometry
    budget = refund - 0.03 * wall * 1e6 / rate
    print(f"Geometry {geometry:.3f} ns, replacement budget {budget / 1e6:.6f} CPU ms x1")
    print(f"All widths: >= {levels} levels, <= {budget / levels:.6f} ns/level")
    print(f"Overlap alone <= {(steps-levels) * geometry * rate / 1e6:.6f} wall ms")
    print("scope\tlevels\tL1 spare CPU ms x1\tL2 spare CPU ms x1\tL1 levels to remove")
    for label, depth in [("all widths", levels)] + [
        (f"k={k} mask={mask}", price.aggregate(records, (k, mask), "all")["depth"])
        for k, mask in sorted(next(iter(records.values())))
    ]:
        assert depth >= levels
        spare = [(budget - depth * ns) / 1e6 for ns in (l1, l2)]
        remove = depth - math.floor(budget / l1)
        print(f"{label}\t{depth}\t{spare[0]:.6f}\t{spare[1]:.6f}\t{remove}")
    print(f"At L1, geometry must cost >= {(0.03 * wall * 1e6 / rate + levels * l1) / steps:.6f} ns")
    assert budget < levels * l1


if __name__ == "__main__":
    main()
