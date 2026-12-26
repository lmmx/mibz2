"""F22. Independent arithmetic from signed F21 counts through the pre-build order."""

import csv
import json
import math

from prices import COMPOSITION_OVERLAP_ALPHA as ALPHA
from prices import EFF, X1, R, prices

P = R / "f22"


def adjusted(value):
    return value * EFF * 0.4 * (1 - ALPHA if value > 0 else 1)


def near(a, b, tol=1e-8):
    assert math.isclose(a, b, abs_tol=tol), (a, b)


def check():
    baseline = json.loads((R / "f18/control-train.json").read_bytes())
    counts = json.loads((R / "f21/mix-train.json").read_bytes())["agg"]
    strict = json.loads((R / "f21/strict-train.json").read_bytes())["observed"]
    data = json.loads((P / "prices.json").read_bytes())
    chosen = json.loads((P / "choice.json").read_bytes())
    with (P / "rank.tsv").open() as f:
        table = list(csv.DictReader(f, delimiter="\t"))
    ids = [r["id"] for r in table]
    assert len(set(ids)) == len(ids) == 50
    assert {v["id"] for v in table if v["choice"] == "build"} == set(chosen)
    assert all(float(x["D delta"]) >= float(y["D delta"]) for x, y in zip(table, table[1:]))
    score = {}
    no_mask = {}
    for l, rows in data.items():
        assert rows.keys() == set(ids)
        q = prices(l)
        base = baseline[l]["cells"]["Offset"]
        n = base["removed"] - base["added"]
        scale = X1 / baseline[l]["output"] / 1e6
        u = scale * q["issue"]
        for row in table:
            k = row["id"]
            v = rows[k]
            actions = v["raw"]
            old = sum(actions["removed"].values())
            new = sum(actions["added"].values())
            b = sum(actions["bytes"].values())
            cycles = sum(actions["cycles"].values())
            changes = actions["shifts"]
            assert min(old, new, b, cycles, changes) >= 0 and old - new == actions["ops"]
            lower = old * u * 0.85
            paid = u * (new + cycles * 3) + scale * (b * q["hot"] + changes * q["miss"] * 0.6)
            full = adjusted(n + lower - paid)
            increment = full - adjusted(n)
            near(v["free_ms"], old * u * 0.4 * EFF)
            near(v["total"], full)
            near(v["delta"], increment)
            near(v["cost"]["added"], paid)
            near(v["cost"]["removed"], lower)
            near(
                v["high"],
                adjusted(n + lower - paid - scale * changes * q["miss"] * 0.4) - adjusted(n),
            )
            near(
                v["stress"],
                adjusted(0.9 * (base["removed"] + lower) - 1.25 * (base["added"] + paid)),
            )
            for field, amount in (
                ("free x4 ms", v["free_ms"]),
                ("cost x1 cpu ms", paid),
                (l + " delta", increment),
                (l + " total", full),
            ):
                near(float(row[field]), amount, 5.1e-7)
            if k in chosen:
                page = strict["pages"]
                entry = counts["enter/again"]
                ext = strict["group_actions"]
                rest = counts["head/again"] + counts["extend/again"]
                fail = counts["head/guard"] + counts["extend/guard"]
                debit = 4 * entry + strict["head_read"] + 8 * fail
                if k == "W64":
                    debit += ext
                elif k == "LB64":
                    debit += 2 * entry + 4 * page + ext
                elif k == "TB64":
                    debit += 2 * entry + 10 * page + 2 * ext
                else:
                    raise ValueError(k)
                assert old == 6 * rest + {"W64": 0, "LB64": 4, "TB64": 6}[k] * ext
                assert new == debit and cycles == entry and not changes and not b
            score.setdefault(k, []).append(increment)
            no_mask.setdefault(k, []).append(
                adjusted(n + lower - paid + u * actions["added"].get("window mask", 0))
                - adjusted(n)
            )
    rebuilt = []
    for candidates in ({"basic"}, {"cursor"}, {"whole", "span", "end"}):
        allowed = [k for k, v in data["D"].items() if v["family"] in candidates]
        rebuilt.append(max(allowed, key=lambda k: min(score[k])))
    assert rebuilt == chosen
    print("50 variants, both layouts, all component charges and totals reproduced")
    print("selected", *chosen)
    for k in chosen:
        print(k, "%.6f" % min(score[k]))
    alt = max(no_mask, key=lambda k: min(no_mask[k]))
    print("without non-u16 address charge", alt, "%.6f" % min(no_mask[alt]))


if __name__ == "__main__":
    check()
