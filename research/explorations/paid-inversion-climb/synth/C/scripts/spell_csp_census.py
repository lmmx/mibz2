#!/usr/bin/env python3
"""spell_csp_census.py: the counts that price class-split page spelling (CSP) on the shared captures.

Build-free. Reads the 16 captures (../../../captures/load.py) and research/cost-map/results/block-costs.tsv.
Tour words are the capture convention (word i = text[off[i] : off[i] + wlen[i]], output order); production's
word i is the capture's word i-1 shifted by one byte, so lengths, classes and order are the same sequence.
Segments follow the shipped chase: 96 anchors at retained ranks (root + k*m//96) % m (out_tail_tour.rs:979),
a segment runs from its anchor's visit to the next anchor's visit in tour order, and is cut into 256-code
pages (PAGE_CODES, out_tail_tour.rs:17).

    python3 spell_csp_census.py            # prints the per-block table and the pooled x1 / dev counts
    python3 spell_csp_census.py --json F   # also writes the pooled counts to F

Counted per block: codes m; classes (literal 1 B, short 2..16 B, LONG > 16 B); LONG length classes;
pages; LONGs a page; LONG offsets within 2- and 4-code checkpoint groups; adjacent LONG pairs; 64 B chunk
counts of LONG words (the >64 B copy loop's trip count); bytes a page (u16 page-relative offsets);
distinct LONG words; the class-ordered code space (256 + bands_short + bands_long against
TOP + 1 = 2^31 >> bits, x1 blocks only, from block-costs.tsv).
"""
import csv
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve()
INV = HERE.parents[3]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

REPO = HERE.parents[6]
PAGE = 256
ANCHORS = 96


def costs():
    out = {}
    with open(REPO / "research/cost-map/results/block-costs.tsv") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            out[int(r["block"])] = r
    return out


def census(B):
    wl = np.asarray(B.wlen, dtype=np.int64)
    m = len(wl)
    thin = np.asarray(B.thin)
    rank = np.cumsum(thin) - 1                      # retained rank d of each thin row
    d = rank[np.asarray(B.S)]                       # d of each tour visit, output order
    root = int(d[0])
    anchors = {(root + (k * m) // ANCHORS) % m for k in range(ANCHORS)}
    is_anchor = np.isin(d, np.fromiter(anchors, dtype=np.int64))
    starts = np.flatnonzero(is_anchor)
    if starts[0] != 0:
        starts = np.concatenate([[0], starts])
    ends = np.concatenate([starts[1:], [m]])
    long_ = wl > 16
    lit = wl == 1
    short = (wl >= 2) & (wl <= 16)
    pages = []                                       # (start, end) code ranges
    for s, e in zip(starts.tolist(), ends.tolist()):
        for p in range(s, e, PAGE):
            pages.append((p, min(p + PAGE, e)))
    pl = np.array([long_[a:b].sum() for a, b in pages])
    pbytes = np.array([wl[a:b].sum() for a, b in pages])
    pcodes = np.array([b - a for a, b in pages])
    # position of each LONG inside its page, and inside 2- and 4-code groups of its page
    pos_in_page = np.empty(m, dtype=np.int64)
    for a, b in pages:
        pos_in_page[a:b] = np.arange(b - a)
    li = np.flatnonzero(long_)
    r2 = pos_in_page[li] % 2
    r4 = pos_in_page[li] % 4
    lw = wl[li]
    chunks64 = np.maximum(0, (lw - 1) // 64)        # full 64 B iterations of the > 64 B loop (bl64 shape)
    adj = int((long_[1:] & long_[:-1]).sum())
    # distinct LONG words (production dedups LONG codes by content)
    text = np.asarray(B.text)
    off = np.asarray(B.off)
    tt = np.concatenate([text, text])
    lset = {tt[o:o + w].tobytes() for o, w in zip(off[li].tolist(), lw.tolist())}
    # transitions of the shipped entry branch (code class sequence short/LONG)
    trans = int((long_[1:] != long_[:-1]).sum())
    return dict(
        tag=B.meta["tag"], idx=B.meta["idx"], n=int(wl.sum()), m=m,
        lit=int(lit.sum()), short=int(short.sum()), long=int(long_.sum()),
        long_bytes=int(lw.sum()),
        la_17_32=int(((lw > 16) & (lw <= 32)).sum()), la_33_64=int(((lw > 32) & (lw <= 64)).sum()),
        lb_65_128=int(((lw > 64) & (lw <= 128)).sum()), lb_129_256=int(((lw > 128) & (lw <= 256)).sum()),
        lb_gt256=int((lw > 256).sum()), long_max=int(lw.max()),
        chunks64=int(chunks64.sum()),
        pages=len(pages), full_pages=int((pcodes == PAGE).sum()),
        pages_no_long=int((pl == 0).sum()), page_long_mean=float(pl.mean()),
        page_bytes_max=int(pbytes.max()), pages_bytes_gt_65535=int((pbytes > 65535).sum()),
        r2_1=int((r2 == 1).sum()), r4_hist=[int((r4 == k).sum()) for k in range(4)],
        adj_long_pairs=adj, class_transitions=trans, distinct_long=len(lset),
        segments=len(starts),
    )


def main():
    ct = costs()
    rows = []
    for b in blocks():
        B = load(b)
        r = census(B)
        if r["tag"] == "x1":
            c = ct[r["idx"]]
            mm = int(c["m"])
            bits = (mm - 1).bit_length()
            r["bits"] = bits
            r["top_plus_1"] = (2 ** 31 - 1 >> bits) + 1
            r["codes_upper"] = 256 + int(c["bands_short"]) + int(c["bands_long"])
            r["prod_pages"] = int(c["num_pages"])
        rows.append(r)
        print(json.dumps(r))
    pooled = {}
    for tag in ("x1", "dev"):
        sel = [r for r in rows if r["tag"] == tag]
        keys = [k for k, v in sel[0].items() if isinstance(v, int) and k not in ("idx", "bits", "top_plus_1",
                                                                                 "long_max", "page_bytes_max")]
        s = {k: sum(r[k] for r in sel) for k in keys}
        s["r4_hist"] = [sum(r["r4_hist"][k] for r in sel) for k in range(4)]
        s["long_max"] = max(r["long_max"] for r in sel)
        s["page_bytes_max"] = max(r["page_bytes_max"] for r in sel)
        s["blocks"] = len(sel)
        pooled[tag] = s
        m, L = s["m"], s["long"]
        print(f"== {tag}: blocks {len(sel)} m {m} n {s['n']} bytes/visit {s['n'] / m:.3f}")
        print(f"   literal {s['lit'] / m:.4f} short {s['short'] / m:.4f} LONG {L / m:.4f} "
              f"LONG bytes {s['long_bytes'] / s['n']:.4f} mean LONG {s['long_bytes'] / L:.1f} B")
        print(f"   LONG classes: 17-32 {s['la_17_32'] / L:.4f} 33-64 {s['la_33_64'] / L:.4f} "
              f"65-128 {s['lb_65_128'] / L:.4f} 129-256 {s['lb_129_256'] / L:.4f} >256 {s['lb_gt256'] / L:.4f}; "
              f"max {s['long_max']}")
        print(f"   pages {s['pages']} (full {s['full_pages']}), LONG a page {L / s['pages']:.2f}, "
              f"pages without LONG {s['pages_no_long'] / s['pages']:.4f}; max page bytes {s['page_bytes_max']} "
              f"(pages > 65535 B: {s['pages_bytes_gt_65535']})")
        print(f"   LONG at odd offset (2-group fix-up) {s['r2_1'] / L:.4f}; 4-group r hist "
              f"{[round(x / L, 4) for x in s['r4_hist']]}")
        print(f"   adjacent LONG pairs {s['adj_long_pairs'] / L:.4f} per LONG; class transitions "
              f"{s['class_transitions'] / L:.3f} per LONG; 64 B loop iterations {s['chunks64'] / L:.3f} per LONG")
        print(f"   distinct LONG words {s['distinct_long']} ({L / s['distinct_long']:.1f} visits each)")
        if tag == "x1":
            print(f"   code space: max (256 + bands_short + bands_long) / (TOP + 1) = "
                  f"{max(r['codes_upper'] / r['top_plus_1'] for r in sel):.4f}; "
                  f"modelled pages / production num_pages = {s['pages'] / s['prod_pages']:.4f}")
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(pooled, indent=1) + "\n")


if __name__ == "__main__":
    main()
