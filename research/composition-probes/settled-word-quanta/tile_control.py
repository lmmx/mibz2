"""F18c. Keep the original forecasts and charge the previously implicit mixed path."""

from __future__ import annotations

import argparse
import json

from admission import total
from batch import MODES, REF
from direct_checks import estimates
from prices import ANCHOR, SHAPES, X1, Ledger, wall
from seal_prices import Direct, price
from tile_geometry import ROOT
from tile_routes import DIRECT

ARCHIVE = json.loads((ROOT / "f18/routes.json").read_bytes())
PRIOR = json.loads((ROOT / "f17/static.json").read_bytes())
FIRST = json.loads((ROOT / "f13/prices.json").read_bytes())


def count_cost(arcs, c):
    a = arcs["jump"]
    t = arcs["last"]
    p = arcs["prefix"]
    prefix = (
        p["base"] * c["marked"]
        + p["enter"] * c["ordinary64_before"]
        + p["slope"] * c["initial_groups"]
    )
    body = (
        a["base"] * (c["actions"] - c["marked"])
        + a["enter"] * (c["chunks_1_spans"] - c["terminal_runs"])
        + a["slope"] * (c["post_groups"] - c["terminal_post_groups"])
    )
    last = (
        t["base"] * c["marked"]
        + t["enter"] * c["terminal_runs"]
        + t["slope"] * c["terminal_post_groups"]
    )
    return dict(prefix=prefix, body=body, last=last, total=prefix + body + last)


def previous(arm, l, split, book, rows):
    if arm in MODES:
        (r,) = [x for x in PRIOR if x["arm"] == arm and x["layout"] == l and x["split"] == split]
        return r["removed"], r["added"], r["corrected"]
    (r,) = [x for x in FIRST if x["arm"] == arm and x["layout"] == l and x["split"] == split]
    cost = price(book, Direct(arm[0], arm[1]), rows)["cost"]
    return cost["removed"], cost["added"] + sum(r["debits"].values()), r["corrected"]


def project(split, l, c):
    ref = ARCHIVE[l]["reference"]
    low, high, last = ref["previous"]
    assert (low, high) == (27, 28)
    a = ref["arcs"]
    actual = count_cost(a, c)
    extra = dict(
        lookahead=(c["actions"] - c["marked"]) * (a["jump"]["base"] - last),
        nonempty=c["chunks_1_spans"] * a["jump"]["enter"],
        post=c["post_groups"] * (high - low),
    )
    # Exact match after keeping pre-mark and collapse charges unchanged.
    prior = (
        actual["prefix"] + ref["tail"] * c["marked"] + last * c["actions"] + low * c["post_groups"]
    )
    assert actual["total"] == prior + sum(extra.values())
    rows = estimates(split)
    size = total(rows)["output"]
    book = Ledger(size, l)
    scale = X1 / size / 1e6
    charge = sum(extra.values()) * book.rates["issue"] * scale
    cells = {}
    for name in (*DIRECT, *MODES):
        rm, ad, old = previous(name, l, split, book, rows)
        assert abs(ANCHOR - wall(rm, ad) - old) < 1e-9
        now = ANCHOR - wall(rm, ad + charge)
        assert now <= old
        cells[name] = dict(
            old=old,
            added=ad + charge,
            removed=rm,
            correction=old - now,
            now=now,
            stress=ANCHOR - wall(0.90 * rm, 1.25 * (ad + charge)),
        )
    assert max(DIRECT, key=lambda k: cells[k]["now"]) == REF
    return dict(
        split=split,
        layout=l,
        output=size,
        old_ops=prior,
        ops=actual,
        extra=extra,
        debit_core=charge,
        cells=cells,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", choices=("train", "held"), default="train")
    a = p.parse_args()
    fn = "runs" if a.split == "train" else "held"
    counts = json.loads((ROOT / f"f18/{fn}.json").read_bytes())
    assert counts["split"] == a.split
    d = {l: project(a.split, l, counts["counts"]) for l in SHAPES}
    print(json.dumps(d, sort_keys=True, indent=2))
