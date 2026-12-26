"""F20. Charge observed instruction overruns and apply the registered terminal rule."""

from __future__ import annotations

import argparse
import json
from collections import Counter

from admission import total
from batch_screen import F13, OBS, cost, extra_paths
from direct_checks import estimates
from handoff import MODES, NUMBERS, REF, ROOT
from handoff_counts import INPUTS
from prices import ANCHOR, SHAPES, X1, Ledger, wall
from tile_control import count_cost
from tile_prices import quote


def body(shape, c, z, carry):
    lead = shape["prefix"]
    gap = shape["post"]
    prefix = (
        c["marked"] * shape["base"]
        + c["ordinary64_before"] * lead["enter"]
        + c["initial_groups"] * lead["slope"]
    )
    inner = c["marked"] * shape["enter"] + c["actions"] * shape["jump"]
    post = c["chunks_1_spans"] * gap["enter"] + c["post_groups"] * gap["slope"]
    close = c["marked"] * shape["tail"]
    unmarked = 0
    if carry:
        unmarked = z["unmarked"] * (shape["base"] + shape["tail"])
        unmarked += z["unmarked_groups"] * lead["slope"] + z["unmarked_runs"] * lead["enter"]
    return dict(
        prefix=prefix,
        inner=inner,
        post=post,
        close=close,
        unmarked=unmarked,
        total=prefix + inner + post + close + unmarked,
    )


def emit(arm, e, counts):
    charges = Counter()
    observed = Counter()
    look = {
        "marked": "four" if arm == REF else "frame",
        "none": "none",
        "unmarked": "frame" if arm == "Carry" else "stock",
        "zero": "stock" if arm == REF else "none",
    }
    for source, n in counts["paths"].items():
        if source == "start":
            key = source
        else:
            kind, mode = source.split("/")
            key = kind + "/" + look[mode]
        assert e["alternatives"][key] == 1
        row = e["hops"][key]
        charges[key] += n * row["ops"]
        observed.update(
            calls=len(row["calls"]) * n, helpers=row["helpers"] * n, stack=row["stack"] * n
        )
    return dict(detail=charges, stats=observed, total=sum(charges.values()))


def spelling(split, ref, new):
    (work,) = [r for r in F13 if r["split"] == split]
    hist = OBS[split]["histogram"]
    acc = Counter()
    for label, n in hist.items():
        if not n:
            continue
        site, k = label.split("/", 1)
        if k == "packed":
            k = "ordinary"
        delta = cost(new["paths"][site], k) - cost(ref["paths"][site], k)
        acc[site] += n * max(0, delta)
    # The surviving old CRC body is only invoked on a missing window
    # with real marks. Require an unchanged fallback in these builds.
    assert new["crc"] == ref["crc"]
    t = total(estimates(split), "u16_try")
    acc.update(extra_paths(ref, new, t, work["counts"]))
    return acc


def score(arm, l, split, routes, outer, mix, verified=False):
    ref = routes[REF]
    new = routes[arm]
    carry = arm == "Carry"
    for k in (REF, arm):
        assert k == routes[k]["arm"] and l == routes[k]["layout"]
        assert outer[k]["binary"] == routes[k]["geometry"]["binary"]
    assert ref["old"] == new["old"]
    assert outer[REF]["stock"]["ops"] == outer[arm]["stock"]["ops"] == 27
    fn = "runs" if split == "train" else "held"
    c = json.loads((ROOT.parent / f"f18/{fn}.json").read_bytes())["counts"]
    control = json.loads((ROOT.parent / f"f18/control-{split}.json").read_bytes())[l]
    z = mix["stat"]
    expected = json.loads((ROOT / "expected.json").read_bytes())[arm][split]
    x = expected["changes"]
    assert c["actions"] == x["frame_marks"] and x["frame_fallback_marks"] == 0
    assert x["frame_fallback"] == z["unmarked"] * (not carry)
    assert c["marked"] == x["frame_tiles"] - x["frame_unmarked"]
    assert z["programs"] == expected["work"]["active"]
    book = Ledger(control["output"], l)
    scale = X1 / book.output / 1e6
    rate = book.rates
    cell = quote(c, book, control)[NUMBERS[arm]]
    if split == "train":
        a = json.loads((ROOT.parent / "f19/prices.json").read_bytes())[l][NUMBERS[arm]]
        assert a == cell
    old = count_cost(ref["old"]["arcs"], c)
    assert old == control["ops"]
    bounded = body(new["current"], c, z, carry)
    before = emit(REF, outer[REF], mix)
    after = emit(arm, outer[arm], mix)
    # On unmarked tiles, Range and Compact use exactly the old stock
    # routine. Only Carry changes their body. Retire at most the ordinary
    # loop count, with zero for the scalar terminal tails, short or empty.
    stock = int(carry) * z["retired_steps"] * outer[REF]["stock"]["ops"]
    observed = old["total"] - bounded["total"] + before["total"] - after["total"] + stock
    paper = cell["issue_budget"]
    minimum = 2 * x["frame_compact"]
    other = spelling(split, ref["geometry"], new["geometry"])
    excess = max(minimum, paper - observed)
    assert excess >= 0
    no_stock = max(minimum, paper - observed + stock) - excess
    init = 8 * z["programs"] * rate["zero"]
    # Keep the existing amortised prefix copy on marked tiles. Add
    # one full copy for every extra unmarked prefix in Carry.
    copy = x["frame_unmarked"] * max(64 * rate["copy"], rate["copy64"])
    debit = (rate["issue"] * (excess + sum(other.values())) + init + copy) * scale
    rm = cell["exposure"]["removed"]
    ad = cell["exposure"]["added"] + debit
    control_gain = control["cells"][REF]["now"]
    saving = ANCHOR - wall(rm, ad)
    gain = saving - control_gain
    no_credit = ANCHOR - wall(rm, ad + no_stock * scale * rate["issue"]) - control_gain
    assert gain <= cell["delta"] + 1e-9 and no_credit <= gain + 1e-9
    return dict(
        arm=arm,
        layout=l,
        split=split,
        previous=old,
        current=bounded,
        outer_control=before,
        outer_trial=after,
        outer_delta=after["total"] - before["total"],
        stock=stock,
        paper_ops=paper,
        real_ops=observed,
        min_ops=minimum,
        overrun_ops=excess,
        spelling=other,
        extra_copy_ns=copy,
        init_ns=init,
        debit=debit,
        removed=rm,
        added=ad,
        paper=cell["delta"],
        control=control_gain,
        total=saving,
        gain=gain,
        no_stock_credit=no_credit,
        stress=ANCHOR - wall(0.90 * rm, 1.25 * ad),
        read=expected["read_saving"],
        products=expected["poly_saving"],
        verified=verified,
        eligible=bool(
            verified
            and saving > 0
            and gain > 0
            and min(expected["read_saving"], expected["poly_saving"]) >= 0.20
        ),
    )


def all_scores(routes, outer, counts, partial=False):
    assert routes.keys() == outer.keys()
    if not partial:
        exact = json.loads((ROOT / "exact.json").read_bytes())
        first = json.loads((ROOT / "first-exact.json").read_bytes())
        assert exact["Range"] == first["Range"]
        assert routes.keys() == SHAPES.keys() and exact.keys() == MODES.keys()
        for a in MODES:
            assert exact[a]["cases"] == first["Range"]["cases"]
            assert set(exact[a]["streams"]) == set(INPUTS)
            for name, record in exact[a]["streams"].items():
                assert record["ref"] == first["Range"]["streams"][name]["ref"]
    cells = []
    for l, r in routes.items():
        assert r.keys() == outer[l].keys()
        if not partial:
            assert set(r) == {REF, *MODES}
        for split, m in counts.items():
            for arm in MODES:
                if arm in r:
                    cells.append(score(arm, l, split, r, outer[l], m, not partial))
    if partial:
        return cells
    assert len(cells) == 12
    decision = {}
    for arm in MODES:
        group = [z for z in cells if z["arm"] == arm]
        for z in group:
            (base,) = [
                v
                for v in cells
                if v["layout"] == z["layout"] and v["split"] == z["split"] and v["arm"] == "Range"
            ]
            z["above_range"] = z["gain"] - base["gain"]
        eligible = all(z["eligible"] for z in group)
        lead = arm == "Range" or all(z["above_range"] > 0 for z in group)
        decision[arm] = dict(
            eligible=eligible,
            preferred=eligible and lead,
            held_min=min(z["gain"] for z in group if z["split"] == "held"),
        )
    return dict(cells=cells, decision=decision)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--routes", default=ROOT / "routes.json")
    p.add_argument("--emit", default=ROOT / "emit.json")
    p.add_argument("--mix", default=ROOT / "mix.json")
    p.add_argument("--partial", action="store_true")
    a = p.parse_args()
    data = []
    for path in (a.routes, a.emit, a.mix):
        with open(path) as f:
            data.append(json.load(f))
    print(json.dumps(all_scores(*data, partial=a.partial), sort_keys=True, indent=2))
