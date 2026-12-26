"""F1. Count actual extent geometry, without implementing the alternatives."""
import argparse
from collections import Counter
from dataclasses import dataclass
import json

import numpy as np

from control import TRAIN, rows
from lab import FLAGS, HOME

CUTS = (17, 33, 65, 97, 129, 193, 257, 385, 513, 769, 1025)
LIMIT = 32768


@dataclass
class Trace:
    row: dict
    original: int
    widths: np.ndarray
    sizes: np.ndarray
    codes: np.ndarray

    @property
    def lengths(self):
        return self.widths[self.codes]

    @property
    def ends(self):
        return np.cumsum(self.lengths, dtype=np.int64)

    def tiles(self):
        """Exclusive ends of observed CRC tiles, expressed in visits."""
        stops = self.sizes.cumsum()
        ends = self.ends
        at = 0
        for i in stops:
            d = int(ends[i-1])
            if d - at >= LIMIT or i == self.codes.size:
                yield i
                at = d

    @classmethod
    def read(cls, row, corpus, layout):
        path = HOME / f"trace-{corpus}-{layout}" / f"{row['open']:04}.bin"
        data = np.fromfile(path, dtype="<u4")
        raw, n = map(int, data[:2])
        sizes, pages = [], []
        i = n + 2
        u16 = data.view("<u2")
        while i < len(data):
            k = int(data[i])
            i += 1
            assert 1 <= k <= 256
            pages.append(u16[2*i:2*i+k])
            sizes.append(k)
            i += (k+1)//2
        assert i == data.size
        trace = cls(row, raw, data[2:n+2].astype(np.int64),
                    np.array(sizes), np.concatenate(pages).astype(np.int64))
        assert trace.sizes.sum() == row["visits"] == trace.codes.size
        assert trace.ends[-1] == row["program_bytes"]
        assert raw == row["raw_words"] and n == raw + row["edit_words"]
        assert (trace.lengths > 16).sum() == row["long"]
        assert all(trace.widths[:256] == 1)
        return trace


def traces(split="train", layout="D"):
    corpus = split if split.startswith("c0") else "wikidata"
    for row in rows(corpus, layout):
        op = row["open"]
        if op and (corpus != "wikidata" or (op <= TRAIN) == (split == "train")):
            yield Trace.read(row, corpus, layout)


def gaps(x, lengths, tag):
    g = Counter()
    g["count"] = lengths.size
    g["bytes"] = lengths.sum()
    g["zero"] = (lengths == 0).sum()
    g["to16"] = ((lengths > 0) & (lengths <= 16)).sum()
    g["to63"] = ((lengths > 16) & (lengths <= 63)).sum()
    g["to127"] = ((lengths >= 64) & (lengths < 128)).sum()
    g["ge128"] = (lengths >= 128).sum()
    g["folds"] = np.maximum(lengths//64-1, 0).sum()
    g["scalar_bytes"] = g["bytes"] - 64*g["folds"]
    for size in (16, 64):
        g[f"partial{size}"] = np.count_nonzero(lengths % size)
        g[f"full{size}"] = (lengths//size).sum()
    g["one_vector"] = ((lengths >= 1) & (lengths <= 16)).sum()
    assert g["count"] == sum(g[k] for k in ("zero", "to16", "to63", "to127", "ge128"))
    x.update({tag + "_" + k: int(v) for k, v in g.items()})


def analyze(trace, c, cuts, peak):
    r = trace.row
    z = trace.codes
    v = trace.lengths
    stops = trace.ends
    starts = stops - v
    n = len(z)
    page_ends = trace.sizes.cumsum()
    last = page_ends - 1
    rem = np.repeat(page_ends, trace.sizes) - np.arange(1, n+1)
    lng = v > 16
    long = v[lng]
    wi = np.flatnonzero(lng)
    fast = stops + 16 * rem <= stops[-1]
    # Each short reduces d+16*remaining. A crossing at a LONG disables
    # all fast paths for that page. A page may also fail the entry bound.
    begin = page_ends - trace.sizes
    fast &= np.repeat(starts[begin] + 16*trace.sizes <= stops[-1], trace.sizes)
    fail = np.flatnonzero(~fast)
    for f in fail:
        fast[f:f+rem[f]+1] = False
    fl = v[fast & lng]
    assert fl.size + r["checked_long"] == r["long"]
    narrow = fl <= 64
    per16 = 4 * narrow.sum()
    per32 = 2 * ((fl[~narrow] // 64) + 1).sum()
    tile_ends = np.array(list(trace.tiles()))
    tb = stops[tile_ends-1]
    ts = np.r_[0, tb[:-1]]
    tiles = np.repeat(ts, np.diff(np.r_[0, tile_ends]))
    tile_len = tb-ts
    assert np.maximum(tile_len//64-1, 0).sum() == r["crc_steps"]
    # The production fold can also be called with an empty final slice.
    assert tile_len.size + int(tile_len[-1] >= LIMIT) == r["crc_calls"]
    phase = (starts[wi]-tiles[wi]) % 64
    freq = np.bincount(z, minlength=trace.widths.size)
    keys = z[wi]
    _, first = np.unique(keys, return_index=True)
    _, same_phase = np.unique(keys*64 + phase, return_index=True)
    _, phase16 = np.unique(keys*16 + phase % 16, return_index=True)
    next_ok = lng & (rem > 0)
    prev_ok = lng.copy()
    prev_ok[begin] = False
    follows = np.roll(lng, -1)
    precedes = np.roll(lng, 1)
    starts_run = lng & ~(prev_ok & precedes)
    ends_run = lng & ~(next_ok & follows)
    assert starts_run.sum() == ends_run.sum()
    following = np.flatnonzero(next_ok) + 1
    before = np.flatnonzero(prev_ok) - 1
    c.update(dict(
        blocks=1, output=stops[-1], visits=n, literals=(z < 256).sum(),
        long=wi.size, long_bytes=long.sum(), fast_long=fl.size, fast_bytes=fl.sum(),
        fast16=per16, fast32=per32, stored=16 * per16 + 32 * per32,
        fast_short=(fast & ~lng).sum(), checked=(~fast).sum(),
        exact_multiple64=((fl > 64) & (fl % 64 == 0)).sum(),
        split_numerator=15 * per16 + 31 * per32,
        scan_long=r["scan_long"], scan_short=r["scan_short"], scan_windows=r["scan_windows"],
        edit_words=r["edit_words"], dict_codes=len(freq), dict_long=(trace.widths > 16).sum(),
        live_long=first.size, live_bytes=long[first].sum(), tiles=tile_len.size,
        pages=trace.sizes.size, pages_with_long=np.count_nonzero(np.add.reduceat(lng, begin)),
        long_before_long=lng[following].sum(),
        long_either_neighbour=((follows & next_ok) | (precedes & prev_ok)).sum(),
        long_before_literal=(z[following] < 256).sum(),
        literal_before_long=(z[before] < 256).sum(),
        long_before_nonliteral_short=((z[following] >= 256) & ~lng[following]).sum(),
        long_at_page_end=lng[last].sum(), long_at_page_start=lng[begin].sum(),
        runs=starts_run.sum(), zero=(v == 0).sum(), crc_steps=r["crc_steps"],
        crc_groups=r["crc_groups"], crc_tail=r["crc_tail"], crc_calls=r["crc_calls"],
        page_inline_bytes=r["page_bytes"], edited_long=((keys >= trace.original)).sum(),
    ))
    for k, val in dict(code=int(z.max()), dict=len(freq), extent=long.max(),
                       tile=tile_len.max(), long_per_page=np.add.reduceat(lng, begin).max(),
                       long_tape=trace.widths[trace.widths > 16].sum(),
                       long_words=(trace.widths > 16).sum(), pages=trace.sizes.size,
                       codes_in_tile=np.diff(np.r_[0, tile_ends]).max(),
                       block_bytes=stops[-1]).items():
        peak[k] = max(peak[k], int(val))
    for cutoff, cnt in cuts.items():
        chosen = long >= cutoff
        t = wi[chosen]
        lens = v[t]
        every = trace.widths[trace.widths >= cutoff]
        firsts = first[chosen[first]]
        uniques = long[firsts]
        same = long[same_phase[chosen[same_phase]]]
        same16 = long[phase16[chosen[phase16]]]
        # Index visits within CRC tiles. Fold at each hit and carry through the
        # untouched tails. Include the two boundary gaps even when empty.
        owners = np.searchsorted(tile_ends, t, side="right")
        left = np.r_[0, t+1]
        right = np.r_[t, n]
        plain = np.r_[starts[t], stops[-1]] - np.r_[0, stops[t]]
        assert (plain >= 0).all() and plain.sum() + lens.sum() == stops[-1]
        # A word is wholly within one tile. Stable order by visit index deals
        # with zeros and puts a word end before its coincident tile boundary.
        order = np.argsort(np.r_[left[1:], tile_ends], kind="stable")
        lo = np.r_[stops[t], tb][order]
        hi = np.r_[starts[t], tb][order]
        broken = hi - np.r_[0, lo[:-1]]
        assert broken.min() >= 0 and plain.sum() == broken.sum()
        slots = np.bincount(owners, minlength=tile_ends.size)
        # Number of complete native 64-byte groups enclosed in the word.
        ph = phase[chosen]
        whole = np.maximum(0, (ph + lens)//64 - (ph != 0))
        cnt.update(dict(
            visits=t.size, bytes=lens.sum(), codes=len(every), code_bytes=every.sum(),
            live=firsts.size, live_bytes=uniques.sum(), phase64=same.size,
            phase64_bytes=same.sum(), phase16=same16.size, phase16_bytes=same16.sum(),
            touched_tiles=(slots > 0).sum(), touched_pages=np.count_nonzero(
                np.add.reduceat(v >= cutoff, begin)),
            aligned64=whole.sum(), aligned64_visits=np.count_nonzero(whole),
            full64=(lens//64).sum(), full16=(lens//16).sum(),
            interior16=np.maximum(lens//16-1, 0).sum(),
            edits=(keys[chosen] >= trace.original).sum(),
            fast=fast[t].sum(), adjacent=np.count_nonzero(right[1:-1] == left[1:-1]),
        ))
        gaps(cnt, plain, "block")
        gaps(cnt, broken, "tile")


def census(split, layout):
    c = Counter()
    cuts = {k: Counter() for k in CUTS}
    peak = Counter()
    for trace in traces(split, layout):
        analyze(trace, c, cuts, peak)
    assert c["blocks"] and c["long"] == cuts[17]["visits"]
    assert c["long_bytes"] + cuts[17]["block_bytes"] == c["output"]
    assert c["live_long"] == cuts[17]["live"]
    assert c["live_bytes"] == cuts[17]["live_bytes"]
    assert c["fast16"] * 16 + c["fast32"] * 32 == c["stored"]
    return {"split": split, "all": c, "peak": peak, "cut": cuts}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--split", default="train", choices=("train", "held", *(f"c{i:02}" for i in range(8))))
    split = parser.parse_args().split
    d, j = [census(split, layout) for layout in FLAGS]
    assert d == j
    print(json.dumps(d, indent=2, sort_keys=True, default=int))
