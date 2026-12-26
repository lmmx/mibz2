"""F26. Check source ranges, emitted lines, membership and all fallback costs per block."""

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
from lab import FLAGS, HOME, digest
from page_counts import ALL as PREVIOUS
from tail_census import decode
from tail_trial import MODES, REF, ROOT, label

ALL = (*PREVIOUS[:-1], "c00", PREVIOUS[-1])
ADD = {"extent_written", "extent_consumed", "indexed_lines"}


@cache
def control(corpus):
    path = HOME / batch.label(REF, "aot", "D") / (corpus + ".tsv")
    if corpus == "c00":
        records = [json.loads(s) for s in (ROOT / "control-c00.jsonl").read_text().splitlines()]
        assert len(records) == 4 and {x["rows"] for x in records} == {digest(path)}
    else:
        row = json.loads((ROOT.parent / "f23/w64-exact.json").read_bytes())["W64"]["streams"][
            corpus
        ]
        assert digest(path) == row["ref"]
    ref = table(path)
    hist = rows(corpus)
    for a, r in zip(hist, ref, strict=True):
        assert not ADD & r.keys() and all(a[key] == r[key] for key in SAME)
        if not r["emit"]:
            assert r["actions"] == r["group_actions"] == r["continuation64"] == 0
            continue
        v = decode(Trace.read(a, corpus, "D"), r)
        assert v.active.sum() == r["group_actions"]
        assert v.chunks.sum() == r["continuation64"]
        assert v.width.size == r["made_heads"] + r["unused_heads"]
    return hist, ref


def increments(r, arm):
    fields, loop = MODES[arm]
    return Counter(
        extent_written=fields * (r["made_heads"] + r["unused_heads"]),
        extent_consumed=fields * r["group_actions"],
        indexed_lines=loop * r["continuation64"],
    )


def project(corpus, arm):
    orig, ref = control("wikidata" if corpus in ("train", "held") else corpus)
    facts = Counter()
    q = Counter()
    for a, r in zip(orig, ref, strict=True):
        if not r["open"] or (
            corpus in ("train", "held") and (r["open"] <= TRAIN) != (corpus == "train")
        ):
            continue
        q.update(increments(r, arm))
        failed = not r["emit"]
        facts.update(
            programs=1,
            active=r["emit"],
            baseline=a["crc_bytes"],
            baseline_mul=8 * a["crc_steps"],
            read=r["output_read"] + failed * a["crc_bytes"],
            mul=r["poly_mul"] + 8 * failed * a["crc_steps"],
            speculative=r["poly_mul"] * failed,
            heads=r["made_heads"] + r["unused_heads"],
            active_heads=(r["made_heads"] + r["unused_heads"]) * r["emit"],
            sealed=r["final_words"],
            marked=r["group_actions"],
            lines=r["continuation64"],
        )
    if corpus in ("train", "held"):
        events = json.loads((ROOT.parent / f"f24/{corpus}.json").read_bytes())["counts"]
        prev = json.loads((ROOT.parent / "f20/expected.json").read_bytes())["Range"][corpus]["work"]
        assert prev["read"] == facts["read"] and prev["mul_before"] == facts["mul"]
        assert facts["active_heads"] == events["heads"] and facts["active"] == events["programs"]
        assert facts["marked"] == events["marked"] and facts["lines"] == events["lines"]
    return dict(
        changes=q,
        work=facts,
        read=1 - facts["read"] / facts["baseline"],
        products=1 - facts["mul"] / facts["baseline_mul"],
    )


def compare(arm, pair, l):
    root = HOME / label(arm, pair, l)
    other = HOME / batch.label(REF, pair, l)
    cases = root / "cases.tsv"
    receipt = root / "exact.txt"
    assert cases.read_bytes() == (ROOT.parent / "f4/cases.tsv").read_bytes()
    old = json.loads((ROOT.parent / "f23/w64-exact.json").read_bytes())["W64"]["streams"]
    streams = {}
    for corpus in ALL:
        actual = root / (corpus + ".tsv")
        before = other / actual.name
        ref = table(before)
        test = table(actual)
        _, base = control("wikidata" if corpus == "wikidata-x4" else corpus)
        if corpus in old:
            assert digest(before) == old[corpus]["ref"]
        assert len(test) == len(ref) == len(base) * (4 if corpus == "wikidata-x4" else 1)
        assert digest(actual) in receipt.read_text()
        extra = Counter()
        for i, (a, b) in enumerate(zip(ref, test, strict=True)):
            assert a["i"] == b["i"] == i
            want = increments(base[i % len(base)], arm)
            assert want == increments(a, arm)
            for k in a.keys() | b.keys() | ADD:
                assert b[k] == a[k] + want[k], (arm, pair, l, corpus, i, k, b[k], a[k], want[k])
            extra.update(want)
        streams[corpus] = dict(rows=len(ref), ref=digest(before), sha=digest(actual), extra=extra)
    assert streams["wikidata-x4"]["extra"] == {
        k: 4 * v for k, v in streams["wikidata"]["extra"].items()
    }
    return dict(streams=streams, cases=digest(cases), exact=digest(receipt))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=MODES, default=list(MODES))
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--pair", nargs="+", choices=("aot", "portable"), default=["aot", "portable"])
    sources = ["train", "held", *ALL[1:-1]]
    p.add_argument("--split", nargs="+", choices=sources, default=sources)
    p.add_argument("--verify", action="store_true")
    a = p.parse_args()
    out = {}
    for arm in a.arm:
        if a.verify:
            group = [compare(arm, pair, l) for pair in a.pair for l in a.layout]
            assert all(result == group[0] for result in group)
            out[arm] = group[0]
        else:
            out[arm] = {k: project(k, arm) for k in a.split}
    print(json.dumps(out, indent=2, sort_keys=True))
