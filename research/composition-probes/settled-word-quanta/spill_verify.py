"""F29. Recalculate all margins and pressures without using spill_screen."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from hashlib import sha256

from lab import FLAGS, RUST
from prices import ANCHOR, X1, prices, wall
from spill_prices import MISS
from spill_trial import MODES, ROOT
from tail_counts import ALL


def read(file):
    return json.loads((ROOT / file).read_bytes())


def totals():
    for arm in MODES:
        n = Counter()
        high = 0
        for corpus in ALL[1:-1]:
            t = read("expected-" + corpus + ".json")["total"][corpus][arm]
            n.update(t["volume"])
            n.update(writes=t["raw"]["promoted"])
            high += int(t["raw"]["promoted"] > 100_000)
        assert n["programs"] == 2930 and high == 8
        print(
            arm,
            n["active"],
            "of",
            n["programs"],
            n["writes"],
            "short stores",
            round(1 - n["read"] / n["bytes"], 6),
            round(1 - n["products"] / n["old_products"], 6),
        )


def exact(arm, final):
    key = arm.lower()
    proof = read(key + "-exact.json")[arm]
    if final:
        assert proof == read("exact.json")[arm]
    else:
        assert arm == MODES[0] and proof == read("heads1024-d.json")[arm]
    assert set(proof["streams"]) == set(ALL)
    assert proof["cases"] == sha256((ROOT.parent / "f4/cases.tsv").read_bytes()).hexdigest()
    old = read("../f26/exact.json")["S64"]
    assert old["cases"] == proof["cases"]
    n = Counter()
    for stream, r in proof["streams"].items():
        assert r["ref"] == old["streams"][stream]["ref"]
        assert r["rows"] == old["streams"][stream]["rows"]
        n.update(blocks=r["rows"], programs=r["extra"]["programs"])
    assert n == dict(blocks=5681, programs=4095)
    for pair in ("aot", "portable"):
        for l in FLAGS:
            lines = (ROOT / f"{key}-{l.lower()}-{pair}.txt").read_text().splitlines()
            assert len(lines) == 16
            code = json.loads(lines[0])
            assert code["layout"] == l and code["observe"] and code["rustc"] == RUST
            assert "298 logical stop" in lines[1] and "12 raw or edit" in lines[1]
            assert "4095" in lines[2] and "4096" in lines[2]
            assert "2989 assignments" in lines[3] and "452 assignments" in lines[4]
            for line, corpus in zip(lines[5:-1], ALL, strict=True):
                expected = proof["streams"][corpus]
                assert f"blocks={expected['rows']} programs={expected['extra']['programs']}" in line
                assert "direct_workers=10 public=ok" in line
            assert lines[-1].endswith(
                "valid=24 errors=401 refusals=402 budget_queries=198 " + proof["cases"]
            )
    print(arm, n["blocks"], "blocks and", n["programs"], "Programs in each of four checks")


def check(arm, final):
    exact(arm, final)
    static = read(arm.lower() + "-static.json")
    rows = static["cells"]
    assert {(t["layout"], t["split"]) for t in rows} == {
        (l, s) for l in FLAGS for s in ("train", "held")
    }
    verified = []
    for q in rows:
        assert arm == q["arm"] and not q["verified"]
        l, s = q["layout"], q["split"]
        p = read("held.json" if s == "held" else "../f28/prices.json")[l][arm]
        unit = prices(l)
        v = q["work"]
        assert v["active"] == p["count"]
        assert (
            q["read"] == 1 - v["read"] / v["bytes"]
            and q["products"] == 1 - v["products"] / v["old_products"]
        )
        assert q["read"] == p["reads"] and q["products"] == p["products"]
        assert q["capture"]["credited"] == q["capture"]["covered"]
        assert q["issues"]["stem"] == 0
        assert not q["issues"]["editor"] or q["bound_only"]
        assert q["bound_only"] == (arm == MODES[1])
        scale = X1 / v["bytes"] / 1e6
        n = p["prepared_short"]
        stack = q["producer"]["temporary"]
        assert stack == dict(staged=n, read=128 * n, write=144 * n, multiple=4 * n)
        other = (
            sum(q["issues"].values()) * unit["issue"] + n * (128 * unit["hot"] + 144 * unit["copy"])
        ) * scale
        assert abs(q["debit"] - other) < 1e-9
        assert abs(p["added"] + other - q["added"]) < 1e-9 and p["removed"] == q["removed"]
        exposure = sum(p["exposure"].values())
        for stat, miss in (
            ("gain", 0),
            ("high", (1 - MISS) * exposure),
            ("temporary_high", (1 - MISS) * exposure + n),
        ):
            want = (
                ANCHOR
                - wall(p["removed"], p["added"] + other + miss * unit["miss"] * scale)
                - p["canonical"]
            )
            assert abs(want - q[stat]) < 1e-9
        assert q["paper"] == p["gain"] and q["gain"] <= q["paper"]
        assert q["gain"] > 0 or (arm == MODES[1] and l == "J" and s == "train")
        ok = (
            not q["bound_only"]
            and q["gain"] > 0
            and q["total"] > 0
            and min(q["read"], q["products"]) >= 0.2
        )
        assert q["eligible"] == ok
        if final:
            decision = read("decision.json")
            assert {**q, "verified": True} in decision["cells"]
        verified.append(ok)
    assert all(verified) == (arm == MODES[0])
    if final:
        assert decision["decision"][arm]["survive"] == all(verified)
    print(
        arm,
        "static pass" if all(verified) else "reject",
        "minimum x4 advantage",
        *(round(min(q["gain"] for q in rows if q["split"] == s), 8) for s in ("train", "held")),
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--first", action="store_true")
    a = p.parse_args()
    totals()
    for arm in MODES[:1] if a.first else MODES:
        check(arm, not a.first)
