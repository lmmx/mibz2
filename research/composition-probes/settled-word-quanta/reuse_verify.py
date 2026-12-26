"""F32. Cross-check all costs and witnesses from the receipts alone."""

from __future__ import annotations

import argparse
import json
from collections import Counter

from lab import FLAGS, RUST, digest
from prices import ANCHOR, X1, prices, wall
from reuse_check import PAIRS, check_log, file, read
from reuse_trial import MODES, ROOT, tree
from spill_prices import MISS
from stage import AOT
from tail_counts import ALL


def check_builds():
    builds = [json.loads(s) for s in (ROOT / "arms.jsonl").read_text().splitlines()]
    assert len(builds) == 6
    assert len({a["binary"] for a in builds}) == 6
    for arm in MODES:
        for l in FLAGS:
            (a,) = [x for x in builds if x["src"] == tree(arm, "code").name and x["layout"] == l]
            assert (
                not a["observe"]
                and a["rustc"] == RUST
                and a["flags"] == (FLAGS[l] + " " + AOT).strip()
            )
            assert a["lock"] == digest(ROOT.parent.parent / "i9/Cargo.lock")
            r = read(f"outside-{arm}-{l}.json")
            assert r["binary"] == a["binary"] and r["arm"] == arm and r["layout"] == l
            assert len(r["symbols"]) == 43
            for k, v in r["symbols"].items():
                assert v["same"] == (not k.endswith("::edited_length"))
                assert not v["same"] or v["parent"] == v["current"]


def guard(c, l, s):
    trips = read(f"trips-{l}.json")
    other = read(f"trips-{'J' if l == 'D' else 'D'}.json")
    assert trips[s] == other[s] and trips["sha"] == other["sha"]
    q = trips[s].copy()
    assert q["success"] == (117 if s == "train" else 116)
    assert q["guard"] == q["boundary"] + q["full"] + q["insert"]
    assert q["alpha"] == 256 * q["success"] and q["seek"] == 4 * q["success"]
    q["locate"] = 4 * q["seek"]
    assert len(c["returns"]) == c["edges"]
    maximum = Counter()
    seen = set()
    for edge, fee in c["returns"].items():
        dest = edge.split(".")[0].split(">")[-1]
        if fee > 0:
            maximum[dest] = max(maximum[dest], fee)
        seen.add(dest)
    assert len(seen) == c["sites"] == 49
    assert maximum.keys() == c[s]["loops"].keys()
    extra = 0
    for h, d in c[s]["loops"].items():
        trips = q[d["event"]]
        assert d["delta"] == maximum[h] and d["trips"] == trips
        assert d["issues"] == trips * d["delta"]
        extra += d["issues"]
    assert extra == c[s]["recurring"]
    extra += q["success"] * (max(0, c["initial"]) + max(0, len(c["final"]) - len(c["control"])))
    assert extra == c[s]["charge"]
    free = 12 * (q["guard"] + q["success"])
    assert free == c[s]["reserve"]
    return max(0, extra - free)


def total(paths, freq):
    return sum(paths[k]["ops"] * n for k, n in freq.items())


def body(c, arm, l, s, p):
    original = read("../f30/editor.json")[l]["paths"]
    q = Counter(p["counts"])
    out = c[s]
    rep = Counter(out["repeats"])
    n = Counter(out["normal"])
    skipped = Counter(out["skipped"])
    qty = q["rows"] - q["taken"]
    assert n["row"] == qty and skipped["row"] == q["taken"]
    hits = n + skipped
    assert hits == Counter(read(f"../f30/body-{s}.json")[l]["all"]["freq"])
    assert total(original, skipped) == q["caller_" + l] + 30 * skipped["row"]
    assert total(original, n) == out["prior"]
    assert total(c["normal"], n) == out["body"]
    assert total(c["new"], rep) == out["other"]
    assert out["current"] == out["body"] + out["other"]
    if arm == "PriorZero":
        assert rep == Counter(alias=q["taken"])
        limit = 26 * qty + 6 * q["programs"]
        for a in ("copy", "skip"):
            for b in ("zero", "one", "many"):
                helpers = c["helpers"]
                cell = c["normal"][a + "-" + b]
                assert cell["ops"] == sum(helpers[x]["ops"] for x in (a, b, "visit"))
    else:
        assert rep["enter"] + rep["stop"] + rep["group_start"] == qty
        assert rep["repeat"] + rep["finish"] + rep["group_take"] == q["taken"]
        assert rep["group_start"] == rep["group_fail"]
        factor = 7 if arm == "NextZero" else 14
        limit = (8 + factor) * qty + q["rows"] + (5 if arm == "NextZero" else 9) * q["programs"]
    direct = sum(
        c["new"][k]["ops"] * v for k, v in rep.items() if k in ("enter", "stop", "group_start")
    )
    retained = out["body"] - out["prior"] + direct
    repeat = out["other"] - direct - 30 * q["taken"]
    remaining = sum(p["slots"].values()) - p["slots"]["earlier"] - limit
    assert limit == out["ordinary_budget"] and remaining == out["repeat_budget"]
    assert retained == out["ordinary"] and repeat == out["repeat"]
    assert (out["current"] - total(original, hits) + q["caller_" + l]) == retained + repeat
    return dict(normal=max(0, retained - limit), repeat=max(0, repeat - remaining))


def verify(arm, final):
    t = read(arm.lower() + "-static.json")
    assert not t["verified"] and not t["qualifies"]
    passed = True
    assert {(c["layout"], c["split"]) for c in t["cells"]} == {
        (l, s) for l in FLAGS for s in ("train", "held")
    }
    for c in t["cells"]:
        l, s = c["layout"], c["split"]
        F = read(f"../f31/{s}.json")[l][arm]
        r = read("expected-wikidata.json")["total"][s][arm]
        assert F["counts"]["taken"] == r["reuse_saved"]
        assert c["read"] == 1 - r["charged"] / r["output"] and c["read"] == F["read"]
        assert c["products"] == 1 - (r["before"] + r["poly_mul"]) / r["stock"] == F["products"]
        issues = body(read(f"paths-{arm}-{l}.json"), arm, l, s, F)
        issues["guard"] = guard(read(f"guard-{arm}-{l}.json"), l, s)
        assert c["issues"] == issues
        rates = prices(l)
        scale = X1 / 1e6 / r["output"]
        paid = F["added"] + rates["issue"] * sum(issues.values()) * scale
        credit = F["removed"]
        assert abs(c["added"] - paid) < 1e-8 and c["removed"] == credit
        high = (1 - MISS) * sum(F["exposure"].values()) * rates["miss"] * scale
        amount = ANCHOR - wall(credit, paid)
        assert abs(c["total"] - amount) < 1e-8 and c["predicted"] == F["gain"]
        assert c["parent"] == F["parent"]
        assert abs(c["gain"] - amount + F["parent"]) < 1e-8
        assert abs(c["high"] - ANCHOR + wall(credit, paid + high) + F["parent"]) < 1e-8
        assert abs(c["stress"] - ANCHOR + wall(0.9 * credit, 1.25 * paid)) < 1e-8
        assert c["gain"] <= F["gain"] + 1e-8
        okay = amount > max(0, F["parent"]) and F["products"] >= c["raw"]
        assert c["eligible"] == okay
        passed &= okay
    assert t["screen"] == passed
    print(
        arm,
        "central",
        passed,
        *(
            round(min(c["gain"] for c in t["cells"] if c["split"] == s), 8)
            for s in ("train", "held")
        ),
    )
    if not final:
        return
    item = read("decision.json")[arm]
    assert item["verified"] and item["qualifies"] == passed and item["cells"] == t["cells"]
    proof = read("exact.json")[arm]
    assert proof == read(arm.lower() + "-exact.json")[arm]
    assert len(proof["streams"]) == 10
    builds = set()
    for pair in PAIRS:
        for l in FLAGS:
            lines = file(arm, l, pair).read_text().splitlines()
            builds.add(check_log(arm, l, pair, lines, proof)["binary"])
    assert len(builds) == 4
    other = Counter()
    for name in ALL[1:-1]:
        other.update(proof["streams"][name]["extra"])
    assert item["other"] == other and other["programs"] == 2930
    print(
        arm,
        "4 x 5681 blocks, 4095 Programs, 425 mutations. External",
        other["reuse_saved"],
        "of",
        other["reuse_rows"],
        "commands",
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--final", action="store_true")
    args = p.parse_args()
    check_builds()
    for arm in MODES:
        verify(arm, args.final)
