"""Compare F26 pages and preparations separately, holding all other gates fixed."""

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
from page_screen import cost, get
from prices import ANCHOR, SHAPES, X1, Ledger, wall
from tail_counts import ALL
from tail_prices import quote
from tail_trial import MODES, REF, ROOT


@cache
def inputs(split):
    result = quote(split)
    if split == "train":
        assert result == get("f25/prices.json")
    return result


def setup(before, after, split):
    freq = get("f26/prepare.json")[split]
    assert before.keys() == after.keys()
    d = {k: v["ops"] - before[k]["ops"] for k, v in after.items()}
    start = {k: v for k, v in d.items() if k.startswith("entry_")}
    assert set(start) == {"entry_reuse", "entry_tape", "entry_head", "entry_head_tape"}
    delta = {k: v for k, v in d.items() if k not in start}
    assert set(delta) == {s + e for s in ("hole", "small", "retained", "new") for e in ("", "_end")}
    charged = {k: freq.get(k, 0) * max(v, 0) for k, v in delta.items()}
    charged["entry"] = max(0, *start.values()) * freq["entry"]
    assert set(freq) <= charged.keys()
    return dict(
        ops=d,
        detail=charged,
        total=sum(charged.values()),
        forecast=max(delta.values()) <= 5 and max(start.values()) <= 6,
    )


def change(before, after):
    delta = {k: v["ops"] - before[k]["ops"] for k, v in after.items()}

    def group(match):
        p = [v for k, v in delta.items() if match(k) and k.endswith("/again")]
        return [min(p), max(p)]

    return dict(
        short=delta["ordinary/again"],
        head=group(lambda k: "/0/" in k),
        first=group(lambda k: "/1/" in k),
        later=group(lambda k: any(f"/{n}/" in k for n in (2, 3, 4))),
        lines=[after[f"exit0/{n}/again"]["ops"] for n in range(5)],
        short_slots=after["ordinary/again"]["ops"],
    )


def block(split, l, trial, verified):
    arm = trial["arm"]
    assert l == trial["layout"]
    control = get(f"f18/control-{split}.json")[l]
    ref = get("f17/routes.json")[l][REF]
    bounds = get(f"f21/{split}.json")
    paths = get(f"f21/routes-{split}.json")[l]
    counts = get(f"f21/mix-{split}.json")["counts"]
    base = get("f26/control.json")[l][REF]
    assert paths["binary"] == ref["binary"] == base["binary"]
    assert base["exact"] == trial["exact"] and base["marked"] == trial["marked"]
    assert base["paths"] == paths["paths"]
    old = cost(paths["paths"], counts)
    new = cost(trial["paths"], counts)
    assert all(old["stat"][k] == paths["convention"][k] for k in ("total", "stack", "branches"))
    assert old["stat"]["calls"] == new["stat"]["calls"] == bounds["old"]["exact_calls"]
    expected = get("f26/expected.json")[arm][split]
    assert expected == get("f26/primary.json")[arm][split]
    body = expected["work"]
    assert body["heads"] == body["active_heads"]
    assert body["heads"] + body["active"] == sum(get("f26/prepare.json")[split].values())
    assert body["active"] == get("f26/prepare.json")[split]["entry"]
    (work,) = [v for v in F13 if v["split"] == split]
    assert body["mul"] == work["work"]["mul"]
    assert body["speculative"] == work["counts"]["poly_mul"] - bounds["old"]["poly_mul"]
    read = expected["read"]
    products = expected["products"]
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
    producer = setup(base["setup"]["paths"], trial["setup"]["paths"], split)
    paths_delta = change(paths["paths"], trial["paths"])
    row = inputs(split)[l][arm]
    paper = row["raw"]["fast"]
    written = row["raw"]["setup"]
    debit["page_shortfall"] = max(0, paper - observed)
    debit["setup_shortfall"] = max(0, producer["total"] - written)
    ledger = Ledger(control["output"], l)
    charge = ledger.rates["issue"] * sum(debit.values()) * X1 / ledger.output / 1e6
    rm = row["combined"]["removed"]
    ad = row["combined"]["added"] + charge
    saving = ANCHOR - wall(rm, ad)
    gain = saving - row["control"]
    assert gain <= row["delta"] + 1e-9
    return dict(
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
        paper_setup=written,
        setup=producer,
        loops=paths_delta,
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
        manifest = get("f26/exact.json")
        assert manifest.keys() == MODES.keys() and routes.keys() == SHAPES.keys()
        old = get("f23/w64-exact.json")["W64"]
        (c00,) = {
            x["rows"]
            for x in map(json.loads, (ROOT / "control-c00.jsonl").read_text().splitlines())
        }
        for arm, v in manifest.items():
            assert set(v["streams"]) == set(ALL) and v["cases"] == old["cases"]
            assert all(v["streams"][k]["ref"] == x["ref"] for k, x in old["streams"].items())
            assert v["streams"]["c00"]["ref"] == c00
            expected = get("f26/expected.json")[arm]
            for k, record in v["streams"].items():
                want = Counter()
                for s in (
                    ["train", "held"] * (4 if k.endswith("-x4") else 1)
                    if k.startswith("wikidata")
                    else [k]
                ):
                    want.update(expected[s]["changes"])
                assert record["extra"] == dict(want)
    cells = []
    for l, r in routes.items():
        if not partial:
            assert r.keys() == MODES.keys()
        for arm, t in r.items():
            assert arm == t["arm"]
            for split in ("train", "held"):
                cells.append(block(split, l, t, not partial))
    if partial:
        return cells
    assert len(cells) == 12
    decision = {}
    for arm, mode in MODES.items():
        z = [v for v in cells if v["arm"] == arm]
        eligible = all(v["eligible"] for v in z)
        lead = True
        if all(mode):
            for v in z:
                singles = [
                    r["gain"]
                    for r in cells
                    if r["arm"] != arm and r["layout"] == v["layout"] and r["split"] == v["split"]
                ]
                assert len(singles) == 2
                v["above_singles"] = v["gain"] - max(singles)
                lead &= v["above_singles"] > 0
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
