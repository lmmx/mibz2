"""F17. Count exact effects at the first group in a view and on every backedge."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from functools import cache

import numpy as np
from batch import MODES, REF, ROOT, label
from control import rows
from direct import check_name
from direct_checks import SAME, SETS
from geometry import Trace
from group_work import select, table
from lab import FLAGS, HOME, digest

from runs import split_runs

SPLITS = (*SETS, "c03")
EXTRA = {"literal_probes", "literal_copies"}


def histogram(t, r):
    """Replay final u16 identities using their *old* code and exact edited width."""
    widths = t.lengths
    s, stop, short, long = split_runs(t, widths > 16)
    d = np.r_[0, t.ends]
    remaining = d[-1] - d[s]
    # The destination proof is made only at view entry. An eligible
    # view consumes successive short groups through its first LONG or
    # a page end. It can never regain eligibility on the same page.
    page = t.sizes.cumsum()
    until = page[np.searchsorted(page, stop)] - s
    room = (remaining >= (4096 + r["high"])) & (d[-1] >= 65664)
    n = np.where(room, np.minimum(short // 8 + long, until // 8), 0)
    view = np.repeat(np.arange(len(s)), n)
    position = np.arange(len(view)) - (n.cumsum() - n)[view]
    phase = np.int64(position > 0)
    at = s[view] + 8 * position
    end = at + 8
    assert np.all(end <= s[view] + until[view])
    assert np.all(at < stop[view])
    i = np.minimum(8, short[view] - 8 * position)
    assert np.all(i >= 0)
    done = i == 8
    # A literal-only outcome is impossible on a group exit, even if
    # some of the codes after the LONG are themselves literals.
    count_other = np.r_[0, (t.codes >= 256).cumsum()]
    packed = count_other[at] == count_other[end]
    assert np.all(packed <= done)
    assert np.all(widths[t.codes < 256] == 1)
    extra = np.where(done, 0, np.maximum(0, (widths[stop[view] - 1] - 65) // 64))
    # exit/0 is a 17..128-byte head. exit/k writes k continuation lines.
    assert not np.any(extra[done])
    a = Counter()
    for f, key in enumerate(("first", "repeat")):
        v = phase == f
        a[f"{key}/packed"] = int((v & packed).sum())
        a[f"{key}/ordinary"] = int((v & done & ~packed).sum())
        exits = v & ~done
        codes = np.bincount(extra[exits] * 8 + i[exits])
        for c in np.flatnonzero(codes):
            a[f"{key}/exit{c % 8}/{c // 8}"] = int(codes[c])
    assert sum(a.values()) == n.sum() == r["groups"] + r["head_read"]
    assert int((phase == 0).sum()) == r["views"]
    assert int((extra > 0).sum()) == r["group_actions"]
    assert int(done.sum()) == r["groups"] and i.sum() == r["group_short"]
    for j in range(8):
        assert int((i == j).sum()) == r[f"exit{j}"]
    return a


def expect(a, arm):
    if arm == "Offset":
        return (0, 0)
    return (
        sum(v for k, v in a.items() if arm == "Vector" or k.startswith("repeat/")),
        a["repeat/packed"] + (a["first/packed"] if arm == "Vector" else 0),
    )


@cache
def block_counts(split):
    corpus = split if split.startswith("c0") else "wikidata"
    src = rows(corpus)
    path = HOME / check_name(REF, "aot", "D") / (corpus + ".tsv")
    ref = table(path)
    assert len(src) == len(ref)
    for x, z in zip(src, ref, strict=True):
        assert all(x[k] == z[k] for k in SAME)
        assert not z["emit"] or (z["open"] and z["ready"] and z["certified"])
    by_block = {}
    for x in select(src, split):
        z = ref[x["i"]]
        assert x["open"] == z["open"]
        if z["emit"]:
            t = Trace.read(x, corpus, "D")
            by_block[x["i"]] = histogram(t, z)
    counts = Counter()
    for a in by_block.values():
        counts.update(a)
    result = dict(
        blocks=len(src),
        programs=len(select(src, split)),
        active=len(by_block),
        totals={k: expect(counts, k) for k in MODES},
        histogram=dict(counts),
    )
    if split in ("train", "held"):
        path = ROOT / "held.json" if split == "held" else ROOT.parent / "f15/full.json"
        g = json.loads(path.read_bytes())["groups"]["8"]
        assert expect(counts, "Vector") == (g["tests"], g["literal"])
        assert expect(counts, "Repeat") == (g["repeat"], g["repeat_lit"])
    return by_block, result


def check(arm, pair, layout):
    name = label(arm, pair, layout)
    folder = HOME / name
    ref = HOME / check_name(REF, pair, layout)
    exact = folder / "exact.txt"
    cases = folder / "cases.tsv"
    assert cases.read_bytes() == (ROOT.parent / "f4/cases.tsv").read_bytes()
    out = dict(exact=digest(exact), cases=digest(cases), streams={})
    for corpus in ("wikidata", "c07", "c06", "c05", "c04", "c03", "wikidata-x4"):
        path = folder / (corpus + ".tsv")
        reference = ref / path.name
        old = table(reference)
        new = table(path)
        assert digest(path) in exact.read_text()
        if corpus.startswith("wiki"):
            expected = {**block_counts("train")[0], **block_counts("held")[0]}
            assert len(expected) == 219
        else:
            expected = block_counts(corpus)[0]
        assert len(old) == len(new)
        tests = hits = 0
        for i, (x, y) in enumerate(zip(old, new, strict=True)):
            assert x["i"] == y["i"] == i
            for k in (x.keys() | y.keys()) - EXTRA:
                assert x[k] == y[k], (name, corpus, i, k, x[k], y[k])
            count = expected.get(i % 431 if corpus == "wikidata-x4" else i, Counter())
            nt, nh = expect(count, arm)
            assert nt == y["literal_probes"] and nh == y["literal_copies"], (
                name,
                corpus,
                i,
                nt,
                nh,
            )
            tests += nt
            hits += nh
        out["streams"][corpus] = dict(
            rows=len(old), ref=digest(reference), sha=digest(path), tests=tests, hits=hits
        )
    return out


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--verify", action="store_true")
    p.add_argument("--arm", nargs="+", choices=MODES, default=list(MODES))
    p.add_argument("--pair", nargs="+", choices=("aot", "portable"), default=["aot", "portable"])
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    args = p.parse_args()
    res = {}
    if args.verify:
        for arm in args.arm:
            a = [check(arm, pair, layout) for pair in args.pair for layout in args.layout]
            assert all(x == a[0] for x in a)
            res[arm] = a[0]
    else:
        for split in SPLITS:
            res[split] = block_counts(split)[1]
    print(json.dumps(res, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
