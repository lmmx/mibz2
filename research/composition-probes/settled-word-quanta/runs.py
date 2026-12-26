"""F5 census of post-edit runs, safe windows and immediate-width encodings."""
import argparse
from collections import Counter, defaultdict
import json

import numpy as np

from geometry import Trace, traces
from lab import FLAGS

GROUPS = (2, 4, 8, 16)
WINDOWS = (271, 4111, 65551)


def split_runs(t: Trace, escapes):
    # Use exclusive stops. A LONG ending a page precedes the zero-length
    # terminal run of that same page. Keep both, including empty pages
    # in the run list only (source pages always contain at least one code).
    hit = np.flatnonzero(escapes) + 1
    stops = np.r_[hit, t.sizes.cumsum()]
    excepted = np.arange(stops.size) < hit.size
    order = np.lexsort((~excepted, stops))
    stops, excepted = stops[order], excepted[order]
    starts = np.r_[0, stops[:-1]]
    short = stops - starts - excepted
    assert short.min() >= 0 and short.max() <= 256
    assert short.sum() + excepted.sum() == len(t.codes)
    assert np.array_equal(stops[excepted], hit)
    assert np.array_equal(stops[~excepted], t.sizes.cumsum())
    return starts, stops, short, excepted


def run_book(t, escape, book):
    starts, stops, short, excepted = split_runs(t, escape)
    lens = t.lengths
    hit_width = np.where(excepted, lens[stops - 1], 0)
    ends = np.r_[0, np.cumsum(lens)]
    widths = ends[stops] - ends[starts] - hit_width
    assert (widths <= short * 16).all() and (widths >= 0).all()
    assert widths.sum() + hit_width.sum() == t.row["program_bytes"]
    x = book["all"]
    x.update(blocks=1, pages=len(t.sizes), runs=starts.size, visits=len(lens),
             shorts=short.sum(), short_bytes=widths.sum(), empty=(short == 0).sum(),
             exceptions=excepted.sum(), except_short=((hit_width <= 16) & excepted).sum(),
             except_bytes=hit_width.sum(), output=ends[-1], long=(lens > 16).sum(),
             jumps=(lens > 128).sum(), jumps_bytes=lens[lens > 128].sum(),
             before_long_empty=(excepted & (short == 0)).sum(),
             nonempty_page_end=(~excepted & (short > 0)).sum())
    for size in GROUPS:
        full, r = np.divmod(short, size)
        assert (full * size + r == short).all()
        g = book[f"group{size}"]
        g.update(full=full.sum(), full_mass=full.sum()*size, short_tail=r.sum(),
                 before_hit=r[excepted].sum(), before_end=r[~excepted].sum(),
                 page_groups=np.sum(t.sizes // size), page_tail=np.sum(t.sizes % size),
                 complete_prefix=np.sum(full > 0), empty_prefix=np.sum(full == 0))
        for bucket in (True, False):
            hist = np.bincount(r[excepted == bucket], minlength=size)
            assert hist.sum() == np.sum(excepted == bucket)
            for k, val in enumerate(hist):
                g[("hit" if bucket else "end") + str(k)] += val
    for size in WINDOWS:
        # Entry into a run is the only fast path rebase point in this
        # model. At 271 a further rebase every 16 shorts is mandatory.
        # This conservative terminal model can exit early.
        eligible = ends[-1] - ends[starts] >= size
        assert not np.any(eligible[1:] & ~eligible[:-1])
        rest = ~eligible
        bases = np.where(eligible, short // 16 if size == 271 else 0, 0)
        book[f"window{size}"].update(
            starts=eligible.sum(), mass=short[eligible].sum(), hits=excepted[eligible].sum(),
            rest=rest.sum(), tail_short=short[rest].sum(), extra_views=bases.sum(),
            tail_hit=excepted[rest].sum(), tail_jump=(hit_width[rest] > 128).sum(),
            tail_jump_bytes=hit_width[rest & (hit_width > 128)].sum(),
            tail_bytes=(widths[rest]+hit_width[rest]).sum(),
            nonempty=np.sum(eligible & (short > 0)),
            end_pages=(~excepted & rest).sum(), remaining_arena=widths[eligible].sum())
        if size >= 4111:
            assert np.all(widths[eligible] <= 4096)


def buckets(t, bits, scale, c):
    # Keep literals 0..255. Short ordinals belong to the sealed prefix.
    # Appended edits and overflow both go to the exact dense suffix.
    w, n = t.widths, t.original
    stride = 1 << bits
    stop = (1 << min(16, 32-t.row["bits"])) - 1
    cap = 16*stride
    hz = np.bincount(t.codes, minlength=len(w))
    ids = np.full(len(w), -1, dtype=np.int64)
    for width in range(1,17):
        index = np.flatnonzero(w[:n] == width)
        step = (width+scale-1)//scale
        used = index[:stride//step]
        ids[used] = (width-1)*stride + np.arange(used.size)*step
    ok = ids >= 0
    assert np.array_equal(ids[:256], np.arange(256))
    assert (ids[ok]//stride+1 == w[ok]).all()
    assert np.unique(ids[ok]).size == ok.sum()
    top = int(cap + (~ok).sum())
    fit = top <= stop
    old_short = (w <= 16) & (np.arange(w.size) < n)
    spill = old_short & ~ok
    c.update(prefix=(spill.sum() == 0 and fit)*1, fit=int(fit),
             fit_bytes=int(fit)*t.row["program_bytes"], overflow=spill.sum(),
             overflow_visits=hz[spill].sum(), edit_escapes=hz[n:][w[n:] <= 16].sum(),
             all_short=hz[w <= 16].sum(), common=hz[ok].sum(), common_ids=ok.sum(),
             hole_bytes=cap*scale - w[ok].sum(), suffix_ids=(~ok).sum(),
             suffix_bytes=17*(~ok).sum())
    # Enumerate all eight 8-byte-aligned base placements in a line.
    # Count distinct occupied lines per 4 KiB index, not cache misses.
    base = ids[ok]*scale
    base_hz = hz[ok]
    for shift in range(0, 64, 8):
        c[f"split+{shift}"] += base_hz[((base + shift)%64) > 48].sum()
    live_lines, rev = np.unique(base[base_hz > 0]//64, return_inverse=True)
    occ = np.bincount(live_lines % 64, minlength=64)
    c.update(live_lines=len(live_lines), repeat_index=len(live_lines)-np.count_nonzero(occ),
             at_ninth=base_hz[base_hz > 0][occ[(live_lines%64)[rev]] > 8].sum())
    c["max_index"] = max(c["max_index"], occ.max())


def collect(split, layout):
    runs, permute = defaultdict(Counter), defaultdict(Counter)
    shapes, dense = defaultdict(Counter), Counter()
    for t in traces(split, layout):
        post = t.lengths > 16
        run_book(t, post, runs)
        run_book(t, post | (t.codes >= t.original), permute)
        for bits in (8, 9, 10):
            for scale in (8, 16):
                buckets(t, bits, scale, shapes[f"b{bits}s{scale}"])
        n, w = t.original, t.widths
        short = np.sum(w[:n] <= 16)
        swaps = np.sum(w[:short] > 16)
        assert swaps == np.sum(w[short:n] <= 16)
        dense.update(sealed=n, post=len(w), shorts=short, swaps=swaps,
                     pad4096=17*max(0,4096-len(w)), fits4096=int(len(w)<=4096),
                     short_home=int(short<=4096))
    assert runs["all"]["output"] == permute["all"]["output"]
    assert runs["all"]["shorts"] == permute["all"]["shorts"] + permute["all"]["except_short"]
    return dict(runs=runs, prefix=permute, buckets=shapes, dense=dense)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", choices=["train","held",*(f"c{i:02}" for i in range(8))], default="train")
    args = p.parse_args()
    a,b = [collect(args.split, layout) for layout in FLAGS]
    assert a == b
    print(json.dumps(a, indent=2, sort_keys=True, default=int))
