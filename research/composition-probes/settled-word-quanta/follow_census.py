"""F33. Follower ceilings on the actual post-edit pages. No recognizer."""

from __future__ import annotations

import argparse
import json
from collections import Counter

import numpy as np
from decline_census import DEV
from lab import FLAGS, HERE
from ordered_groups import plain
from page_bounds import partition
from spill_census import records

ROOT = HERE / "results/f33"


def grouped(t, r):
    z = partition(t, r)
    begin = t.sizes.cumsum()[z.ids] - z.left
    runs = begin[z.longs] + 8 * z.groups[z.longs]
    lng = np.flatnonzero(t.lengths > 16)
    at = lng[np.searchsorted(lng, runs)]
    assert np.all((runs <= at) & (at < runs + 8)) and r["head_read"] == at.size
    assert np.array_equal(np.r_[0, t.ends][at], z.heads[z.longs])
    return at


def modal(src, dst, count):
    # Maximum across one certificate per ID. Include a certificate
    # only where the follower would fit the tested class.
    assert src.size == dst.size and dst.dtype == np.uint64
    if not len(src):
        return Counter()
    key = (src.astype(np.uint64) << 48) | dst
    assert np.all(dst < 1 << 48)
    ids, n = np.unique(key, return_counts=True)
    codes = (ids >> 48).astype(np.int64)
    best = np.zeros_like(count)
    np.maximum.at(best, codes, n)
    repeated = count >= 2
    actual = np.bincount(src, minlength=count.size)
    degree = np.bincount(codes, minlength=count.size)
    assert np.all((best <= actual) & (actual <= count))
    assert np.all((degree == 1) == ((best == actual) & (best > 0)))
    largest = np.zeros_like(count)
    np.maximum.at(largest, codes, np.where(n == best[codes], n, 0))
    assert np.array_equal(largest, best)
    total = best.sum()
    return Counter(
        available=len(src),
        one=total,
        one_repeat=best[repeated].sum(),
        repeat_available=actual[repeated].sum(),
        uniform=best[repeated & (best == count)].sum(),
        top2_bound=(best + np.minimum(best, actual - best)).sum(),
        sources=(actual > 0).sum(),
        repeated_sources=((actual > 0) & repeated).sum(),
        pairs=len(ids),
        high=best[count > 4].sum(),
        limited=best[best >= 8].sum(),
    )


def analyze(t, r):
    c = t.codes
    v = t.lengths
    n = c.size
    counts = np.bincount(c, minlength=t.widths.size)
    page = t.sizes.cumsum()
    assert page[-1] == n and c.max() < 65536
    result = {}

    def add(name, q):
        result.setdefault(name, Counter()).update(q)

    def cert(name, a, codes=None):
        key = c[a + 1] if codes is None else codes
        add(name, modal(c[a], key.astype(np.uint64), counts))

    lng = grouped(t, r)
    to = page[np.searchsorted(page, lng, side="right")]
    valid = lng[lng + 1 < to]
    prev = lng[lng > to - t.sizes[np.searchsorted(page, lng, side="right")]]
    a = valid
    b = a + 1
    w = v[a]
    after = v[b]
    afterlit = c[b] < 256
    spare = np.maximum(128, (w + 63) & ~63) - w
    sig = Counter(
        programs=1,
        visits=n,
        output=v.sum(),
        short=(v <= 16).sum(),
        all_long=(v > 16).sum(),
        grouped=len(lng),
        repeated=(counts[c[lng]] > 1).sum(),
        same=(c[b] == c[a]).sum(),
        before=len(prev),
        before_short=(v[prev - 1] <= 16).sum(),
        before_literal=(c[prev - 1] < 256).sum(),
        after=len(a),
        short_after=(after <= 16).sum(),
        long_after=(after > 16).sum(),
        literal_after=afterlit.sum(),
        extra=(w > 128).sum(),
        jump_after=((w > 128) & (after > 128)).sum(),
        promoted=((w <= 128) & (w + after > 128)).sum(),
        spare_follower=(after <= spare).sum(),
        spare_short=((after <= spare) & (after <= 16)).sum(),
        spare_capped=((after <= spare) & (w <= 128)).sum(),
    )
    assert sig["after"] == sig["short_after"] + sig["long_after"]
    add("population", sig)
    cert("any", a)
    cert("short", a[after <= 16])
    cert("medium_head", a[(w <= 128) & (after <= spare)])
    cert("fits", a[after <= spare])
    cert("literal", a[afterlit])
    cert("long", a[after > 16])
    cert("continued", a[(w > 128) & (after > 128)])
    cert("previous", prev, c[prev - 1])
    for k in (2, 4, 6):
        pp = lng[lng + k < to]
        valid_lit = np.ones(pp.size, dtype=bool)
        code = np.zeros(pp.size, dtype=np.uint64)
        for i in range(1, k + 1):
            d = c[pp + i]
            valid_lit &= d < 256
            code = (code << 8) | d.astype(np.uint64)
        cert("literal" + str(k), pp[valid_lit], code[valid_lit])
        spare = (v[pp] + k <= 128) & valid_lit
        cert("room" + str(k), pp[spare], code[spare])
    ok = v <= 16
    ok[page - 1] = False
    sm = np.flatnonzero(ok)
    cert("from_short", sm)
    fit = sm[v[sm] + v[sm + 1] <= 16]
    cert("packed", fit)
    literal = sm[c[sm] < 256]
    cert("from_literal", literal)
    cert("literal_pairs", literal[c[literal + 1] < 256])
    cert("from_other", sm[c[sm] >= 256])
    cert("to_long", sm[v[sm + 1] > 16])
    return result


def census(split, l):
    results = {}
    for t, r in records(split, l):
        if r["emit"]:
            block = analyze(t, r)
            for name, q in block.items():
                results.setdefault(name, Counter()).update(q)
    return {k: plain(q) for k, q in results.items()}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", nargs="+", choices=(*DEV, "held"), default=DEV)
    args = p.parse_args()
    ROOT.mkdir(exist_ok=True)
    for s in args.split:
        a, b = [census(s, l) for l in FLAGS]
        assert a == b
        print(s, a["population"], flush=True)
        for k in ("any", "literal4", "medium_head", "packed"):
            print(k, a[k], flush=True)
        (ROOT / f"followers-{s}.json").write_text(json.dumps(a, indent=1, sort_keys=True) + "\n")
