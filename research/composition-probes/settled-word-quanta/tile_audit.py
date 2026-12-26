"""Recompute the F19 receipts by event count, including a second derivation of the shortlist."""

import csv
import json
from math import isclose

from prices import COMPOSITION_OVERLAP_ALPHA as ALPHA
from prices import EFF, X1, R, prices

P = R / "f19"


def match(a, b):
    assert isclose(a, b, abs_tol=1e-8), (a, b)


def adjust(z):
    return z * 0.4 * EFF * (1 - ALPHA if z > 0 else 1)


def main():
    x = json.loads((R / "f18/runs.json").read_bytes())["counts"]
    table = json.loads((P / "prices.json").read_bytes())
    ctrl = json.loads((R / "f18/control-train.json").read_bytes())
    chosen = json.loads((P / "choice.json").read_bytes())
    with (P / "rank.tsv").open() as f:
        order = list(csv.DictReader(f, delimiter="\t"))
    assert len(order) == 50 == len({r["id"] for r in order})
    assert all(float(a["weak"]) >= float(b["weak"]) for a, b in zip(order, order[1:]))
    seen = {}
    for row in order:
        i = row["id"]
        if row["eligible"] == "True" and min(float(row[k]) for k in "DJ") >= 0.02:
            seen.setdefault(row["policy"], i)
        for l in "DJ":
            q = table[l][i]
            work = q["raw"]
            v = prices(l)
            u = v["issue"]
            h = v["hot"]
            s = X1 / ctrl[l]["output"] / 1e6
            old = sum(work["old_ops"].values())
            new = sum(work["new_ops"].values())
            b = sum(work["bytes"].values())
            c = sum(work["cycles"].values())
            events = work["changes"]
            assert min(old, new, b, c, events) >= 0
            raw = s * u * old
            paid = s * (u * (new + 3 * c) + b * h + events * 0.60 * v["miss"])
            match(q["free_ms"], raw * 0.4 * EFF)
            match(q["cost"]["added"], paid)
            match(q["cost"]["removed"], 0.85 * raw)
            match(float(row["ceiling"]), q["free_ms"])
            match(float(row["charges"]), paid)
            base = ctrl[l]["cells"]["Offset"]
            net = base["removed"] - base["added"]
            expected = adjust(net + 0.85 * raw - paid)
            match(q["total"], expected)
            match(float(row[l]), expected - adjust(net))
            match(
                q["high"],
                adjust(net + 0.85 * raw - paid - s * events * 0.40 * v["miss"]) - adjust(net),
            )
            match(
                q["stress"],
                adjust(0.90 * (base["removed"] + 0.85 * raw) - 1.25 * (base["added"] + paid)),
            )
            if i in chosen.values():
                assert events == 0 and x["actions"] == x["bound_65535_marks"]
                a, t, m = x["actions"], x["marked"], x["programs"]
                # Compared with the three ranges in the assembly transcript:
                # 5 on interior lookahead, 10 on load and gap, 2 on factor.
                before = 17 * a - 5 * t
                after = 6 * a + 22 * t
                cycles = 4 * t
                requested = 8 * t
                if i == chosen["compact"]:
                    before += 218 * t
                    after += 61 * t
                    cycles += 6 * t
                    requested += 64 * t
                if i == chosen["carry"]:
                    before += 218 * (t - m)
                    after += 30 * t + 40 * x["empty"] + 10 * m
                    cycles += 3 * t
                    requested += 128 * t
                assert (old, new, b, c) == (before, after, requested, cycles)
    assert seen == chosen == {"ordinary": "41", "compact": "47", "carry": "48"}
    print("50 proposals, two layouts, all objectives and debits reproduced")
    for name, k in sorted(seen.items()):
        e = table["D"][k]
        print(
            k,
            name,
            "increment",
            round(e["delta"], 9),
            "full charged instruction difference",
            e["issue_budget"],
        )


if __name__ == "__main__":
    main()
