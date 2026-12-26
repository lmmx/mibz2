"""F32. Apply actual compiler changes to the pre-registered F31 rows."""

from __future__ import annotations

import argparse
import json
from collections import Counter

from lab import FLAGS
from prices import ANCHOR, X1, prices, wall
from reuse_trial import MODES, ROOT
from spill_prices import MISS
from tail_counts import ALL


def read(name):
    return json.loads((ROOT / name).read_bytes())


def score(arm, l, s):
    q = read("expected-wikidata.json")["total"][s][arm]
    item = read(f"../f31/{s}.json")[l][arm]
    baseline = read(f"../f27/base-{s}.json")[l]["before"]
    # A second calculation directly from the pre-edit script delta.
    assert item["parent"] == baseline["estimate"]
    assert item["counts"]["products"] == -q["poly_mul"]
    assert item["counts"]["taken"] == q["reuse_saved"]
    assert item["counts"]["output"] == q["output"] == baseline["output"]
    assert item["read"] == baseline["read"] == 1 - q["charged"] / q["output"]
    assert (
        item["products"] == 1 - (q["before"] + q["poly_mul"]) / q["stock"] >= baseline["products"]
    )
    symbols = read(f"outside-{arm}-{l}.json")["symbols"]
    changed = [k for k, v in symbols.items() if not v["same"]]
    assert len(changed) == 1 and changed[0].endswith("::interval_rle::edited_length")
    assert len(symbols) == 43
    body = read(f"paths-{arm}-{l}.json")[s]
    pre = read(f"guard-{arm}-{l}.json")[s]
    assert pre["reserve"] == body["reserve"] == item["slots"]["earlier"]
    assert body["debit"] == sum(body["excess"].values())
    issues = dict(guard=pre["extra"], **body["excess"])
    assert all(v >= 0 for v in issues.values())
    rates = prices(l)
    scale = X1 / q["output"] / 1e6
    step = rates["issue"] * scale
    cpu = {k: v * step for k, v in issues.items()}
    debit = sum(cpu.values())
    rm = item["removed"]
    ad = item["added"] + debit
    further = (1 - MISS) * sum(item["exposure"].values()) * rates["miss"] * scale

    def value(paid):
        return ANCHOR - wall(rm, paid)

    assert abs(value(item["added"] + further) - item["parent"] - item["high"]) < 1e-9
    total = value(ad)
    gain = total - item["parent"]
    assert gain <= item["gain"] + 1e-9
    # Convert the gap to zero incremental advantage back to issue slots,
    # for sensitivity only. Both prices use the same overlap transform.
    headroom = rm - ad - (baseline["removed"] - baseline["added"])
    assert (headroom > 0) == (gain > 0)
    extra = int(headroom / step)
    if extra > 0:
        assert value(ad + extra * step) >= item["parent"] - 1e-9
        assert value(ad + (extra + 1) * step) <= item["parent"] + 1e-9
    return dict(
        layout=l,
        split=s,
        arm=arm,
        read=item["read"],
        products=item["products"],
        raw=baseline["products"],
        issues=issues,
        cpu=cpu,
        removed=rm,
        added=ad,
        predicted=item["gain"],
        total=total,
        parent=item["parent"],
        gain=gain,
        high=value(ad + further) - item["parent"],
        more=extra,
        stress=ANCHOR - wall(0.9 * rm, 1.25 * ad),
        eligible=gain > 0 and total > 0,
    )


def decision(arm, final):
    cells = [score(arm, l, s) for s in ("train", "held") for l in FLAGS]
    passed = all(c["eligible"] for c in cells)
    if final:
        proof = read("exact.json")[arm]
        assert set(proof["streams"]) == set(ALL)
        totals = Counter()
        for s in ALL[1:-1]:
            r = proof["streams"][s]
            totals.update(r["extra"])
            assert (
                r["extra"]["reuse_saved"]
                == read(f"expected-{s}.json")["total"][s][arm]["reuse_saved"]
            )
        assert totals["programs"] == 2930
    else:
        totals = None
    result = dict(
        arm=arm,
        cells=cells,
        screen=passed,
        verified=final,
        qualifies=passed and final,
        other=totals,
    )
    for c in cells:
        print(
            arm,
            c["split"],
            c["layout"],
            sum(c["issues"].values()),
            *(f"{c[k]:+.7f}" for k in ("predicted", "gain", "high", "stress", "total")),
            c["more"],
            flush=True,
        )
    return result


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", choices=MODES, nargs="+", default=MODES)
    p.add_argument("--final", action="store_true")
    args = p.parse_args()
    if args.final:
        assert list(args.arm) == list(MODES)
    report = {}
    for arm in args.arm:
        item = decision(arm, args.final)
        report[arm] = item
        if not args.final:
            (ROOT / f"{arm.lower()}-static.json").write_text(
                json.dumps(item, sort_keys=True, indent=1) + "\n"
            )
        else:
            before = read(arm.lower() + "-static.json")
            assert (
                before["cells"] == item["cells"]
                and before["screen"] == item["screen"]
                and not before["verified"]
            )
    if args.final:
        (ROOT / "decision.json").write_text(json.dumps(report, sort_keys=True, indent=1) + "\n")
