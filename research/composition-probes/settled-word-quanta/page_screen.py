"""F23. Price the full-page path mix and apply the preregistered bounds."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from functools import cache
from pathlib import Path

from admission import total
from batch_screen import F13, extra_paths
from direct_checks import estimates
from handoff_screen import emit
from page_counts import ALL
from page_prices import rates
from page_routes import path_cost
from page_trial import MODES, REF, ROOT
from prices import ANCHOR, SHAPES, X1, Ledger, wall


@cache
def get(path):
    return json.loads((ROOT.parent / path).read_bytes())


@cache
def inputs(split):
    result = rates(split)
    if split == "train":
        assert result == get("f22/prices.json")
    return result


def cost(paths, counts):
    details = {}
    stat = Counter()
    for key, n in counts.items():
        if n == 0:
            continue
        kind, mode = key.rsplit("/", 1)
        band = (
            "enter"
            if kind == "enter"
            else "ordinary"
            if kind == "ordinary"
            else "head"
            if kind.endswith("/0")
            else "extension"
        )
        ops = path_cost(paths, key)
        v = details.setdefault(band + "/" + mode, Counter())
        v.update(
            total=n * ops,
            stack=n * path_cost(paths, key, "stack"),
            branches=n * path_cost(paths, key, "branches"),
        )
        v["calls"] += n * int(mode in ("guard", "short"))
    for v in details.values():
        stat.update(v)
    return dict(details=details, stat=stat)


def block(split, l, trial, verified):
    arm = trial["arm"]
    assert l == trial["layout"]
    control = get(f"f18/control-{split}.json")[l]
    ref = get("f17/routes.json")[l][REF]
    bounds = get(f"f21/{split}.json")
    paths = get(f"f21/routes-{split}.json")[l]
    counts = get(f"f21/mix-{split}.json")["counts"]
    assert bounds["windows"]["64"]["restarts"] == 0
    assert paths["binary"] == ref["binary"]
    old = cost(paths["paths"], counts)
    new = cost(trial["paths"], counts)
    assert all(old["stat"][k] == paths["convention"][k] for k in ("total", "stack", "branches"))
    assert old["stat"]["calls"] == new["stat"]["calls"] == bounds["old"]["exact_calls"]
    expected = get("f20/expected.json")["Range"][split]["work"]
    assert expected["read"] == bounds["old"]["output_read"] + expected["stock"]
    # F21 deliberately counts active pages. The carried-fact
    # producer can also speculate before a subsequent refusal.
    (work,) = [v for v in F13 if v["split"] == split]
    failed = work["counts"]["poly_mul"] - bounds["old"]["poly_mul"]
    assert failed >= 0
    assert expected["mul_before"] == bounds["old"]["poly_mul"] + failed + expected["stock_mul"]
    assert expected["mul_before"] == work["work"]["mul"]
    read = 1 - expected["read"] / expected["baseline"]
    products = 1 - expected["mul_before"] / expected["baseline_mul"]
    other = trial["other"]
    assert other["crc"] == ref["crc"]
    debit = Counter(extra_paths(ref, other, total(estimates(split), "u16_try"), work["counts"]))
    mix = get("f20/mix.json")[split]
    outer = get("f20/emit.json")[l][REF]
    assert outer["binary"] == ref["binary"]
    before = emit(REF, outer, mix)
    after = emit(REF, trial["emit"], mix)
    debit["emit"] = sum(max(0, v - before["detail"][k]) for k, v in after["detail"].items())
    observed = old["stat"]["total"] - new["stat"]["total"]
    row = inputs(split)[l][arm]
    paper = row["raw"]["ops"]
    debit["shortfall"] = max(0, paper - observed)
    over = sum(debit.values())
    ledger = Ledger(control["output"], l)
    charge = ledger.rates["issue"] * over * X1 / ledger.output / 1e6
    rm = row["combined"]["removed"]
    ad = row["combined"]["added"] + charge
    saving = ANCHOR - wall(rm, ad)
    gain = saving - row["control"]
    assert gain <= row["delta"] + 1e-9
    if verified:
        x = get("f23/expected.json")[split]
        assert x["window_open"] == bounds["windows"]["64"]["launched"]
        assert x["window_reuse"] == bounds["windows"]["64"]["reused"]
        assert x["active"] == expected["active"] and x["programs"] == expected["programs"]
        assert x["fallback_mul"] == failed
    return dict(
        fallback_mul=failed,
        arm=arm,
        layout=l,
        split=split,
        binary=trial["binary"],
        previous=old,
        current=new,
        before=before,
        after=after,
        real_ops=observed,
        paper_ops=paper,
        penalties=debit,
        debit=charge,
        read=read,
        products=products,
        control=row["control"],
        paper=row["delta"],
        removed=rm,
        added=ad,
        total=saving,
        gain=gain,
        stress=ANCHOR - wall(0.9 * rm, 1.25 * ad),
        verified=verified,
        eligible=bool(verified and min(read, products) >= 0.2 and min(gain, saving) > 0),
    )


def run(routes, partial):
    if not partial:
        manifest = get("f23/exact.json")
        assert manifest.keys() == MODES.keys() and routes.keys() == SHAPES.keys()
        old = get("f20/first-exact.json")["Range"]
        for arm, v in manifest.items():
            assert set(v["streams"]) == set(ALL) and v["cases"] == old["cases"]
            assert all(v["streams"][k]["ref"] == x["ref"] for k, x in old["streams"].items())
    cells = []
    for layout, r in routes.items():
        if not partial:
            assert r.keys() == MODES.keys()
        for arm, t in r.items():
            assert arm == t["arm"]
            for split in ("train", "held"):
                cells.append(block(split, layout, t, not partial))
    if partial:
        return cells
    assert len(cells) == 12
    decision = {}
    for arm in MODES:
        z = [v for v in cells if v["arm"] == arm]
        for v in z:
            (ref,) = [
                r
                for r in cells
                if r["arm"] == "W64" and r["layout"] == v["layout"] and r["split"] == v["split"]
            ]
            v["above_window"] = v["gain"] - ref["gain"]
        eligible = all(v["eligible"] for v in z)
        lead = arm == "W64" or all(v["above_window"] > 0 for v in z)
        decision[arm] = dict(
            eligible=eligible,
            lead=lead,
            survive=eligible and lead,
            weakest=min(v["gain"] for v in z),
        )
    return dict(decision=decision, cells=cells)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--partial", type=Path)
    a = p.parse_args()
    r = json.loads((a.partial or ROOT / "routes.json").read_bytes())
    print(json.dumps(run(r, bool(a.partial)), indent=1, sort_keys=True))
