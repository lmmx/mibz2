"""Whole-Program CRC debits including seeds on every refused block, from stream records."""

import json
from collections import Counter

import numpy as np
from batch import REF, ROOT
from batch_counts import SPLITS
from control import rows
from direct import check_name
from direct_checks import SAME
from geometry import Trace
from group_work import select, table
from lab import HOME, digest


def seam_counts(a, b, corpus, layout):
    t = Trace.read(a, corpus, layout)
    m = 0
    jumps = 0
    omit = 0
    initial = 0
    regular = 0
    stock = 0
    start = 0
    widths = t.lengths
    for stop in t.tiles():
        v = widths[start:stop]
        start = stop
        marks = np.flatnonzero(v > 128)
        end = v.cumsum()
        if len(marks) == 0:
            stock += max(0, int(end[-1] // 64) - 1)
            continue
        initial += 1
        jumps += len(marks)
        omit += int(v[marks].sum())
        head = end[marks] - v[marks]
        tail = end[marks]
        gaps = np.r_[head[1:], end[-1]] - tail
        assert np.all(gaps >= 0)
        regular += int(head[0] // 64 + (gaps // 64).sum())
        m += int((64 - gaps % 64).sum())
    assert b["omitted"] == omit and b["full64"] == regular
    assert b["initial64"] == initial and b["jump64"] == jumps
    assert b["tile_calls"] - b["empty_tiles"] == initial
    assert b["output_read"] + omit == a["crc_bytes"] + m
    # The precondition of each marked tile multiplies its incoming state once.
    return m, initial + 8 * (initial + jumps + regular + stock)


def charge(split, pair="aot", layout="D"):
    name = split if split.startswith("c0") else "wikidata"
    path = HOME / check_name(REF, pair, layout) / (name + ".tsv")
    raw = rows(name, layout)
    trial = table(path)
    for a, b in zip(raw, trial, strict=True):
        assert all(a[k] == b[k] for k in SAME)
        if not a["open"]:
            assert not any(b[k] for k in ("emit", "output_read", "poly_mul"))
    book = Counter()
    for a, b in zip(select(raw, split), select(trial, split), strict=True):
        e = b["emit"]
        assert e in (0, 1) and a["crc_bytes"] == a["program_bytes"]
        n = a["crc_bytes"]
        mul = 8 * a["crc_steps"]
        if e:
            assert b["certified"] == b["ready"] == e
            masked, steps = seam_counts(a, b, name, layout)
        else:
            assert b["output_read"] == b["omitted"] == 0
            masked = steps = 0
        assert b["poly_mul"] == steps + 2 * b["weighted_vectors"] + b["seed_words"]
        book.update(
            programs=1,
            masked=masked,
            jumps=b["jump64"],
            active=e,
            baseline=n,
            baseline_mul=mul,
            read=n * (1 - e) + b["output_read"],
            mul=mul * (1 - e) + b["poly_mul"],
            refused_mul=(1 - e) * b["poly_mul"],
            gross_omitted=b["omitted"],
            refused_seed_words=(1 - e) * b["joined_words"],
        )
    assert book["read"] + book["gross_omitted"] == book["baseline"] + book["masked"]
    r = dict(split=split, **book, source=digest(path))
    r.update(
        read_saving=1 - book["read"] / book["baseline"],
        poly_saving=1 - book["mul"] / book["baseline_mul"],
    )
    if split != "c03":
        old = json.loads((ROOT.parent / "f13/FI-D-work.json").read_bytes())[REF]
        (r0,) = [z for z in old if z["split"] == split]
        assert r0["digest"] == r["source"]
        for k in ("read_saving", "poly_saving"):
            assert r0[k] == r[k]
        for k in ("baseline", "baseline_mul", "read", "mul"):
            assert r0["work"][k] == r[k]
    return r


def main():
    output = {}
    for split in SPLITS:
        d = [charge(split, pair, l) for pair in ("aot", "portable") for l in ("D", "J")]
        assert all(x == d[0] for x in d)
        output[split] = d[0]
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
