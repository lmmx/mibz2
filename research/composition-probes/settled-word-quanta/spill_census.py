"""F27b. Exact visits and distinct short entries that can use a suffix head."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from dataclasses import dataclass

import numpy as np
from control import TRAIN
from decline_census import DEV, ROOT, SLOTS, TEST, facts, paired, render, subset
from geometry import Trace
from lab import FLAGS
from ordered_groups import plain


@dataclass
class Assign:
    raw: np.ndarray
    edited: np.ndarray
    short: np.ndarray
    overflow: np.ndarray
    index: np.ndarray
    count: np.ndarray
    stop: int

    @property
    def tail(self):
        return (~self.short | self.overflow) & self.raw | self.edited

    @property
    def size(self):
        return int(self.tail.sum()) + SLOTS


def positions(t, scale=4, shift=9, maximum=16):
    width = t.widths
    short = width <= 16
    raw = np.arange(len(width)) < t.original
    assert width[raw].min() == 1 and (width[raw] == 1).sum() == 256
    edited = ~raw
    count = np.bincount(t.codes, minlength=len(width))
    assert len(count) == len(width) and np.all(count[edited] == 1)
    index = np.full(len(width), -1, dtype=np.int64)
    cells = 1 << shift
    # Every packed write installs 16 initialized bytes. Only the
    # true prefix must survive a subsequent write in the same class.
    for n in range(1, maximum + 1):
        ids = np.flatnonzero(width == n)
        off = np.arange(len(ids)) * ((n + scale - 1) // scale)
        keep = off * scale + 16 <= cells * scale
        index[ids[keep]] = cells * n + off[keep]
    index[width == 0] = 256
    assert np.all(index[:256] == np.arange(256) + cells)
    assert np.all((index[index >= 0] >> shift) == width[index >= 0])
    overflow = short & (index < 0)
    return Assign(
        raw, edited, short, overflow, index, count, (1 << min(16, 32 - t.row["bits"])) - 1
    )


def inspect(t, r):
    a = facts(t.row, r)
    z = positions(t)
    w = t.widths
    spill = z.overflow & z.raw
    end = z.overflow & z.edited
    raw = z.raw & z.short
    late = z.edited & z.short
    used = z.count > 0
    assert a["direct"] and z.size <= 65535
    assert int(spill.sum()) == r["seal_overflow"]
    assert int(raw.sum()) - 256 == r["direct_short"] + int(spill.sum())
    assert int((~z.short & z.raw).sum()) == a["long_words"]
    assert z.stop == a["stop"]
    assert bool(z.size - int(z.edited.sum()) > z.stop) == bool(r["late_dense"])
    if not (r["late_dense"] or r["retry"] or spill.any()):
        assert r["edit_overflow"] == int(end.any())
    fitting = z.size <= z.stop and w.max() <= 16384
    assert bool(r["emit"]) == (fitting and not z.overflow.any())
    assert z.count[w == 0].sum() == t.row["zero"]
    items = Counter(
        programs=1,
        visits=len(t.codes),
        active=r["emit"],
        eligible=int(fitting),
        bytes=t.row["crc_bytes"],
        room=z.stop - z.size,
        heads=int(z.tail.sum()),
        holes=late.sum(),
        nonzero_holes=(late & (w > 0)).sum(),
        raw_spill=spill.sum(),
        raw_seen=(spill & used).sum(),
        raw_visits=z.count[spill].sum(),
        edit_spill=end.sum(),
        edit_visits=z.count[end].sum(),
        edits=z.edited.sum(),
        raw_short=raw.sum() - 256,
        raw_fit=z.count[raw & ~spill].sum(),
        unchanged=z.count[spill | late].sum(),
        redirect=z.count[z.overflow].sum(),
        zeros=z.count[w == 0].sum(),
        copies=(z.count[late | spill] * w[late | spill]).sum(),
        long_visit=z.count[~z.short].sum(),
        raw_heads=z.count[~z.short & z.raw].sum(),
        new_origin=z.count[~z.short & z.edited].sum(),
        spilled_dense=spill.sum() * 130,
        all_front_bytes=z.tail.sum() * 130,
        maximum=w.max(),
        raw_stop=z.stop,
        through_edits=z.size,
    )
    assert items["unchanged"] + items["raw_fit"] + items["long_visit"] == len(t.codes)
    assert items["unchanged"] == items["raw_visits"] + items["holes"]
    assert items["redirect"] == items["raw_visits"] + items["edit_visits"]
    assert items["zeros"] <= items["holes"]
    for n in range(17):
        sel = w == n
        # Raw short slots include the initial 256 literal entries.
        items.update(
            {
                f"n{n}_raw": np.count_nonzero(raw & sel),
                f"n{n}_raw_visits": z.count[raw & sel].sum(),
                f"n{n}_spill": np.count_nonzero(spill & sel),
                f"n{n}_spill_visits": z.count[spill & sel].sum(),
                f"n{n}_edited": np.count_nonzero(late & sel),
                f"n{n}_edit_spill": np.count_nonzero(end & sel),
            }
        )
    return plain(items)


def records(split, l):
    corpus = "wikidata" if split in ("train", "held") else split
    for a, r in zip(*paired(corpus), strict=True):
        if not a["open"] or (corpus == "wikidata" and (a["open"] <= TRAIN) != (split == "train")):
            continue
        yield Trace.read(a, corpus, l), r


def census(split):
    first = None
    for l in FLAGS:
        rows = [inspect(t, r) for t, r in records(split, l)]
        if first is not None:
            assert first == rows
        first = rows
    assert len(first) == len(subset(split))
    counts = Counter()
    active = Counter()
    for r in first:
        counts.update(r)
        if r["active"]:
            active.update(r)
    summary = dict(
        counts=counts,
        old=active,
        least_room=min(r["room"] for r in first),
        peak_heads=max(r["heads"] for r in first),
        peak_front=max(r["all_front_bytes"] for r in first),
        peak_spill=max(r["raw_spill"] for r in first),
        peak_visit=max(r["unchanged"] / r["visits"] for r in first),
    )
    (ROOT / f"spill-{split}.tsv").write_text(render(first))
    (ROOT / f"spill-{split}.json").write_text(json.dumps(summary, indent=1, sort_keys=True) + "\n")
    print(
        split,
        len(first),
        counts["eligible"],
        counts["raw_spill"],
        counts["raw_visits"],
        counts["edit_spill"],
        counts["unchanged"],
        counts["visits"],
        round(100 * counts["unchanged"] / counts["visits"], 4),
        summary["least_room"],
        summary["peak_front"],
    )
    print(
        {
            n: [counts[f"n{n}_spill"], counts[f"n{n}_spill_visits"], counts[f"n{n}_edit_spill"]]
            for n in range(17)
            if counts[f"n{n}_spill"] + counts[f"n{n}_edit_spill"]
        }
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--held", action="store_true")
    a = p.parse_args()
    for split in TEST if a.held else DEV:
        census(split)
