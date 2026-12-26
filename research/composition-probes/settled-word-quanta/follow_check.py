"""F35. Bind pinned build logs, script projections and exact results."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from functools import cache
from hashlib import sha256

from follow_counts import compare
from follow_trial import MODES, ROOT, label, tree
from lab import FLAGS, HOME, RUST, digest
from stage import AOT
from tail_counts import ALL

PAIRS = ("aot", "portable")


def read(file):
    return json.loads((ROOT / file).read_bytes())


@cache
def expected(corpus):
    rows = read(f"expected-{corpus}.json")
    assert rows["reference"] == read("../f29/exact.json")["Heads1024"]["streams"][corpus]["ref"]
    return rows


def check_log(arm, l, pair, lines, r):
    meta = json.loads(lines[0])
    assert len(lines) == 15 and digest(ROOT.parent / "f4/cases.tsv") == r["cases"]
    assert meta["src"] == tree(arm, "verify", pair == "portable").name
    assert meta["observe"] and meta["rustc"] == RUST and meta["layout"] == l
    assert meta["flags"] == (FLAGS[l] + (" " + AOT if pair == "aot" else "")).strip()
    assert meta["lock"] == digest(ROOT.parent.parent / "i9/Cargo.lock")
    name = label(arm, pair, l)
    tests = [
        "pages 1357 assignments, 953 multi-view cases, 60520 clamped views, 128 high offsets, 70 full actions, 395 exact endings",
        "followers 80240 placements, 17670 matches, 2006 terminal and 3534 full joins",
        "exact boundaries 452 assignments, capacities, canaries and refusals",
    ]
    assert lines[1] == name + " edges " + tests[0]
    assert lines[2:4] == tests[1:]
    audit = tests[:]
    q = Counter()
    canonical = read("../f29/exact.json")["Heads1024"]["streams"]
    for x, c in zip(lines[4:14], ALL, strict=True):
        actual = r["streams"][c]
        assert actual["ref"] == canonical[c]["ref"]
        assert actual["rows"] == canonical[c]["rows"]
        prefix = f"{name} stream "
        assert x.startswith(prefix)
        msg = x[len(prefix) :]
        extra = Counter(actual["extra"])
        assert msg.startswith(f"exact blocks={actual['rows']} programs={extra['programs']} bytes=")
        assert msg.endswith(" direct_workers=10 public=ok")
        assert extra["fused"] == extra["fused_short"] + extra["fused_long"]
        assert extra["sample_rows"] >= extra["candidate_count"] >= extra["long_pieces"]
        assert extra["stores_long"] == -128 * extra["fused_long"]
        if c != "wikidata-x4":
            total = Counter()
            for split in expected(c)["total"].values():
                total.update(split[arm])
            for k, v in total.items():
                if k in extra or k in (
                    "fused",
                    "fused_long",
                    "fused_short",
                    "fused_bytes",
                    "sample_rows",
                    "candidate_count",
                ):
                    assert extra[k] == v, (c, k, v, extra[k])
            assert total["programs"] == extra["programs"] == expected(c)["programs"]
        else:
            assert "bytes=838800784" in msg and extra == {
                k: 4 * v for k, v in r["streams"]["wikidata"]["extra"].items()
            }
        audit.extend((msg, f"{c}: {actual['sha']}"))
        q.update(blocks=actual["rows"], programs=extra["programs"])
    assert q == dict(blocks=5681, programs=4095)
    assert (
        lines[-1]
        == name + " cases valid=24 errors=401 refusals=402 budget_queries=198 " + r["cases"]
    )
    assert sha256(("\n".join(audit) + "\n").encode()).hexdigest() == r["exact"]
    return meta


def file(arm, l, pair):
    return ROOT / f"{arm.lower()}-{l.lower()}-{pair}.txt"


def collect(arm, l, pair):
    raw = (HOME / f"f35-verify-{pair}.out").read_text().splitlines()
    tree0 = tree(arm, "verify", pair == "portable")
    (start,) = [
        i
        for i, v in enumerate(raw)
        if v.startswith("{") and json.loads(v)["src"] == tree0.name and json.loads(v)["layout"] == l
    ]
    lines = raw[start : start + 15]
    assert len(lines) == 15 and lines[-1].startswith(label(arm, pair, l) + " cases ")
    audit = compare(arm, pair, l, ALL)
    meta = check_log(arm, l, pair, lines, audit)
    assert meta["binary"] == digest(tree0 / f"target-{pair}-{l}/release/sq_driver")
    file(arm, l, pair).write_text("\n".join(lines) + "\n")
    print(arm, l, pair, meta["binary"][:16], audit["exact"][:16], flush=True)
    return audit


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", choices=MODES, nargs="+", default=MODES)
    p.add_argument("--layout", choices=FLAGS, nargs="+", default=list(FLAGS))
    p.add_argument("--pair", choices=PAIRS, nargs="+", default=PAIRS)
    args = p.parse_args()
    reports = {}
    for arm in args.arm:
        facts = [collect(arm, l, pair) for pair in args.pair for l in args.layout]
        assert all(f == facts[0] for f in facts)
        reports[arm] = facts[0]
        prefix = arm.lower()
        if len(facts) == 4:
            (ROOT / f"{prefix}-exact.json").write_text(
                json.dumps({arm: facts[0]}, sort_keys=True, indent=1) + "\n"
            )
        else:
            print(f"{len(facts)} of four cases checked", flush=True)
    if len(facts) == 4 and set(reports) == set(MODES):
        (ROOT / "exact.json").write_text(json.dumps(reports, sort_keys=True, indent=1) + "\n")
