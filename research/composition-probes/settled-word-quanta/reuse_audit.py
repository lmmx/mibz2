"""F31. Independently reconstruct the credit ceilings, debits and ordering."""

from __future__ import annotations

import csv
import json
from collections import Counter

from lab import FLAGS
from prices import ANCHOR, EFF, X1, prices, wall
from reuse_census import ROOT, events
from reuse_rules import rules


def read(name):
    return json.loads((ROOT / name).read_bytes())


def close(a, b):
    assert abs(a - b) < 1e-9, (a, b)


def direct(split, forms):
    def fresh():
        return Counter()

    q = {name: fresh() for name in forms}
    for block in events(split):
        active = block["active"]
        a = block["edits"]
        for old, x in zip(a, a[1:]):
            if old["old"] != x["old"] or old["grouped"] != x["grouped"]:
                continue
            op = x["operations"]
            prev = old["operations"]
            single = len(op) == 1
            if single:
                same = op[0][0] == prev[0][0] and (op[0][2] == 0 or op[0][1] == prev[0][1])
            else:
                same = op == prev
            if not same:
                continue
            assert old["value"] == x["value"]
            n = x["n"]
            for key, u in q.items():
                if not single and key != "OneElseFull":
                    continue
                u.update(
                    pairs=1,
                    edit_bytes=n,
                    heads=active,
                    tape=n * (n > 16),
                    copy_inline=n * (n <= 16),
                    seed_bytes=active * n * (n > 128),
                    holes=active * (n <= 16),
                    taken=1,
                    seed_vectors=active * ((n + 15) // 16) * (n > 128),
                    seed=active * (n > 128),
                    partial=active * (n > 128) * (n % 16 != 0),
                )
                for l in FLAGS:
                    u["caller_" + l] += x["slots"][l] - 30
    for row in q.values():
        row["products"] = 2 * row["seed_vectors"] + row["seed"]
    return q


def calculation(a, b, l, proof):
    r = prices(l)
    q = Counter(a["counts"])
    f = a["plan"]
    assert a["read"] == b["read"] and a["products"] >= b["products"]
    assert q["taken"] == q["run_start"] + q["run_advance"]
    assert 0 <= q["seed"] <= q["taken"] <= q["rows"]
    assert q["products"] == 2 * q["seed_vectors"] + q["seed"]
    assert q["heads"] <= q["pairs"] <= q["taken"]
    assert q["source_bytes"] + q["repeat_bytes"] == q["edit_bytes"]
    assert q["products"] <= b["multiplications"]
    assert a["products"] == 1 - (b["multiplications"] - q["products"]) / q["stock"]
    if proof is not None:
        for k, v in proof.items():
            assert q[k] == v, (l, f["key"], k, q[k], v)
    u, c, h, m = r["issue"], r["clk"], r["hot"], r["copy"]
    scale = X1 / b["output"] / 1e6
    payload = (
        q["edit_bytes"] + q["copy_inline"] + q["tape"] + 17 * q["pairs"] + 132 * q["heads"]
    ) * m
    hot = (128 * q["heads"] + 16 * (q["seed_vectors"] + q["partial"]) + 8 * q["seed"]) * h
    ops = (
        q["caller_" + l]
        + 6 * q["heads"]
        + 13 * q["seed_vectors"]
        + 10 * q["partial"]
        + 36 * q["seed"]
    ) * u
    base = (payload + hot + ops + 4 * c * q["seed"]) * scale
    plan = a["charge"]
    close(base, sum(plan["ceiling"].values()))
    close(base * 4 * EFF / 10, plan["free_ms"])
    close(base * 0.85, plan["cost"]["removed"])
    close(a["removed"] - b["removed"], base * 0.85)
    assert min(a["slots"].values()) >= 0 and min(a["exposure"].values()) >= 0
    risk = sum(a["exposure"].values()) * r["miss"]
    close(0.6 * risk * scale, plan["added"]["risk"])
    close(sum(a["slots"].values()) * u * scale, sum(plan["added"][k] for k in a["slots"]))
    cost = sum(plan["added"].values())
    close(a["added"] - b["added"], cost)
    close(a["gain"], ANCHOR - wall(a["removed"], a["added"]) - b["estimate"])
    close(a["total"], a["gain"] + b["estimate"])
    close(a["high"], ANCHOR - wall(a["removed"], a["added"] + 0.4 * risk * scale) - b["estimate"])
    close(a["stress"], ANCHOR - wall(0.90 * a["removed"], 1.25 * a["added"]))
    assert a["gain"] <= plan["free_ms"] and a["high"] <= a["gain"] + 1e-9


def audit(split):
    order = read("choice.json")
    chosen = order["picked"]
    ledger = read(split + ".json")
    parent = read("../f27/base-" + split + ".json")
    check = direct(split, chosen)
    ids = {r.key for r in rules()} if split == "train" else set(chosen)
    assert len(chosen) in (2, 3)
    assert set(ledger) == set(FLAGS)
    for l, d in ledger.items():
        assert set(d) == ids
        before = parent[l]["before"]
        for k, v in d.items():
            assert v["counts"] == ledger["D"][k]["counts"]
            calculation(v, before, l, check.get(k))
        print(split, l, len(d), "costs, physical counts, coverage, exposure and stress agree")
    csvrows = list(csv.DictReader((ROOT / (split + ".tsv")).open(), delimiter="\t"))
    assert len(csvrows) == len(ids) and {r["id"] for r in csvrows} == ids
    for row in csvrows:
        for l in FLAGS:
            q = ledger[l][row["id"]]
            for col, expected in (
                (l, q["gain"]),
                ("free_" + l, q["charge"]["free_ms"]),
                ("CPU_added_" + l, q["charge"]["cost"]["added"]),
            ):
                assert float(row[col]) == round(expected, 8)
    if split == "train":

        def key(k):
            gross = sorted(ledger[l][k]["gain"] for l in FLAGS)
            return -gross[0], -gross[1], ledger["D"][k]["counts"]["peak"], k

        ranked = sorted(ids, key=key)
        assert ranked == [r["id"] for r in csvrows] == order["ranked"]
        strategies = {}
        for k in ranked:
            if all(ledger[l][k]["total"] > 0 and ledger[l][k]["gain"] > 0 for l in FLAGS):
                strategies.setdefault(ledger["J"][k]["plan"]["strategy"], k)
        assert strategies == order["leaders"]
        first, second, third = list(strategies.values())[:3]
        keep = key(third)[0] <= 0.85 * key(first)[0] and all(
            ledger[l][third]["high"] > 0 for l in FLAGS
        )
        assert [first, second] + ([third] if keep else []) == chosen
        print(len(ids), "options", len(strategies), "positive strategies")
    for k in chosen:
        d = ledger["D"][k]
        print(
            split,
            k,
            d["counts"]["taken"],
            d["counts"].get("products", 0),
            *(round(ledger[l][k]["gain"], 8) for l in FLAGS),
        )


if __name__ == "__main__":
    import sys

    for s in sys.argv[1:] or ["train"]:
        audit(s)
