"""F34. Recompute prices and selection from the frozen route and event records."""

from __future__ import annotations

import argparse
import csv
import json
from math import isclose

from lab import HERE
from prices import ANCHOR, EFF, X1, op, prices, wall

ROOT = HERE / "results"


def read(name):
    return json.loads((ROOT / name).read_bytes())


def same(x, y):
    assert isclose(x, y, abs_tol=1e-8), (x, y)


def instructions(paths, data):
    total = 0
    for key, n in data["mix"].items():
        if key.count("/") == 1:
            total += n * paths[key]["ops"]
            continue
        x, repeat, end = key.split("/")
        k = int(repeat)
        if k > 4:
            # Unroll by two, anchor a full pair at four.
            def size(i):
                return paths[f"{x}/{i}/{end}"]["ops"]

            d = size(4) - size(2)
            start = 3 if k & 1 else 4
            total += n * (size(start) + d * ((k - start) // 2))
        else:
            if key not in paths:
                assert end == "empty" and k == 0 and x in ("exit5", "exit6")
                key = "exit7/0/empty"
            total += n * paths[key]["ops"]
    return total


def audit(split):
    data = read(f"f34/events-{split}.json")
    cells = read(f"f34/prices-{split}.json")
    choose = read("f34/choice.json")
    old = read(f"f27/base-{split}.json")
    paths = read("f21/routes-train.json")
    text = (ROOT / f"f34/prices-{split}.tsv").read_text().splitlines()
    records = list(csv.DictReader(text, delimiter="\t"))
    assert set(data["options"]) == set(cells["D"]) == set(cells["J"])
    source = data["source"]
    here = data["parent"]
    parent = here["stats"]
    scale = X1 / 1e6 / source["output"]
    for l, field in cells.items():
        r = prices(l)
        before = old[l]["before"]
        start = instructions(paths[l]["paths"], here)
        assert start == here["issues"][l]
        for row in records:
            tag = row["id"]
            out = field[tag]
            a = data["options"][tag]
            v = a["stats"]
            q = a["meta"]
            got = out["charge"]
            assert out["rule"]["key"] == tag
            assert int(row["visits"]) == v["fused"] + v["fused_double"]
            assert int(row["long"]) == parent["long_visits"] - v["long_visits"]
            assert parent["short_visits"] == v["short_visits"] + v["fused_short"]
            assert v["short_visits"] == v["exact_short"] + v["group_short"]
            assert v["long_visits"] == v["exact_long"] + v["head_read"]
            assert v["head_read"] == sum(v[f"exit{i}"] for i in range(8))
            assert v["pages"] == parent["pages"]
            assert out["read"] == before["read"] and out["products"] == before["products"]
            assert q["taken"] == v["fused"]
            assert q["candidate_count"] <= q["sample_rows"] <= q["tested"]
            assert q["candidate_count"] + q["candidate_pairs"] == q["pieces"]
            assert q["peak_bytes"] == int(row["peak"])
            end = instructions(paths[l]["paths"], a)
            assert end == a["issues"][l]
            bound = (v["fused_short"] * r["short"] + v["fused_long"] * r["long"]) * scale
            same(float(row["free_" + l]), 0.4 * EFF * bound)
            grant = (
                max(start - end, 0) * r["issue"]
                + max(0, parent["head_read"] - v["head_read"]) * 0.10 * r["miss"]
            ) * scale
            paid = got["added"]
            same(paid["prepare"], r["issue"] * scale * sum(out["setup"].values()))
            same(paid["decode"], r["issue"] * scale * sum(out["consumer"].values()))
            same(paid["tail"], r["issue"] * scale * sum(out["other"].values()))
            costly = r["miss"] * scale * sum(out["exposure"].values())
            same(paid["branch"], 0.6 * costly)
            exposed = 0
            hidden = 0
            for j, size in enumerate(("32k", "128k", "1m"), start=1):
                tier = f"l{j}"
                n = q.get("samples_" + tier, 0)
                exposed += n * op(f"rand_hop_{tier}_{size}") * scale
                hidden += n * op("rand_hop_mlp_open_" + tier) * scale
            same(paid["links"], hidden)
            debit = sum(paid.values())
            same(debit, got["cost"]["added"])
            same(debit, float(row["charged_x1"]))
            credit = 0.85 * min(grant, bound)
            same(credit, got["cost"]["removed"])
            rm = before["removed"] + credit
            ad = before["added"] + debit
            total = ANCHOR - wall(rm, ad)
            same(out["total"], total)
            same(total - before["estimate"], float(row[l]))
            same(out["forecast"], float(row[l]))
            same(total, float(row["total_" + l]))
            same(ANCHOR - wall(0.90 * rm, 1.25 * ad), float(row["stress_" + l]))
            for name, amount in (
                ("high", 0.4 * costly),
                ("serial", exposed - hidden),
                ("no_test", -paid["decode"]),
            ):
                delta = ANCHOR - wall(rm, ad + amount) - before["estimate"]
                same(delta, out[name])
                if name != "no_test":
                    same(delta, float(row[f"{name}_{l}"]))
    keys = [r["id"] for r in records]
    assert len(set(keys)) == len(keys) == len(data["options"])
    if split == "train":

        def score(k):
            x, y = sorted(cells[l][k]["forecast"] for l in "DJ")
            return -x, -y, cells["J"][k]["peak"], k

        assert sorted(keys, key=score) == keys == choose["ranked"]
        assert len(keys) == 47
        seen = set()
        winners = []
        for k in keys:
            f = cells["J"][k]["rule"]["family"]
            if f in seen or score(k)[0] > 0.20 or any(cells[l][k]["no_test"] <= 0 for l in "DJ"):
                continue
            seen.add(f)
            if len(winners) < 2 or (
                len(winners) == 2 and score(k)[0] < 0 and score(k)[0] <= score(winners[0])[0] + 0.02
            ):
                winners.append(k)
        assert winners == choose["selected"] == ["Many", "Look8"]
    else:
        assert keys == choose["selected"]
    print(split, len(keys) * 2, "prices agree", *choose["selected"])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("split", nargs="*", default=["train"])
    for s in p.parse_args().split:
        audit(s)
