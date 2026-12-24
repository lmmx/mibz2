"""Optimistic selector for L using only retained observations and stock unit prices."""
from collections import defaultdict
import csv
from math import isclose
from pathlib import Path

from price import chase, construction, joint, kappa, ms, p, plan, scale, target, touch, wall, x
from weights import rows

UNITS = {
    "pass1": "mtf_runs",
    "elim_construct": "strips",
    "elimination": "steps",
    "elim_seal": "bands",
    "wiring": "m",
    "chase_or_walk": "m",
    "spelling": "m",
}
DYADIC = tuple(1 << i for i in range(9))


def interpolate(k, t):
    """Integer lower bound. No extrapolation beyond the final observation."""
    assert t >= 1
    if t >= 256:
        return k[256]
    h = 1 << (t.bit_length() - 1)
    return k[h] + ((t - h) * (k[2*h] - k[h]) + h - 1) // h


def toy():
    # Check the unrounded chord for every gap, enough for arbitrary sums.
    # Gaps of 256 or more are indistinguishable at all tested arguments.
    for g in range(1, 258):
        k = {h: min(g, h) for h in DYADIC}
        for t in range(1, 257):
            h = 1 << (t.bit_length() - 1)
            if t < 256:
                assert k[h] * h + (t-h) * (k[2*h]-k[h]) <= h * min(g, t)
            assert interpolate(k, t) <= min(g, t)
    for gaps in ([2, 3, 11], [129, 99, 100, 424], [1] * 10):
        k = {h: sum(min(g, h) for g in gaps) for h in DYADIC}
        for t in range(1, 1 + sum(gaps)):
            assert interpolate(k, t) <= sum(min(g, t) for g in gaps)


def regular(n, k, a):
    # All charges in ps. For the same A=ceil(H/2), the even H is cheaper.
    first = 294 * k[1] + 100 * n
    best = a * k[256] + 294 * k[128]  # A >= 129, all queries waived
    for lo in range(1, 129):
        bill = (a * interpolate(k, 2 * lo - 1) + 294 * interpolate(k, lo)
                + 4450 * ((n - 1) // (2 * lo)))
        best = min(best, bill)
    return first + best


def credit():
    with Path("../../cost-map/results/block-costs.tsv").open() as f:
        all_blocks = list(csv.DictReader(f, delimiter="\t"))
    blocks = [r for r in all_blocks if int(r["is_open"])]
    price = {int(r["block"]): 0.0 for r in blocks}
    assert len(price) == 233
    # Pass 1 is priced using mtf_runs_all. Leave non-Open credit untouched.
    other = 0.0
    for st, unit in UNITS.items():
        rate = x["stages"][st]["base_ns"]
        values = {int(r["block"]): rate * int(r[unit]) for r in blocks}
        residual = sum(int(r[unit]) for r in all_blocks if not int(r["is_open"])) if st == "pass1" else 0
        assert isclose((sum(values.values()) + rate * residual) * 4e-6, ms[st]), st
        other += rate * residual * 4e-6
        for i, v in values.items():
            price[i] += v
    gross = sum(price.values()) * 4e-6
    assert isclose(gross + other, construction + chase + ms["spelling"])
    reserve = {int(r["block"]): touch * 1e6 * int(r["out_bytes"]) / p.c4["out_bytes"] for r in blocks}
    assert isclose(sum(reserve.values()) * 4e-6, touch)
    assert isclose(gross + other - touch - target, joint * scale)
    return price, reserve, other


def scenarios():
    choices = {tuple(map(int, line.split())) for line in Path("data/l-choices.tsv").read_text().splitlines()}
    assert len(choices) == 6
    for name in ("train", "held"):
        k = defaultdict(dict)
        for r in rows(name):
            k[r["id"]][r["t"]] = r["labelled"]
        clocks = defaultdict(dict)
        for r in rows("l-" + name):
            key = r["cap"], r["rule"], r["budget"]
            if key in choices:
                clocks[r["id"]][key] = r
        assert set(k) == set(clocks)
        for i, items in clocks.items():
            assert set(items) == choices and tuple(sorted(k[i])) == DYADIC
            n = items[16, 0, 0]["n"]
            for a, key in ((1330, "fast"), (4450, "serial")):
                any_regular = regular(n, k[i], a)
                six = min(o[key] for o in items.values())
                for (h, rule, _), o in items.items():
                    if rule == 0:
                        assert any_regular <= o["reg_" + key] <= o[key]
                yield name, i, key, {"regular": any_regular, "six": six, "fixed16": items[16, 0, 0][key]}


def report():
    toy()
    price, reserve, other = credit()
    data = list(scenarios())
    assert set(price) == {i for _, i, _, _ in data} and len(data) == 466
    print("×4 core-ms before reservation", round(sum(price.values())*4e-6, 4),
          "non-Open excluded", round(other, 5), "touch", round(touch, 4), "5% target", round(target, 4))
    print("tariff choice touch wins_train wins_held selected saved_core_ms whole_pct")
    for key in ("serial", "fast"):
        for rule in ("regular", "six", "fixed16"):
            for label, weight in (("reserved", 1), ("waived", 0)):
                best = [(name, max(0.0, price[i] - weight * reserve[i] - cost[rule] / 1000))
                        for name, i, a, cost in data if a == key]
                saved = sum(v for _, v in best) * 4e-6
                gain = saved * (1-plan.COMPOSITION_OVERLAP_ALPHA) * kappa * 100 / wall
                wins = [sum(v > 0 and s == name for s, v in best) for name in ("train", "held")]
                print(key, rule, label, *wins, sum(wins), f"{saved:.5f}", f"{gain:.5f}")


if __name__ == "__main__":
    report()
