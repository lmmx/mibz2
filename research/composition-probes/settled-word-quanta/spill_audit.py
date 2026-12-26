"""Check F28 arithmetic, capacities and decisions without calling its price routines."""

from __future__ import annotations

import csv
import json
from collections import Counter
from math import isclose

from decline_census import ROOT
from lab import FLAGS, HOME, digest
from prices import ANCHOR, EFF, X1, prices, wall

SAVE = ROOT.parent / "f28"


def compare(x, y):
    assert isclose(x, y, abs_tol=1e-9, rel_tol=1e-10), (x, y)


def table(p):
    with p.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def report():
    c = json.loads((SAVE / "choice.json").read_bytes())
    costs = json.loads((SAVE / "prices.json").read_bytes())
    ranks = table(SAVE / "rank.tsv")
    old = json.loads((ROOT / "base-train.json").read_bytes())
    path = HOME / "f27-placement-train-D.jsonl"
    assert digest(path) == json.loads((ROOT / "placements-train.json").read_bytes())["sha"]
    placements = [json.loads(s) for s in path.read_text().splitlines()]
    prior = table(ROOT / "spill-train.tsv")
    by_key = {r["key"]: r for r in ranks}
    assert len(ranks) == len(by_key) == 59 and set(costs) == set(FLAGS)
    for l, group in costs.items():
        assert set(group) == set(by_key)
        b = old[l]["before"]
        rates = prices(l)
        scale = X1 / b["output"] / 1e6
        u = rates["issue"]
        m = rates["copy"]
        for k, row in group.items():
            form = row["form"]
            assert form["key"] == k and form["family"] == by_key[k]["strategy"]
            d = row["ledger"]
            # Reprice all arithmetic from the components, including
            # the case where wall() softens only positive gains.
            for z in ("removed", "added", "ceiling"):
                assert min(d[z].values()) >= 0
                compare(sum(d[z].values()), d["cost"][z])
            assert d["cost"]["ceiling"] + 1e-9 >= d["cost"]["removed"]
            free = 4 * EFF * d["cost"]["ceiling"] / 10
            compare(free, d["free_ms"])
            rm = b["removed"] + sum(d["removed"].values())
            ad = b["added"] + sum(d["added"].values())
            compare(row["canonical"], b["estimate"])
            compare(row["added"], ad)
            compare(row["removed"], rm)
            central = ANCHOR - wall(rm, ad)
            compare(row["total"], central)
            compare(row["gain"], central - b["estimate"])
            exp = sum(row["exposure"].values()) * rates["miss"] * scale
            compare(d["added"]["rare outcomes"], 0.60 * exp)
            compare(row["high"], ANCHOR - wall(rm, ad + 0.4 * exp) - b["estimate"])
            compare(row["low"], ANCHOR - wall(rm, ad - 0.35 * exp) - b["estimate"])
            compare(row["stress"], ANCHOR - wall(0.90 * rm, 1.25 * ad))
            assert row["high"] <= row["gain"] + 1e-9 <= row["low"] + 1e-8
            assert row["gain"] <= free + 1e-9
            for field, v in (
                ("ceiling_" + l + "_ms", free),
                ("cost_" + l + "_x1_ms", sum(d["added"].values())),
                ("gain_" + l + "_ms", row["gain"]),
                ("high_" + l + "_ms", row["high"]),
                ("stress_" + l + "_ms", row["stress"]),
            ):
                compare(float(by_key[k][field]), v)
            # A successful old Program is never displaced. Recount
            # all recoveries by the actual minimum sufficient data.
            t = Counter()
            count = 0
            entries = []
            for before, body in zip(prior, placements, strict=True):
                v = body["bill"][form["move"]]["data"]
                why = form["gate"]
                limit = form["limit"]
                rescue = {
                    "all": True,
                    "raw": int(before["edit_spill"]) == 0,
                    "late": v["raw_spill"] == 0,
                    "count": v["raw_spill"] <= limit,
                    "mass": v["at_seal"] <= limit,
                    "heads": v["heads"] <= limit,
                }[why]
                if rescue or int(before["active"]):
                    count += 1
                    t.update(v)
                    entries.append(v["heads"] - (v["aliases"] if form["compact"] else 0))
            assert count == row["count"] == int(by_key[k]["programs"])
            assert 130 * sum(entries) == row["physical"]
            assert 130 * max(entries) == row["peak"] == int(by_key[k]["peak_bytes"])
            assert all(v == row["raw"][name] for name, v in t.items())
            compare(d["added"]["page"], max(0, t[l + "total"]) * u * scale)
            compare(d["added"]["overstore"], max(0, t["fast_overstore"]) * m * scale)
            assert t["head_visits"] == t["fast_heads"] + t["cold"]
            assert row["exposure"]["extra exits"] == t["fast_heads"]
            if form["compact"]:
                compare(d["ceiling"]["append"], t["aliases"] * (11 * u + 17 * m) * scale)
                assert row["prepared_short"] == t["raw_spill"] + t["old_holes"] - t["aliases"]
        print(l, len(group), "ledgers, handoff volumes, heads, exposure, high and low cases agree")

    def key(k):
        return (
            -min(v[k]["gain"] for v in costs.values()),
            max(v[k]["peak"] for v in costs.values()),
            k,
        )

    ordered = sorted(by_key, key=key)
    assert ordered == [v["key"] for v in ranks]
    distinct = {}
    for k in ordered:
        distinct.setdefault(by_key[k]["strategy"], k)
    assert distinct == c["leaders"]
    a, b, third = list(distinct.values())[:3]
    high = lambda k: min(v[k]["high"] for v in costs.values())
    choose = [a, b]
    if (-key(third)[0] > 0 and key(third)[0] - key(a)[0] <= 0.025) or high(third) > max(
        high(a), high(b)
    ):
        choose.append(third)
    assert choose == c["picked"]
    print(len(ordered), "prices,", len(distinct), "families, choices", *choose)
    for k in choose:
        print(
            k,
            by_key[k]["programs"],
            "Programs, weaker increment",
            round(-key(k)[0], 8),
            "ms, high",
            round(high(k), 8),
            "ms",
        )


if __name__ == "__main__":
    report()
