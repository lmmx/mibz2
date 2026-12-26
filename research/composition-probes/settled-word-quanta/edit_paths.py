"""F30c. Exact no-growth editor body paths before replacing repeated edits."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from functools import cache

from decline_census import DEV
from lab import FLAGS, HOME, digest, read
from repeated import ROOT
from routes import cfg
from spill_capture import body, one, summary, ways
from spill_census import records
from spill_edit import inspect
from spill_lowering import match
from spill_trial import REF
from value_counts import changes


def extra(f, clear, tail, hit, latch, fill):
    """Partition at clear (before first hit), inner iteration and end-of-row jump."""
    steps = [(pc, op) for pc, op in f if clear <= pc <= tail]
    ops, flow = cfg(steps)
    assert ops[latch].startswith("je ") and flow[latch][1] == hit
    result = {}

    def put(k, p):
        assert k not in result, (k, [ops[pc] for pc in p])
        result[k] = summary(ops, p)

    for end, p in ways(steps, clear, (hit, tail)):
        if end == hit:
            put("row", p[1:])
    # For a continuing row the next operation is the next hit.
    # Otherwise the next row or the end of hits must be encountered.
    # Bound failures and growth calls are outside the recurring body.
    for end, p in ways(steps, hit, (latch, tail), ("memcpy", ops[fill])):
        if end == tail:
            assert all(not ops[pc].startswith("call") for pc in p)
            put("more", p)
            continue
        if any(ops[pc] == "mov cl,0x1" for pc in p):
            continue
        cp = any(ops[pc].endswith(" memcpy") for pc in p)
        store = any(ops[pc] == "mov BYTE PTR [rdi],cl" for pc in p)
        k = "many" if fill in p else "one" if store else "zero"
        assert store or k == "zero"
        put(("copy-" if cp else "skip-") + k, p + (latch,))
    for end, p in ways(steps, flow[latch][0], (tail,)):
        put("last", p)
    assert set(result) == {"row", "more", "last"} | {
        k + "-" + v for k in ("copy", "skip") for v in ("zero", "one", "many")
    }
    return result


@cache
def paths(l):
    exe = match(REF, l)
    outer = inspect(REF, l)
    f = body(REF, l, "edit")
    assert outer == json.loads((ROOT.parent / "f29/editor.json").read_bytes())[l][REF]
    anchors = {k: int(v, 16) for k, v in outer["anchors"].items()}
    clear = anchors["clear"]
    tail = anchors["tail"]
    g = [(pc, op) for pc, op in f if clear < pc < tail]
    hit = one(g, r"mov [a-z0-9]+,QWORD PTR \[[a-z0-9]+\+0x2c0\]")
    latch = max(pc for pc, op in g if op.startswith("je ") and pc < hit)
    fill = one(g, r"call QWORD PTR \[rip\+0x[0-9a-f]+\]")
    line = read(
        "objdump", "-d", "-M", "intel", f"--start-address={fill}", f"--stop-address={fill + 6}", exe
    )
    assert "memset@" in line
    anchors.update(hit=hit, latch=latch, fill=fill)
    inner = extra(f, clear, tail, hit, latch, fill)
    d = {**outer["paths"], **inner}
    return dict(anchors={k: f"{v:x}" for k, v in anchors.items()}, paths=d, sha=digest(exe))


def visits(a, last):
    v = Counter(row=1)
    v["wide" if len(a.word) > 16 else "short"] += 1
    v["long" if len(a.spelling) > 16 else "normal"] += 1
    v["last" if last else "more"] += 1
    cursor = 0
    for j, _ in a.steps:
        cp = "copy" if j > cursor else "skip"
        n = a.word[j]
        v[cp + "-" + ("zero" if n == 0 else "one" if n == 1 else "many")] += 1
        cursor = j + 1
    return v


def work(d, freq):
    return {
        **{k: sum(v * d[tag][k] for tag, v in freq.items()) for k in ("ops", "branches", "stack")},
        "calls": sum(v * len(d[tag]["calls"]) for tag, v in freq.items()),
        "freq": freq,
    }


def counts(split, l):
    d = paths(l)["paths"]
    all = Counter()
    exact = Counter()
    zero = Counter()
    single = Counter()
    rec = []
    for t, r in records(split, l):
        _, _, _, _, a = changes(t, r, split, l)
        full = Counter(start=int(bool(a)))
        equal, canon, once = Counter(), Counter(), Counter()
        old = None
        for i, edit in enumerate(a):
            v = visits(edit, i + 1 == len(a))
            full.update(v)
            if old and old.old == edit.old:
                if old.adjusted == edit.adjusted:
                    canon.update(v)
                if old.steps == edit.steps:
                    equal.update(v)
                    if len(edit.steps) == 1:
                        once.update(v)
            old = edit
        assert full["row"] == t.row["edit_words"]
        rec.append(dict(open=r["open"], all=full, exact=equal, adjusted=canon, single=once))
        all.update(full)
        exact.update(equal)
        zero.update(canon)
        single.update(once)
    saved = HOME / f"f30-body-{split}-{l}.jsonl"
    saved.write_text("".join(json.dumps(v, sort_keys=True) + "\n" for v in rec))
    result = {
        k: work(d, f)
        for k, f in [("all", all), ("exact", exact), ("zero", zero), ("single", single)]
    }
    for key, f in (("all", all), ("same", exact), ("canonical", zero), ("single", single)):
        checks = json.loads((ROOT / f"values-{split}.json").read_bytes())["all"]
        assert f["row"] == checks[key]
        assert f["long"] == checks[key + "_long"]
        assert f["last"] + f["more"] == f["row"]
        assert f["short"] + f["wide"] == f["row"]
        assert sum(n for k, n in f.items() if "-" in k) == checks[key + "_hits"]
    assert all["last"] == all["start"]
    print(
        l,
        split,
        all["row"],
        result["all"]["ops"],
        round(result["all"]["ops"] / all["row"], 2),
        round(result["exact"]["ops"] / result["all"]["ops"], 4),
        flush=True,
    )
    return dict(**result, sha=digest(saved))


def census(split):
    t = {l: counts(split, l) for l in FLAGS}
    assert t["D"]["sha"] == t["J"]["sha"]
    (ROOT / f"body-{split}.json").write_text(json.dumps(t, indent=1, sort_keys=True) + "\n")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--paths", action="store_true")
    p.add_argument("--split", nargs="+", choices=(*DEV, "held"), default=["train"])
    args = p.parse_args()
    result = {l: paths(l) for l in FLAGS}
    for l, r in result.items():
        print(l, {name: v["ops"] for name, v in r["paths"].items()}, flush=True)
    if args.paths:
        (ROOT / "editor.json").write_text(json.dumps(result, sort_keys=True, indent=1) + "\n")
    else:
        assert result == json.loads((ROOT / "editor.json").read_bytes())
        for split in args.split:
            census(split)
