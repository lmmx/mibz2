"""F17. Apply the frozen path correction to costs and perform both selection tests."""

from __future__ import annotations

import argparse
import json
from collections import Counter

from admission import total
from batch import MODES, REF, ROOT
from batch_prices import CENTRAL, HIGH, LOW, TRAIN, Form, baseline, quote
from direct_checks import estimates
from prices import ANCHOR, SHAPES, X1, Ledger, wall

HELD = json.loads((ROOT / "held.json").read_bytes())
OBS = json.loads((ROOT / "effects.json").read_bytes())
F13 = json.loads((ROOT.parent / "f13/FI-D-work.json").read_bytes())[REF]


def cost(paths, key, stat="ops"):
    if key in paths:
        return paths[key][stat]
    prefix, k = key.split("/")
    k = int(k)
    # The single-line arm skips the two-line loop entirely. The two
    # and four cases differ by one additional trip around that loop.
    assert k >= 5
    even = 4 - k % 2
    extra = (k - even) // 2
    one = paths[f"{prefix}/4"][stat] - paths[f"{prefix}/2"][stat]
    assert one >= 0
    return paths[f"{prefix}/{even}"][stat] + extra * one


def correct(arm, ref, trial, counts, rates):
    excess = Counter()
    actual = Counter()
    additional = Counter()
    for label, times in counts.items():
        phase, k = label.split("/", 1)
        if not times:
            continue
        test = arm == "Vector" or (arm == "Repeat" and phase == "repeat")
        hit = test and k == "packed"
        f = "ordinary" if k == "packed" else k
        g = "packed" if hit else f
        prior = ref["paths"][phase]
        new = trial["paths"][phase]
        extra_preamble = int(arm == "Repeat" and phase == "first") * 2
        if hit:
            budget = 7
        else:
            i = 8 if f == "ordinary" else int(f.split("/")[0][4:])
            budget = cost(prior, f) + 1 - i
        budget += 4 * int(test) + extra_preamble
        used = cost(new, g)
        delta = used - cost(prior, f)
        stack = cost(new, g, "stack") - cost(prior, f, "stack")
        if f == "ordinary":
            site = "pack" if hit else "ordinary"
        else:
            site = "head" if f.endswith("/0") else "continuation"
        excess[f"{phase} {site}"] += max(used - budget, 0) * times
        actual.update(
            tests=int(test) * times,
            hits=int(hit) * times,
            first=int(phase == "first") * times,
            baseline=times * cost(prior, f),
            charged=times * budget,
            observed=times * used,
            delta=times * delta,
            stack=times * stack,
            extra_stack=times * max(0, stack),
        )
        if used > budget:
            additional[f"{phase} {g}"] = used - budget
    assert actual["observed"] == actual["baseline"] + actual["delta"]
    assert sum(excess.values()) >= actual["observed"] - actual["charged"]
    actual["overruns"] = sum(excess.values())
    return excess, actual, additional


def extra_paths(ref, trial, t, work):
    """Never credit an unrelated improvement. Charge each partial width at a full rate."""

    def seeds(w):
        return [
            max(v["per_vector"] for v in w["seeds"] if bool(v["compares"]) == f)
            for f in (False, True)
        ]

    earlier = seeds(ref)
    now = seeds(trial)
    together = t["sq_vec129"]
    late = work["weighted_vectors"] - together
    assert late >= 0
    d = {
        "seed": max(0, now[0] - earlier[0]) * late,
        "joined": max(0, now[1] - earlier[1]) * together,
    }
    delta = [v["ops"] - z["ops"] for v, z in zip(trial["crc"], ref["crc"], strict=True)]
    assert len(delta) == 3
    d["regular"] = max(0, *delta[:2]) * (work["full64"] + work["initial64"])
    d["jump"] = max(0, delta[-1]) * work["jump64"]
    bands = dict(
        literal=t["sq_literal_bands"],
        short=t["sq_short_bands"] - t["scan_short"],
        swar=t["scan_short"],
        long=t["sq_long_bands"] - work["joined_words"],
        selected=work["joined_words"],
    )
    assert min(bands.values()) >= 0 and set(bands) == trial["insertion"].keys()
    for k, times in bands.items():
        d[k + " insert"] = max(0, trial["insertion"][k]["ops"] - ref["insertion"][k]["ops"]) * times
    return d


def score(arm, layout, split, paths):
    rows = estimates(split)
    base = baseline(rows, layout, split, 8)
    book = Ledger(base["output"], layout)
    data = TRAIN if split == "train" else HELD
    form = Form(arm)
    paper = quote(book, form, data, base, base)
    if split == "train":
        old = json.loads((ROOT.parent / "f16/prices.json").read_bytes())[layout][form.key]
        assert paper == old
    (fi,) = [r for r in F13 if r["split"] == split]
    f = paper["facts"]
    obs = OBS[split]
    d, a, extra = correct(arm, paths[REF], paths[arm], obs["histogram"], book.rates)
    assert [a["tests"], a["hits"]] == obs["totals"][arm] == [f["tests"], f["hits"]]
    assert a["first"] == base["views"]
    d.update(extra_paths(paths[REF], paths[arm], total(rows, "u16_try"), fi["counts"]))
    scale = X1 / base["output"] / 1e6
    debit = sum(d.values()) * book.rates["issue"] * scale
    miss = f["shifts"] * book.rates["miss"] * scale
    rm = base["cost"]["removed"] + paper["cost"]["removed"]
    add = base["cost"]["added"] + paper["cost"]["added"]
    assert abs(ANCHOR - wall(rm, add) - paper["total"]) < 1e-10
    add += debit

    def margin(miss_case):
        return ANCHOR - wall(rm, add + miss * (miss_case - CENTRAL)) - base["saved"]

    increment = margin(CENTRAL)
    saved = base["saved"] + increment
    assert increment <= paper["increment"] + 1e-10
    severity = ANCHOR - wall(0.90 * rm, 1.25 * add)
    # Stack accesses are counted in the instructions. Also price an
    # additional cycle on extra accesses as a separate sensitivity.
    severe_stack = (
        ANCHOR - wall(rm, add + a["extra_stack"] * book.rates["clk"] * scale) - base["saved"]
    )
    return dict(
        layout=layout,
        split=split,
        arm=arm,
        old=base["saved"],
        paper=paper["increment"],
        debits=dict(d),
        group_counts=a,
        max_overrun=max(extra.values(), default=0),
        debit=debit,
        stress=severity,
        stack_sensitive=severe_stack,
        removed=rm,
        added=add,
        increment=increment,
        corrected=saved,
        low=margin(LOW),
        high=margin(HIGH),
        break_even=CENTRAL + (paper["cost"]["removed"] - paper["cost"]["added"] - debit) / miss
        if miss
        else None,
        read=fi["read_saving"],
        products=fi["poly_saving"],
        static=(
            fi["read_saving"] >= 0.20 and fi["poly_saving"] >= 0.20 and saved > 0 and increment > 0
        ),
    )


def all_scores(routes, partial=False):
    cells = []
    for l, variants in routes.items():
        for split in ("train", "held"):
            for arm in MODES:
                if arm in variants:
                    cells.append(score(arm, l, split, variants))
    if partial:
        return cells
    assert set(routes) == set(SHAPES) and len(cells) == 12
    checks = json.loads((ROOT / "exact.json").read_bytes())
    selection = {}
    for arm in MODES:
        evidence = checks[arm]["streams"]
        assert (
            checks[arm]["cases"]
            == "ced3dccff72121dffb09be4d131889fd213b9bd00ecc9b573f5effb6d1243722"
        )
        assert len(evidence) == 7
        assert evidence["wikidata"]["ref"] == F13[0]["digest"]
        for key, i in (("tests", 0), ("hits", 1)):
            n = sum(OBS[s]["totals"][arm][i] for s in ("train", "held"))
            assert n == evidence["wikidata"][key] and 4 * n == evidence["wikidata-x4"][key]
        r = [v for v in cells if v["arm"] == arm]
        for v in r:
            (ref,) = [
                z
                for z in cells
                if z["split"] == v["split"] and z["layout"] == v["layout"] and z["arm"] == "Offset"
            ]
            v["over_offset"] = v["increment"] - ref["increment"]
        basic = all(v["static"] for v in r)
        wins = arm == "Offset" or all(v["over_offset"] > 0 for v in r)
        selection[arm] = dict(
            eligible=basic,
            use=basic and wins,
            floor=min(v["increment"] for v in r if v["split"] == "held"),
        )
    return dict(cells=cells, selection=selection)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--partial", action="store_true", help="No decision before complete evidence.")
    p.add_argument("--routes", default=ROOT / "routes.json")
    args = p.parse_args()
    with open(args.routes) as src:
        output = all_scores(json.load(src), args.partial)
    print(json.dumps(output, sort_keys=True, indent=2))
