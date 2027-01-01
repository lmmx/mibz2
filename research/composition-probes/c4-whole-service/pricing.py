"""C4 fixed-service counterfactuals, under published whole-stage totals, in ms."""

import csv
import gzip
import json
from math import isclose

from evidence import TARGET, D, read, tsv
from scheduler import Task, run, tests
from timeline import LENGTHS

CAL = json.loads((D / "whole.json").read_text())
CPU = CAL["cpu_ms"]
CLOCK = CAL["ghz"]
WALL = CAL["wall_ms"]
N = 838800784
ENDPOINT = N / 1e7
W = 10
FACTOR = 0.8359
S = CAL["stages"]
GIFT = 4 * float(read(D / "price.tsv")[0]["gross_ms"])
LONG_MS = 8.685 * 5.3 / CLOCK / 1e6
WANT5 = 0.05 * WALL * W / FACTOR
WANT10 = (WALL - ENDPOINT) * W / FACTOR
EXTRA = {270 + 431 * k: 199189 for k in range(4)}


def user(*names):
    return sum(S[k]["cpu_ms"] - S[k]["kernel_ms"] for k in names)


def system(*names):
    return sum(S[k]["kernel_ms"] for k in names)


# Keep the whole measured CPU accounting intact. Set the initial scan aside.
COST = {
    "front": user("huffman_scan", "joined_front", "mtf_rle2"),
    "rank": user("rank_front", "pass1"),
    "induction": user("induction"),
    "wire": user("wiring"),
    "edit": user("rle1"),
    "chase": user("chase_or_walk"),
    "spell": user("spelling"),
    "crc": user("crc"),
    "output": system("chase_or_walk", "spelling"),
    "fallback": S["fallback_bwt"]["cpu_ms"],
}
COST["rest"] = CPU - S["magic_scan"]["cpu_ms"] - sum(COST.values())


def census():
    return {
        int(r["place"]): {k: int(v) for k, v in r.items() if k not in ("case", "layout")}
        for r in read(D / "census.tsv")
        if r["case"] == TARGET and r["layout"] == "D" and r["edited"] == "1"
    }


def blocks(phase, layout):
    with gzip.open(D / f"blocks-{phase}.tsv.gz", "rt") as f:
        return [
            {k: float(v) for k, v in r.items() if k != "layout"}
            for r in csv.DictReader(f, delimiter="\t")
            if r["layout"] == layout
        ]


def extras():
    # Four program captures without the rank path. Verify sizes against direct clocks.
    found = {}
    active = {}
    with gzip.open(D / "traces/main-001.gz", "rt") as f:
        for line in f:
            tid, t, cpu, k, arg, *_ = line.split()
            if k == "job":
                active[tid] = int(arg)
            elif k == "chased":
                found[active[tid]] = int(arg)
    return found


def split(total, weights):
    s = sum(weights)
    assert s > 0 and total >= 0
    return [x * total / s for x in weights]


def allocate(b, g, shape):
    n = len(b)
    assert all(
        x["block"] == i
        and x["size"] == LENGTHS[TARGET][i]
        and x["rank_path"] == (i in g)
        and (i not in g or x["bands"] == g[i]["bands"])
        for i, x in enumerate(b)
    )

    def get(i, k):
        return g.get(i, {}).get(k, 0)

    def series(k):
        return [x[k] for x in b]

    m = [get(i, "m") + EXTRA.get(i, 0) for i in range(n)]
    longs = [get(i, "longs") for i in range(n)]
    size = series("size")
    factors = {}
    # Shapes come only from stock-dose counts and e=0,p=0 timing traces.
    for k in ("front", "rank", "induction", "wire", "edit"):
        weights = series(k)
        if k == "front":
            weights = [x["front"] if x["rank_path"] else x["plan"] for x in b]
        if shape == "joined" and k in ("front", "rank"):
            weights = [x["front"] + x["rank"] if x["rank_path"] else x["plan"] for x in b]
        if shape == "structural":
            weights = m if k != "front" else size
        factors[k] = split(COST[k], weights)
    factors["chase"] = split(COST["chase"], m)
    factors["long"] = [x * LONG_MS for x in longs]
    # Reserve measured LONG cost. Assign residual to all visits. Giving all the
    # remaining short spell cost to removed visits in proportion is optimistic.
    factors["short"] = split(COST["spell"] - sum(factors["long"]), m)
    factors["crc"] = split(COST["crc"], size)
    factors["output"] = split(COST["output"], size)
    factors["fallback"] = split(
        COST["fallback"], [x["size"] if not x["rank_path"] else 0 for x in b]
    )
    factors["rest"] = split(COST["rest"], series("total") if shape != "structural" else size)
    savings = [get(i, "m") - get(i, "roots") for i in range(n)]
    factors["old"] = split(GIFT, savings)
    factors["save"] = [s / m[i] if m[i] else 0 for i, s in enumerate(savings)]
    factors["free"] = [(get(i, "m") - get(i, "free")) / m[i] if m[i] else 0 for i in range(n)]
    factors["percycle"] = [get(i, "m") / CLOCK / 1e6 for i in range(n)]
    factors["ranked"] = [i in g for i in range(n)]
    return [dict(zip(factors, x)) for x in zip(*factors.values())]


def task(z, scenario, cycles=0):
    cons = z["rank"] + z["induction"] + z["wire"]
    pre = z["front"] + cons + z["edit"] + z["fallback"] + z["rest"]
    chase = z["chase"]
    emit = z["short"] + z["long"]
    after = emit + z["crc"] + z["output"]
    if scenario == "historical_gift":
        gross = chase + z["short"]
        if gross:
            chase -= z["old"] * chase / gross
            after -= z["old"] * z["short"] / gross
    elif scenario in (
        "pack",
        "pack_scale",
        "unbounded",
        "unbounded_scale",
        "pack_chase_only",
        "pack_half_spell",
        "pack_wire_pass",
    ):
        frac = z["free"] if scenario.startswith("unbounded") else z["save"]
        chase *= 1 - frac
        scale = 0 if scenario == "pack_chase_only" else 0.5 if scenario == "pack_half_spell" else 1
        after -= frac * (z["short"] * scale + z["long"] * scenario.endswith("_scale"))
        pre += cycles * z["percycle"] + (z["wire"] if scenario == "pack_wire_pass" else 0)
    elif scenario == "no_construct":
        pre -= cons
    elif scenario == "quarter_construct":
        pre -= 0.25 * cons
    elif scenario == "half_wire":
        pre -= 0.5 * z["wire"]
    elif scenario == "half_induction":
        pre -= 0.5 * z["induction"]
    elif scenario == "half_chase":
        chase *= 0.5
    elif scenario == "no_chase":
        chase = 0
    elif scenario == "no_long":
        after -= z["long"]
    elif scenario == "no_emit":
        after -= emit
    elif scenario == "no_edit_crc":
        pre -= z["edit"]
        after -= z["crc"]
    elif scenario == "no_output_proxy":
        after -= z["output"]
    elif scenario == "free_125":
        after -= z["output"] * 125 / COST["output"]
    elif scenario == "half_chase_emit":
        chase *= 0.5
        after -= 0.5 * emit
    elif scenario == "third_front_wire_chase_emit":
        pre -= (z["front"] + cons) / 3
        chase *= 2 / 3
        after -= emit / 3
    else:
        assert scenario == "base"
    if not z["ranked"]:
        pre += chase
        chase = 0
    return Task(pre, chase, after, z["ranked"])


SCENARIOS = """base historical_gift pack pack_chase_only pack_half_spell pack_wire_pass pack_scale
unbounded unbounded_scale no_construct quarter_construct half_wire half_induction half_chase
no_chase no_long no_emit no_edit_crc no_output_proxy free_125 half_chase_emit third_front_wire_chase_emit""".split()


def forecasts(g):
    for phase in ("main", "over"):
        for l in "DJ":
            b = blocks(phase, l)
            for shape in ("vm", "structural", "joined"):
                z = allocate(b, g, shape)
                base = run([task(x, "base") for x in z], W)
                assert isclose(base.work + S["magic_scan"]["cpu_ms"], CPU, rel_tol=1e-12)
                choices = [(s, 0) for s in SCENARIOS] + [
                    ("pack", j) for j in (1, 2, 3, 4, 5, 6, 7, 8)
                ]
                for scenario, cycles in choices:
                    tasks = [task(x, scenario, cycles) for x in z]
                    calc = run(tasks, W)
                    gross = base.work - calc.work
                    delta = base.wall - calc.wall
                    if scenario == "historical_gift":
                        assert isclose(gross, GIFT, abs_tol=1e-6)
                    adjusted = delta * FACTOR if delta > 0 else delta
                    yield dict(
                        phase=phase,
                        layout=l,
                        shape=shape,
                        case=scenario,
                        cycles=cycles,
                        core=gross,
                        ideal=gross / W,
                        replay=delta,
                        conversion=delta * W / gross if abs(gross) > 1e-7 else 0,
                        adjusted=adjusted,
                        time=WALL - adjusted,
                        gbps=N / 1e6 / (WALL - adjusted),
                        replay_wall=calc.wall,
                        window=calc.window_idle,
                        tail=calc.end_idle,
                        idle=calc.idle,
                        direct=calc.direct,
                        peak=calc.peak,
                        last=calc.last,
                        baseline_residual=WALL - base.wall,
                        after_scan=WALL - base.wall - S["magic_scan"]["cpu_ms"] / W,
                        compatible=int(WALL - base.wall >= S["magic_scan"]["cpu_ms"] / W),
                    )


def main():
    tests()
    g = census()
    assert len(g) == 928 and extras() == {i: r["m"] for i, r in g.items()} | EXTRA
    table = list(forecasts(g))
    tsv(
        D / "forecast.tsv",
        [{k: round(v, 8) if isinstance(v, float) else v for k, v in r.items()} for r in table],
    )
    print("Whole prices, core ms", {k: round(v, 4) for k, v in COST.items()})
    m = sum(x["m"] for x in g.values())
    all_m = m + sum(EXTRA.values())
    fixed = sum(x["longs"] for x in g.values()) * LONG_MS
    roots = sum(x["roots"] for x in g.values())
    free = sum(x["free"] for x in g.values())
    print("rank, all, free, roots, LONG ms", m, all_m, free, roots, round(fixed, 4))
    for k in ("long_bytes", "literals", "zeros", "bands", "bytes"):
        print(k, sum(x[k] for x in g.values()))
    print(
        "savings ranges across W4/W10 VM-derived weights and alternative shape, calibrated to physical W10"
    )
    for r in table:
        if r["case"] == "base":
            print(
                "baseline test",
                r["phase"],
                r["layout"],
                r["shape"],
                "residual after minimum scan",
                round(r["after_scan"], 4),
                "compatible",
                r["compatible"],
            )
    print(
        "Summary ranges use compatible baselines only. forecast.tsv also keeps incompatible ones."
    )
    print("case cycles gross core_ms, naive/10, replay min:max, adjusted min:max, GB/s min:max")
    for case, j in [(s, 0) for s in SCENARIOS] + [("pack", k) for k in range(1, 9)]:
        rs = [r for r in table if r["case"] == case and r["cycles"] == j]
        assert len(rs) == 12
        rs = [r for r in rs if r["compatible"]]
        x = rs[0]

        def span(k):
            return f"{min(r[k] for r in rs):.3f}..{max(r[k] for r in rs):.3f}"

        print(
            f"{case:31} {j} {x['core']:8.3f} {x['ideal']:7.3f} {span('replay'):16} {span('adjusted'):16} {span('gbps')}"
        )
        if case == "base":
            print(
                "baseline",
                *(
                    f"{k} {span(k)}"
                    for k in ("idle", "window", "tail", "direct", "baseline_residual")
                ),
            )
        if case in ("pack", "pack_chase_only", "pack_half_spell") and j == 0:
            gross = x["core"]
            print(
                "cycles per input rank left at 5%, 10%, target",
                *[round((gross - k) * CLOCK * 1e6 / m, 4) for k in (WANT5, 2 * WANT5, WANT10)],
            )
            print(
                "gross at full conversion required for 5%, target",
                round(0.05 * WALL * W, 3),
                round((WALL - ENDPOINT) * W, 3),
            )
            print(
                "maximum wire replacement cycles for 5% incl current wire",
                round((gross + COST["wire"] - WANT5) * CLOCK * 1e6 / m, 4),
            )
            print(
                "cycles per successful merge left for 5%",
                round((gross - WANT5) * CLOCK * 1e6 / (m - roots), 4),
            )
    print(
        "cycles per 4096-byte output page for 5% and target",
        *[round(k * CLOCK * 1e6 / ((N + 4095) // 4096), 1) for k in (WANT5, WANT10)],
    )
    print(
        "stream 32-bit table, 64-bit indexed and dense roots, extra at peak m (bytes)",
        4 * m,
        8 * m,
        8 * roots,
        4 * max(x["m"] for x in g.values()),
    )
    print("max m", max(x["m"] for x in g.values()))
    print(
        "Output and CRC held fixed in packet rows. Single-stage proportional haircuts follow PLAN; see replay for unit conversion."
    )


if __name__ == "__main__":
    main()
