"""F23. Predict and require a byte-exact replay of every cell and every page event."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from functools import cache

import batch
from control import TRAIN, rows
from direct_checks import SAME
from geometry import Trace
from group_work import table
from handoff_counts import INPUTS
from lab import FLAGS, HOME, digest
from page_bounds import cost_block, partition
from page_trial import MODES, REF, ROOT, label

ALL = (*INPUTS[:-1], "c01", INPUTS[-1])
NEW = {
    "window_open": "launched",
    "window_clamp": "clamp",
    "window_reuse": "reused",
    "window_negative": "relative_negative",
    "window_negative_mark": "action_negative",
}


@cache
def control(corpus):
    path = HOME / batch.label(REF, "aot", "D") / (corpus + ".tsv")
    if corpus == "c01":
        manifests = [json.loads(s) for s in (ROOT / "control-c01.jsonl").read_text().splitlines()]
        assert len(manifests) == 4 and all(digest(path) == m["rows"] for m in manifests)
    else:
        receipt = json.loads((ROOT.parent / "f20/first-exact.json").read_bytes())
        assert digest(path) == receipt["Range"]["streams"][corpus]["ref"]
    orig = rows(corpus)
    ref = table(path)
    expected = {}
    for a, r in zip(orig, ref, strict=True):
        assert all(a[k] == r[k] for k in SAME)
        if not r["emit"]:
            continue
        t = Trace.read(a, corpus, "D")
        e = cost_block(partition(t, r), 64)
        assert e["launched"] + e["reused"] == r["views"]
        assert e["clamp"] <= r["clamp"]
        expected[r["i"]] = Counter({k: int(e[v]) for k, v in NEW.items()})
    return ref, expected


def project(inputs):
    result = {}
    for split in inputs:
        key = "wikidata" if split in ("train", "held") else split
        ref, expected = control(key)
        summary = Counter()
        for r in ref:
            if not r["open"] or (key == "wikidata" and (r["open"] <= TRAIN) != (split == "train")):
                continue
            summary.update(programs=1, active=r["emit"], logical=r["views"])
            if not r["emit"]:
                assert r["actions"] == r["output_read"] == 0
                summary.update(
                    fallback_mul=r["poly_mul"],
                    fallback_words=r["seed_words"],
                    fallback_bytes=r["seed_bytes"],
                )
            summary.update(expected.get(r["i"], {}))
        assert summary["window_open"] + summary["window_reuse"] == summary["logical"]
        if key == "wikidata":
            old = json.loads((ROOT.parent / f"f21/{split}.json").read_bytes())["windows"]["64"]
            assert summary["active"] == old["programs"]
            for k, v in NEW.items():
                assert summary[k] == old[v]
        result[split] = summary
    return result


def verify(arm, pair, l):
    root = HOME / label(arm, pair, l)
    previous = HOME / batch.label(REF, pair, l)
    cases = root / "cases.tsv"
    exact = root / "exact.txt"
    assert cases.read_bytes() == (ROOT.parent / "f4/cases.tsv").read_bytes()
    results = {}
    for key in ALL:
        ref, expected = control("wikidata" if key == "wikidata-x4" else key)
        trial = root / (key + ".tsv")
        old = previous / trial.name
        totals = Counter()
        a = table(old)
        b = table(trial)
        assert len(ref) * (4 if key == "wikidata-x4" else 1) == len(a) == len(b)
        assert digest(trial) in exact.read_text()
        for i, (r, u) in enumerate(zip(a, b, strict=True)):
            assert r["i"] == u["i"] == i
            d = expected.get(i % len(ref), Counter())
            assert not r.keys() & NEW.keys()
            for field in r.keys() | u.keys() | d.keys():
                assert u[field] == r[field] + d[field], (
                    arm,
                    pair,
                    l,
                    key,
                    i,
                    field,
                    u[field],
                    r[field],
                    d[field],
                )
            totals.update(d)
        results[key] = dict(rows=len(a), ref=digest(old), sha=digest(trial), extra=totals)
    assert results["wikidata-x4"]["extra"] == {
        k: 4 * v for k, v in results["wikidata"]["extra"].items()
    }
    return dict(streams=results, exact=digest(exact), cases=digest(cases))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--verify", action="store_true")
    p.add_argument("--arm", nargs="+", choices=MODES, default=list(MODES))
    p.add_argument("--pair", nargs="+", choices=("aot", "portable"), default=["aot", "portable"])
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    names = ["train", "held", *ALL[1:-1]]
    p.add_argument("--split", nargs="+", choices=names, default=names)
    a = p.parse_args()
    out = {}
    if a.verify:
        for arm in a.arm:
            group = [verify(arm, pair, l) for pair in a.pair for l in a.layout]
            assert all(v == group[0] for v in group)
            out[arm] = group[0]
        assert len({x["exact"] for x in out.values()}) == 1
    else:
        out = project(a.split)
    print(json.dumps(out, sort_keys=True, indent=2))
