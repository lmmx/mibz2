"""F29. Charge producer and consumer changes at the exact admissions of each policy."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from pathlib import Path

from admission import total
from batch_screen import extra_paths
from direct_checks import estimates
from lab import FLAGS
from page_lowering import relocate
from page_routes import parse
from page_screen import cost, get
from prices import ANCHOR, X1, Ledger, wall
from spill_prices import MISS
from spill_trial import MODES, REF, ROOT
from tail_counts import ALL


def preparation(base, trial, actual, raw):
    freq = actual["setup"]
    old, new = base["setup"]["paths"], trial["setup"]["paths"]
    ops = {k: v["ops"] - old[k]["ops"] for k, v in new.items()}
    assert set(old) == set(ops)
    for k in old:
        assert new[k]["calls"] == old[k]["calls"]
    starts = [v for k, v in ops.items() if k.startswith("entry_")]
    assert len(starts) == 4 and set(freq) <= set(old) | {"entry"}
    extra = Counter()
    extra["entry"] = freq["entry"] * max(0, *starts)
    for key, n in freq.items():
        if key != "entry":
            extra[key] = max(0, ops[key] - 5 * key.startswith("hole")) * n
    # A newly admitted raw short had no original hole. The six-issue
    # allocation in F28 must also cover the former empty iteration.
    # The final epilogue was already part of the original loop.
    extra["physical"] = raw["raw_spill"] * max(0, old["hole"]["ops"] - 6)
    total = Counter()
    for key, x in trial["temporary"].items():
        n = freq.get(key, 0)
        assert key in ("hole", "hole_end") and x["multi"] == 4
        total.update(staged=n, read=x["read"] * n, write=x["write"] * n, multiple=n * x["multi"])
    assert total["staged"] == actual["raw"]["short_heads"]
    return dict(delta=ops, excess=extra, temporary=total, ops=sum(extra.values()))


def stem(base, trial, actual, split):
    assert trial["same"]["settled::group::page"] and trial["same"]["settled::exact"]
    assert trial["same"]["Program::record"]
    assert trial["same"]["interval_rle::edited_length"] == (trial["arm"] == "Heads1024")
    before = cost(base["paths"], actual["paths"])
    after = cost(trial["paths"], actual["paths"])
    assert before == after and before["stat"]["calls"] == actual["raw"]["exact_calls"]
    assert trial["marked"] == base["marked"]
    assert trial["emit"]["alternatives"] == base["emit"]["alternatives"]

    def stock(row):
        loop = row["emit"]["stock"]
        return {**loop, "code": relocate(parse(loop["code"]))}

    assert stock(trial) == stock(base)
    for k, f in trial["emit"]["hops"].items():
        x = base["emit"]["hops"][k]
        assert f["ops"] == x["ops"] and f["helpers"] == x["helpers"]
        assert len(f["calls"]) == len(x["calls"])
    other = trial["other"]
    assert other["crc"] == base["other"]["crc"]
    debit = extra_paths(
        base["other"], other, total(estimates(split), "u16_try"), Counter(actual["raw"])
    )
    return dict(page=before["stat"], costs=debit, ops=sum(debit.values()))


def score(trial, split, editor, verified):
    l = trial["layout"]
    arm = trial["arm"]
    prediction = get("f29/expected-wikidata.json")["total"][split][arm]
    costs = get("f28/prices.json" if split == "train" else "f29/held.json")[l][arm]
    base = get("f26/control.json")[l][REF]
    assert costs["count"] == prediction["volume"]["active"]
    assert costs["reads"] == prediction["read"] and costs["products"] == prediction["products"]
    assert costs["prepared_short"] == prediction["raw"]["short_heads"]
    assert costs["raw"]["fast_heads"] == prediction["raw"]["promoted"]
    t = stem(base, trial, prediction, split)
    q = preparation(base, trial, prediction, costs["raw"])
    capture = get(f"f29/{arm.lower()}-capture.json")[l][split]["price"]
    assert capture["credited"] == capture["covered"]
    extra = Counter(stem=t["ops"], setup=q["ops"], capture=capture["debit"], editor=editor)
    assert min(extra.values()) >= 0
    b = Ledger(prediction["volume"]["bytes"], l)
    assert b.output == get(f"f18/control-{split}.json")[l]["output"]
    rates = b.rates
    scale = X1 / b.output / 1e6
    cpu = {k: v * scale * rates["issue"] for k, v in extra.items()}
    stack = q["temporary"]
    for k, r in (("read", "hot"), ("write", "copy")):
        cpu["extra_" + k] = stack[k] * rates[r] * scale
    debit = sum(cpu.values())
    rm = costs["removed"]
    ad = costs["added"] + debit
    last = sum(costs["exposure"].values()) * rates["miss"] * scale
    further = stack["staged"] * rates["miss"] * scale

    def quote(extra):
        return ANCHOR - wall(rm, ad + extra) - costs["canonical"]

    gain = quote(0)
    result = ANCHOR - wall(rm, ad)
    assert gain <= costs["gain"] + 1e-8
    assert (
        abs(
            ANCHOR
            - wall(rm, costs["added"] + (1 - MISS) * last)
            - costs["canonical"]
            - costs["high"]
        )
        < 1e-9
    )
    # The ordinary hit and pre-application route changed in OmitPair.
    # Keep an optimistic ceiling for rejection. Never qualify a bound.
    bound_only = arm == "OmitPair"
    eligible = (
        not bound_only
        and min(costs["reads"], costs["products"]) >= 0.20
        and result > 0
        and gain > 0
    )
    return dict(
        arm=arm,
        layout=l,
        split=split,
        binary=trial["binary"],
        work=prediction["volume"],
        raw=costs["raw"],
        read=costs["reads"],
        products=costs["products"],
        page=t,
        producer=q,
        capture=capture,
        issues=extra,
        extra=cpu,
        debit=debit,
        removed=rm,
        added=ad,
        control=costs["canonical"],
        paper=costs["gain"],
        gain=gain,
        total=result,
        high=quote((1 - MISS) * last),
        temporary_high=quote((1 - MISS) * last + further),
        stress=ANCHOR - wall(0.9 * rm, 1.25 * ad),
        bound_only=bound_only,
        eligible=eligible,
        verified=verified,
    )


def run(data, partial, upper):
    if not partial:
        assert not upper and set(data) == set(FLAGS)
        proof = get("f29/exact.json")
        assert set(proof) == set(MODES)
        old = get("f26/exact.json")["S64"]
        for arm, r in proof.items():
            assert set(r["streams"]) == set(ALL) and r["cases"] == old["cases"]
            for key, v in r["streams"].items():
                assert v["ref"] == old["streams"][key]["ref"]
            assert all(arm in d for d in data.values())
    cells = []
    for l, arms in data.items():
        for arm, row in arms.items():
            assert row["arm"] == arm and row["layout"] == l
            for split in ("train", "held"):
                editor = 0
                if arm == "OmitPair" and not upper:
                    editor = get("f29/editor.json")[l][split]["debit"]
                cells.append(score(row, split, editor, not partial))
    decision = {}
    if not partial:
        for arm in MODES:
            rows = [r for r in cells if r["arm"] == arm]
            assert len(rows) == 4 and all(r["verified"] for r in rows)
            decision[arm] = dict(
                survive=all(r["eligible"] for r in rows),
                weakest=min(r["gain"] for r in rows),
                held=min(r["gain"] for r in rows if r["split"] == "held"),
            )
    return dict(cells=cells, decision=decision, editor_pending=upper)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--partial", type=Path)
    p.add_argument("--upper", action="store_true")
    a = p.parse_args()
    d = json.loads((a.partial or ROOT / "routes.json").read_bytes())
    print(json.dumps(run(d, bool(a.partial), a.upper), indent=1, sort_keys=True))
