"""Cross-check the paired and Open traces. Print the quantities used in the notes."""

from collections import Counter
import csv
from pathlib import Path

root = Path(__file__).resolve().parent


def load(name, **condition):
    out = []
    for row in csv.DictReader((root / name).read_text().splitlines()):
        if all(row[k] == str(v) for k, v in condition.items()):
            out.append({k: int(v) if v.isdigit() else v for k, v in row.items()})
    return out


def total(rows):
    return sum(
        (Counter({k: v for k, v in r.items() if isinstance(v, int)}) for r in rows), Counter()
    )


def main():
    rust = load("stock/open.csv")
    op = total(rust)
    price = total(load("../open/open.csv"))
    base = price["build_Ir"] + price["walk_Ir"]
    assert len(rust) == 6 and price["visits"] == op["visits"] and op["productive"] == 262743
    print(
        "Open pooled, per block, indivisible, actual, blocking, Ir",
        (op["visits"] + 3) // 4,
        sum((v["visits"] + 3) // 4 for v in rust),
        sum(max((v["visits"] + 3) // 4, v["longest"]) for v in rust),
        op["productive"],
        op["spell_ticks"],
        base,
    )
    print(
        "depth ops budget89 budget79 expandedOps budgetExpanded79 children "
        "Ir_build Ir_walk Ir_total buildDLmr walkDLmr visits K4 Q16 Q4 "
        "outer1+Q16 outer4+Q16 outer4+Q4 serial3stage four3stage blocking3stage "
        "serialLayers fourLayers flatLayers maxHeight flatBytes"
    )
    for g in load("../pair_transport/followup/pooled.csv"):
        d = g["depth"]
        costs = load("shallow.csv" if d < 3 else "../prices.csv", reader="bounded", depth=d)
        build = load("build/paths.csv", depth=d)
        readers = load("reader.csv", depth=d)
        assert len(readers) == 12 and len(build) == len(costs) == 6
        for x in costs:
            s = [v for v in readers if v["block"] == x["block"]]
            assert sorted(t["K"] for t in s) == [1, 4]
            (u,) = [v for v in build if v["block"] == x["block"]]
            for t in s:
                assert x["batches"] == t["visits"] == u["visits"]
                assert x["parts"] == t["parts"] == u["wire_steps"]
                assert x["children"] == t["children"] and x["external_ranges"] == t["ranges"]
                assert t["batches"] <= t["visits"] <= t["batches"] * t["K"]
                assert t["flat_bytes"] == t["distinct_roots"] + t["flat_joins"]
        b, c = total(build), total(costs)
        r1, r4 = (total(v for v in readers if v["K"] == k) for k in (1, 4))
        for key in ("probes", "refill16", "pair_steps", "jump_sites", "last_arcs", "records"):
            assert g[key] == b[key]
        ops = sum(
            g[k]
            for k in (
                "refined_arcs",
                "last_arcs",
                "constraints",
                "jump_sites",
                "probes",
                "pair_steps",
                "joins",
                "residual",
                "visits",
            )
        )
        expanded = ops + b["jump_extensions"] + r1["children"]
        ticks1 = r1["batches"] + b["refill16"]
        ticks4 = r4["batches"] + b["refill16"]
        ticks44 = r4["batches"] + b["refill4"]
        inc = b["pair_steps"]
        print(
            d,
            ops,
            round(89603088 / ops, 2),
            round(base / ops, 2),
            expanded,
            round(base / expanded, 2),
            r1["children"],
            c["build_Ir"],
            c["walk_Ir"],
            c["build_Ir"] + c["walk_Ir"],
            c["build_DLmr"],
            c["walk_DLmr"],
            r1["batches"],
            r4["batches"],
            b["refill16"],
            b["refill4"],
            ticks1,
            ticks4,
            ticks44,
            inc + ticks1,
            inc + ticks4,
            inc + b["refill16"] + r4["layers"],
            r1["layers"],
            r4["layers"],
            r4["flat_layers"],
            max(x["max_height"] for x in readers),
            r4["flat_bytes"],
        )
    print("Fusion", dict(total(load("fusion/stream.csv"))))
    hy = total(load("hybrid/census.csv"))
    assert (
        hy["m"] == op["visits"]
        and hy["dependent"] == hy["visits"] - 6 + 2 * hy["parts"] + hy["longs"]
    )
    print("Hybrid", dict(hy))
    for mode in (1, 0):
        data = load("hybrid/cost.csv", full=mode)
        assert len(data) == 48
        t = Counter()
        for r in data:
            t[r["phase"]] += r["Ir"]
        walk = t.pop("walk")
        charged = sum(t.values())
        print("Weighted catalogue" if mode else "Strips only", dict(t))
        print(
            "extra build, walk, total, lookup ratio, build ratio",
            charged,
            walk,
            charged + walk + price["build_Ir"],
            round(hy["dependent"] / price["logical_dependent"], 6),
            round(charged / price["walk_Ir"], 4),
        )
        assert (
            hy["dependent"] * 10 < 7 * price["logical_dependent"] and t["phases"] > price["walk_Ir"]
        )
        assert charged > price["walk_Ir"]


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Use Python without -O")
    main()
