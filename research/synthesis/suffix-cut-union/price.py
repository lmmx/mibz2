"""Audit the census and price only changes to link work. No timed kernel."""

import csv
import json
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
BOOK = json.loads((HERE.parents[1] / "cost-map/results/i9-prices.json").read_text())
BASE = BOOK["counts_x1"]
GEOMETRY = BOOK["atlas_primitives"]["elim_step_l2_v6"]["ns_10t"]
L1 = BOOK["atlas_primitives"]["rand_hop_l1_32k"]["ns_10t"]
L2 = BOOK["atlas_primitives"]["rand_hop_l2_128k"]["ns_10t"]
WALL = 99.13
RATE = 4 * 1.04 / 10 / 1e6  # x1 ns -> x4 wall ms
NEED = 0.03 * WALL / RATE
ROOM = GEOMETRY * BASE["steps"] - NEED


def read():
    records = {}
    with (HERE / "replay.tsv").open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            split = row.pop("split")
            data = {k: int(v) for k, v in row.items()}
            block = (split, data.pop("id"))
            key = (data.pop("k"), data.pop("mask"))
            arms = records.setdefault(block, {})
            assert key not in arms
            arms[key] = data
    assert set(records) == {
        (s, i) for s, n in [("train", 117), ("heldout", 116)] for i in range(n)
    }
    keys = {(k, m) for k in [2, 4, 8, 16, 32] for m in [0, 1]} | {(0, 0), (1, 0)}
    for arms in records.values():
        assert set(arms) == keys
        a, b = arms[0, 0], arms[1, 0]
        for d in arms.values():
            assert a["depth"] <= d["useful_depth"] <= d["depth"]
            assert b["depth"] + b["groups"] <= d["useful_depth"] + d["groups"]
            assert 2 * (d["steps"] - d["useful_depth"]) <= d["strict"]
            assert d["max_temp"] <= d["n"] * 2
            for col in "n m final_nodes bands steps words bytes nodes strict scalar_links".split():
                assert a[col] == d[col]
            assert d["scalar_links"] == 8 * d["steps"] - 2 * d["strict"] - 4 * d["self"]
            assert d["steps"] - d["strict"] == d["nodes"] - 1 - d["final_nodes"]
    return records


def aggregate(records, key, split):
    rows = [r[key] for (s, _), r in records.items() if s == split or split == "all"]
    c = Counter()
    for d in rows:
        c.update(d)
    for col in "max_temp nodes steps".split():
        c["peak_" + col] = max(d[col] for d in rows)
    if split == "all":
        for col in "n m final_nodes bands steps".split():
            assert c[col] == BASE[col]
        assert c["nodes"] - len(rows) == BASE["init_nodes"]
        assert c["words"] == BASE["puts"] and c["bytes"] == BASE["put_bytes"]
        assert c["strict"] == BASE["bot_wins"] + BASE["top_wins"]
        assert c["steps"] - c["useful_depth"] <= min(BASE["bot_wins"], BASE["top_wins"])
    return c


def main():
    records = read()
    print(f"Gate {WALL * .03:.5f} wall ms, {NEED / 1e6:.6f} CPU ms x1")
    print(f"Rewrite budget {ROOM / 1e6:.6f} CPU ms x1 or {ROOM / BASE['steps']:.6f} ns/step")
    ceiling = min(BASE["bot_wins"], BASE["top_wins"]) * GEOMETRY * RATE
    print(f"Two-chain overlap ceiling {ceiling:.6f} wall ms")
    for split in ("train", "heldout", "all"):
        print(split)
        print("k mask groups mixed probes compares depth useful fallback links widths overlap_ms")
        for k, mask in sorted(next(iter(records.values()))):
            c = aggregate(records, (k, mask), split)
            overlap = (c["steps"] - c["depth"]) * GEOMETRY * RATE
            print(k, mask, c["groups"], c["mixed"], c["probes"], c["compares"],
                  c["depth"], c["useful_depth"], c["fallback"], c["links"],
                  c["width_stores"], f"{overlap:.6f}")
    for key in [(0, 0), (1, 0), (8, 0), (32, 0)]:
        c = aggregate(records, key, "all")
        print(key, "DP reads/tests/arcs", c["dp_reads"], c["dp_tests"], c["dp_arcs"],
              "peaks (nodes incl sentinel, steps, batch word bytes)",
              c["peak_nodes"], c["peak_steps"], c["peak_max_temp"])
        print("extra budget ms x1 if geometry pays only the read chains at L1/L2",
              *[round((ROOM - price * c["depth"]) / 1e6, 6) for price in (L1, L2)],
              "break-even ns/level", round(ROOM / c["depth"], 6))


if __name__ == "__main__":
    main()
