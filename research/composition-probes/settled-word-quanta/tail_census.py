"""F24. Reconstruct only the grouped LONG visits and the original source intervals."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from dataclasses import dataclass

import numpy as np
from lab import FLAGS
from ordered_groups import plain
from page_bounds import HEAD, ROOT, partition, records

WIDTHS = (128, 130, 132, 136, 140, 144, 160, 192)
ALIGN = (0, 16, 32, 48)


@dataclass
class Visit:
    index: np.ndarray
    n: np.ndarray
    at: np.ndarray
    start: np.ndarray
    position: np.ndarray
    repeats: np.ndarray
    width: np.ndarray
    locations: np.ndarray
    tape: int
    total: int
    data: dict

    @property
    def active(self):
        return self.n > HEAD

    @property
    def chunks(self):
        return np.maximum(0, (self.n - HEAD + 63) // 64)


def decode(t, r):
    # A dense LONG contributes its whole width to the tape at first
    # insertion. Hits undo the provisional append. Each edit consumes
    # a dense slot even when the edge later maps to a short.
    raw = t.original
    width = t.widths
    keep = (width > 16) | (np.arange(width.size) >= raw)
    where = np.cumsum(keep, dtype=np.int64) - 1
    front = width[keep]
    raw_words = np.count_nonzero(width[:raw] > 16)
    lengths = np.where(front > 16, front, 0)
    loc = lengths.cumsum() - lengths
    tape = t.row["seal_long_bytes"] + t.row["edit_tape_bytes"]
    assert lengths[:raw_words].sum() == t.row["seal_long_bytes"]
    assert lengths.sum() == tape
    assert len(front) == r["made_heads"] + r["unused_heads"]
    assert (front <= 16).sum() == r["unused_heads"]
    assert (front > 128).sum() == r["final_words"]
    assert front[front > 128].sum() == r["final_bytes"]
    z = partition(t, r)
    # The grouped LONG is the first after the start of its run.
    begin = t.sizes.cumsum()[z.ids] - z.left
    ids = begin[z.longs] + 8 * z.groups[z.longs]
    longs = np.flatnonzero(t.lengths > 16)
    at = longs[np.searchsorted(longs, ids)]
    assert np.all((at >= ids) & (at < ids + 8))
    code = t.codes[at]
    assert np.all(keep[code])
    ix = where[code]
    n = front[ix]
    assert np.array_equal(n, t.lengths[at])
    assert np.all(n > 16) and len(n) == r["head_read"]
    pos = z.heads[z.longs]
    assert np.array_equal(pos + n, z.stop[z.longs])
    assert np.array_equal(n > 128, z.extra[z.longs])
    count = np.bincount(t.codes, minlength=width.size)
    v = Visit(ix, n, loc[ix], pos, at - ids, count[code], front, loc, int(tape), int(z.total), r)
    assert v.chunks.sum() == r["continuation64"]
    assert v.active.sum() == r["group_actions"]
    assert np.all(v.at + n <= tape) and np.all(v.at + HEAD + 64 * v.chunks <= tape + 111)
    assert np.all(pos + HEAD + 64 * v.chunks <= z.total)
    return v


def band(data, weights=None):
    return np.bincount(data % 64, weights=weights, minlength=64).astype(np.int64)


def spans(histogram, stride):
    # Per-residue count of 32B loads that cross a 64B line, lines
    # covering the complete 128B payload, and any extra line touched
    # by the entire metadata record beyond those payload lines.
    index = np.arange(64)
    out = {}
    for align in ALIGN:
        at = (stride * index + align) % 64
        extra = (stride - 1 + at) // 64 - (127 + at) // 64
        crosses = sum((at + delta) % 64 > 32 for delta in (0, 32, 64, 96))
        touched = (at + 127) // 64 + 1
        out[align] = dict(
            split=int(crosses @ histogram),
            lines=int(touched @ histogram),
            extra=int(extra @ histogram),
        )
    return out


def asdict(x):
    return {int(i): int(x[i]) for i in np.flatnonzero(x)}


def book(split, layout):
    s = Counter()
    sizes = Counter()
    counts = Counter()
    rows = []
    shape = Counter()
    headpos = np.zeros(64, dtype=np.int64)
    dest = np.zeros(64, dtype=np.int64)
    source = np.zeros(64, dtype=np.int64)
    for t, r in records(split, layout):
        v = decode(t, r)
        hit = v.active
        n = v.n[hit]
        origin = v.at[hit]
        start = v.start[hit]
        k = v.chunks[hit]
        front = v.width
        true = front > HEAD
        entry = v.locations[true]
        at = entry.max(initial=0)
        peak = v.locations.max(initial=0)
        w = front.max(initial=0)
        align = (w + 63) & ~63
        reserve = front.size
        extra = (k % 2) != 0
        paired = (k + 1) // 2
        d = Counter(
            programs=1,
            exits=v.n.size,
            marked=k.size,
            lines=k.sum(),
            physical=k.sum() * 64,
            actual=(n - HEAD).sum(),
            starts16=int(at < 65536),
            starts18=int(at < 262144),
            all16=int(peak < 65536),
            all18=int(peak < 262144),
            through16=v.tape <= 65536,
            through18=v.tape <= 262144,
            repeated=(v.repeats[hit] > 4).sum(),
            early=extra.sum(),
            single=(k == 1).sum(),
            pairs=paired.sum(),
            gap=reserve - r["made_heads"],
            heads=reserve,
            filled=r["made_heads"],
            ready=r["final_words"],
            unused=r["final_words"] - np.unique(v.index[hit]).size,
            dict_bytes=v.tape,
            source16=(origin < 65536).sum(),
            source18=(origin < 262144).sum(),
            hot_rebased=(origin + HEAD < 65536).sum(),
            missed16=(entry >= 65536).sum(),
            missed18=(entry >= 262144).sum(),
            tail_bytes=(front[true] - 128).sum(),
            dest64=(start % 64 == 0).sum(),
            src64=(origin % 64 == 0).sum(),
            src32=(origin % 32 == 0).sum(),
        )
        old_long = (t.widths[: t.original] > 16).sum()
        d["after_edits"] = (v.index[hit] >= old_long).sum()
        d["positive_gap"] = int(d["gap"] > 0)
        d["touch_after_gap"] = ((front <= 16).cumsum()[v.index[hit]] > 0).sum()
        for limit in (256, 512, 1024, 2048, 4096, 8192, 16384):
            d[f"all_{limit}"] = int(w <= limit)
            d[f"both_{limit}"] = int(w <= limit and at < 2**32 // limit)
        d["would_raise_guard"] = int(align % 128 != 0)
        d["extended_overrun"] = np.sum(start + 128 + 128 * paired > v.total)
        d["source_overrun"] = np.sum(origin + 128 + 128 * paired > v.tape + 111)
        d["starts_before_head"] = np.sum(n - 128 < (128 * paired))
        d["extra_stores"] = (paired * 128 - 64 * k).sum()
        # Count all source bytes charged even if the head is stored twice.
        assert 0 <= d["extra_stores"] == 64 * d["early"]
        for j in (32, 64, 128, 192, 256):
            end = ((n - HEAD + j - 1) // j) * j
            size = ((front[true] - HEAD + j - 1) // j) * j
            d[f"visits_{j}"] = (end // j).sum()
            d[f"padded_{j}"] = end.sum()
            d[f"storage_{j}"] = size.sum()
        headpos += band(v.index)
        source += band(origin, k)
        dest += band(start, k)
        counts.update(asdict(np.bincount(k)))
        sizes.update(asdict(np.bincount(n)))
        shape.update(
            {
                f"{j}/{i}": int(amount)
                for j, b in enumerate(
                    np.bincount(
                        8 * v.chunks + v.position, minlength=8 * (int(v.chunks.max(initial=0)) + 1)
                    ).reshape(-1, 8)
                )
                for i, amount in enumerate(b)
                if amount
            }
        )
        rows.append(
            dict(
                i=r["i"],
                open=r["open"],
                tape=v.tape,
                max_start=int(at),
                max_all=int(peak),
                high=int(w),
                **plain(d),
            )
        )
        s.update(d)
    assert s["lines"] == sum(i * n for i, n in counts.items())
    old = json.loads((ROOT / f"f21/{split}.json").read_bytes())["old"]
    for k, l in (
        ("marked", "group_actions"),
        ("lines", "continuation64"),
        ("ready", "final_words"),
        ("exits", "head_read"),
        ("filled", "made_heads"),
        ("gap", "unused_heads"),
    ):
        assert s[k] == old.get(l, 0), (k, s[k], old.get(l, 0))
    assert s["actual"] + HEAD * s["marked"] == sum(i * n for i, n in sizes.items())
    assert sum(shape.values()) == s["exits"] and sum(counts.values()) == s["marked"]
    assert dest.sum() == source.sum() == s["lines"] and headpos.sum() == s["exits"]
    return dict(
        split=split,
        counts=plain(s),
        chunks=dict(counts),
        widths=dict(sizes),
        positions=dict(shape),
        index=asdict(headpos),
        source=asdict(source),
        destination=asdict(dest),
        alignment={i: spans(headpos, i) for i in WIDTHS},
        blocks=rows,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", choices=("train", "held"), default="train")
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    a = p.parse_args()
    all0 = [book(a.split, l) for l in a.layout]
    assert all(x == all0[0] for x in all0)
    print(json.dumps(all0[0], sort_keys=True))
