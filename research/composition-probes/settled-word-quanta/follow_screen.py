"""F35. Charge full page instructions, non-page regressions and temporary traffic."""

from __future__ import annotations

import argparse
import json
from collections import Counter

from follow_patch import REF
from follow_prep import get
from follow_trial import MODES, ROOT
from lab import FLAGS
from prices import ANCHOR, X1, prices, wall


def vectors(s):
    ops = dict(row.split(" ", 1) for row in s["body"])
    v = {}
    for k, p in s["paths"].items():
        if k.startswith("entry"):
            continue
        a = [ops[x] for x in p["pcs"]]
        loads = sum(",YMMWORD PTR [" in x for x in a)
        writes = sum("YMMWORD PTR [" in x for x in a) - loads
        stack = sum("YMMWORD PTR [rsp" in x for x in a)
        v[k] = dict(read=loads * 32, write=writes * 32, stack=stack * 32)
    return v


def additions(arm, l, s, meta, prod):
    setup = prod["splits"][s]
    current = vectors(prod["current"])
    base = vectors(get("f26/control.json")[l][REF]["setup"])
    extra = Counter()
    for k, row in current.items():
        key = k.split("_")[0]
        old_key = key if key in ("new", "hole", "retained") else "small"
        ref = base[old_key + ("_end" if k.endswith("_end") else "")]
        growth = {j: row[j] - ref[j] for j in row}
        assert min(growth.values()) >= 0
        if key == "new" or key == "retained":
            assert set(growth.values()) == {128}, (arm, l, k, growth)
            n = get("f26/prepare.json")[s].get(k, 0)
            extra.update({j: count * n for j, count in growth.items()})
        else:
            assert not any(growth.values()), (k, growth)
    assert extra["read"] == 128 * (meta["made"] - meta["lower"])
    # Without instrumenting branch outcomes further, allow a change
    # entering and leaving every exact-128 or edited medium record.
    extra["medium_changes"] = 2 * setup["prepare"]["small"]["other"]
    if arm == "Look8":
        mix = get(f"f34/events-{s}.json")["options"][arm]["mix"]
        extra["last_wide"] = sum(
            n
            for k, n in mix.items()
            if k.startswith("exit7/") and k != "exit7/0/empty" and k.endswith("/empty")
        )
    return extra


def check(arm, l, s, final):
    outside = get(f"f35/outside-{arm}-{l}.json")
    names = {v["unit"] for v in outside["symbols"].values() if not v["same"]}
    assert names == {"page", "grow", "capture", "prepare", "seal-4dd996a5", "seal-9ec0438d"}
    assert outside["reference"] == get("f26/control.json")[l][REF]["binary"]
    whole = get(f"f34/events-{s}.json")
    q = whole["options"][arm]["meta"]
    src = whole["source"]
    old = get(f"f34/prices-{s}.json")[l][arm]
    baseline = get(f"f27/base-{s}.json")[l]["before"]
    assert old["parent"] == baseline["estimate"]
    cfg = get(f"f35/paths-{arm}-{l}.json")["splits"][s]
    prod = get(f"f35/prep-{arm}-{l}.json")
    assert prod["sealer"]["binary"] == outside["binary"]
    assert q["pieces"] == q["long_pieces"] + q["short_pieces"]
    assert src["attempted"] <= 2 * src["medium"]
    assert old["charge"]["added"]["source slot"] > 0
    r = prices(l)
    scale = X1 / src["output"] / 1e6
    more = additions(arm, l, s, q, prod)
    ops = Counter(prod["splits"][s]["fees"])
    # Only retire the charge corresponding to the paid consumer,
    # even if the new paths were cheaper than the original ones.
    ops["test"] = max(cfg["cost"], 0) - cfg["proposed"]
    assert cfg["proposed"] == sum(old["consumer"].values())
    assert cfg["series"] - cfg["control"] == cfg["cost"] - old["issues"]
    assert abs(old["charge"]["added"]["decode"] - cfg["proposed"] * r["issue"] * scale) < 1e-10
    extras = {k: r["issue"] * n * scale for k, n in ops.items()}
    extras.update(
        extra_load=more["read"] * r["hot"] * scale,
        extra_store=more["write"] * r["copy"] * scale,
        # Include out-of-line variable copy work in addition to
        # instructions, data and descriptor reads. Every large
        # piece is at most 111 bytes.
        library=(q["short_pieces"] * r["inline"] + q["long_pieces"] * 2 * r["copy64"]) * scale,
        new_branches=0.60 * (more["medium_changes"] + more["last_wide"]) * r["miss"] * scale,
    )
    rm = old["removed"]
    ad = old["added"] + sum(extras.values())

    def score(debit):
        return ANCHOR - wall(rm, ad + debit) - old["parent"]

    gain = score(0)
    total = ANCHOR - wall(rm, ad)
    serial = old["serial"] - old["forecast"]
    # Reconstruct serial x1 debit using the actual hop histogram.
    from prices import op

    worst = (
        sum(
            q.get("samples_" + k, 0) * op("rand_hop_" + k + "_" + size)
            for k, size in zip(("l1", "l2", "l3"), ("32k", "128k", "1m"), strict=True)
        )
        * scale
    )
    slow = worst - old["charge"]["added"]["links"]
    assert abs(ANCHOR - wall(rm, old["added"] + slow) - old["parent"] - old["serial"]) < 1e-8
    assert serial <= 0
    miss = (
        (sum(old["exposure"].values()) + more["medium_changes"] + more["last_wide"])
        * r["miss"]
        * scale
    )
    actual = get("f35/expected-wikidata.json")["total"][s][arm]
    assert q["candidate_count"] == actual["candidate_count"]
    assert src["active"] == actual["active"]
    assert old["read"] == 1 - actual["charged"] / src["output"]
    assert old["products"] == 1 - actual["before"] / actual["stock"]
    if final:
        check = get("f35/exact.json")[arm]
        assert check["streams"]["wikidata"]["rows"] == 431
        for mode in ("portable", "aot"):
            lines = (ROOT / f"{arm.lower()}-{l.lower()}-{mode}.txt").read_text().splitlines()
            assert len(lines) == 15 and check["cases"] in lines[-1]
    passed = min(total, gain) > 0 and min(old["read"], old["products"]) >= 0.2
    return dict(
        arm=arm,
        layout=l,
        split=s,
        binary=outside["binary"],
        total=total,
        read=old["read"],
        products=old["products"],
        old=old["parent"],
        forecast=old["forecast"],
        delta=gain,
        removed=rm,
        added=ad,
        source=prod["splits"][s],
        extra=more,
        ops=ops,
        costs=extras,
        path=cfg,
        serial=score(slow),
        high=score(0.4 * miss),
        stress=ANCHOR - wall(0.9 * rm, 1.25 * ad),
        eligible=passed and final,
        verified=final,
        passes=passed,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=MODES, default=MODES)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--final", action="store_true")
    args = p.parse_args()
    result = {}
    for arm in args.arm:
        scores = []
        for l in args.layout:
            for s in ("train", "held"):
                z = check(arm, l, s, args.final)
                scores.append(z)
                print(
                    arm,
                    l,
                    s,
                    *(
                        f"{z[j]:+.6f}"
                        for j in ("forecast", "delta", "total", "high", "serial", "stress")
                    ),
                    z["eligible"],
                    flush=True,
                )
        worst = min(v["delta"] for v in scores if v["split"] == "train")
        result[arm] = dict(
            cells=scores,
            range_hit=-0.70 <= worst <= -0.05,
            sign_hit=all(v["delta"] < 0 for v in scores),
            survived=all(v["eligible"] for v in scores),
        )
    if set(args.arm) == set(MODES) and set(args.layout) == set(FLAGS):
        (ROOT / ("decision.json" if args.final else "static.json")).write_text(
            json.dumps(result, indent=1, sort_keys=True) + "\n"
        )
