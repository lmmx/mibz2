#!/usr/bin/env python3
"""scr_claim.py (paid-inversion-climb, feed item scratch-residency): price ClaimDead, the no-RFO claim of a dead
scratch region by one fast-string store pass immediately before the stage that first stores into it.

Build-free. Counts: research/cost-map/results/block-costs.tsv (233 Open x1 blocks), the held-out census
map/census-data/results/distinct-s20-blocks.tsv (142 blocks) with the capture ratios of scr_attr.py
(out/scr_attr.json), the 16 shared captures for the ThinQ chunk rule and the Links tiling check. Prices: measured
values named inline (vocab/prices.md; synth/C/b-seed-sys-output-l3-evict--1--check.md s4.1; map/prices.md s(b)5;
synth/C/scripts/out/verify_mechanisms_classes.txt s2). Everything here is PRICED or UNKNOWN; nothing is timed.

    python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/scr_claim.py
"""
import csv
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
ROOT = INV.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402
from bands_census import shipped  # noqa: E402
from scr_attr import thinq_layout, C as CHUNK_RANKS  # noqa: E402

GHZ = 4.9
LINE = 64
BLOCKS_X4, OUT_X4 = 932, 838_800_784
KB_TO_BPB = 1e3 * BLOCKS_X4 / OUT_X4          # 1 KB a block (each of the 932 x4 Open blocks) = this many B/B
X1_BLOCKS = 233
# claim pass price per 64 B line (ns): floor = 64 B at 32 B a cycle; realistic = warm zero-fill at about 45 GB/s
# (dead-ends L280, frontier/dead-ends.tsv); high = pass1_out_zero_byte 0.045 ns/B (vocab/prices.md, 1T OLS)
CLAIM_NS = dict(floor=2 / GHZ, real=LINE / 45.0, high=LINE * 0.045)
MARGIN = 1.3                                   # checked-bookkeeping margin (synth/CAL/VERDICT.md)
CALL_NS = 35 / GHZ                             # rep stosb start-up a call
# no-RFO avoidance: fresh pages read 1.05 KiB of 4 KiB written, populated pages 4.01 (map/prices.md s(b)5)
F_NR = dict(ceil=1.0, real=(4.01 - 1.05) / 4.01)
# share of a block's stored-first lines fetched from DRAM at ten workers (#3936 replay: 16,400 of 22,106)
F_MISS = dict(ceil=1.0, real=16_400 / 22_106)
# stage CPI-type route excess, direct minus stream, ms x1 (E1 check s4.1); wiring's in-situ backend stall from the
# cold Links tail (vocab/prices.md, synth/INV1/wiring.md s1) replaces its 7.03
POOL = dict(wiring=7.63, chase=4.80, induction=2.54, pass1=3.29, mtf=1.47, huffman=0.0)
# share of that excess that is the RFO of the region's dead lines (ceiling 1.0); realistic values argued in the
# candidate file s2.4 (wiring: attributed directly to the cold tail)
ATTR = dict(wiring=1.0, chase=0.2, induction=0.3, pass1=0.5, mtf=0.3, huffman=0.0)
# per-line stall left after the claim, as a share (claimed line found in L3, not L2): wiring 1.0 of 7.49 ns
RESID = dict(wiring=1.0 / 7.49, chase=0.2, induction=0.2, pass1=0.3, mtf=0.2, huffman=0.0)
S_RZ = 186 / 233                               # Open blocks whose page tape the shipped record() re-zeroes (L278, VM)
N_ANCH = 96                                    # chase anchors (out_tail_tour.rs:13): one partial page each
FAULT_MS_PER_BPB = 4.47                        # DRAM-rate coupling of first touch (w-feed-w-composition C.3; UNKNOWN)
E2_WALL = lambda bpb: bpb * OUT_X4 / 33.9e9 * 1e3   # noqa: E731


def lines(b):
    return -(-int(b) // LINE)


def tiling_check():
    """Exactness witness for the Links claim: the bands' bottom intervals tile [0, m) exactly, so wiring stores
    every Links entry (and nothing reads the claimed tail before it does)."""
    out = []
    for b in blocks():
        B = load(b)
        sh = shipped(B)
        m = int(np.asarray(B.thin).sum())
        iv = []
        k0 = 0
        for (k_end, dst, _w) in sh["bands"]:
            iv.append((dst, dst + (k_end - k0)))
            k0 = k_end
        iv.sort()
        ok = iv[0][0] == 0 and iv[-1][1] == m and all(iv[i][1] == iv[i + 1][0] for i in range(len(iv) - 1))
        out.append(dict(tag=f"{b[0]}-b{b[1]}", m=m, bands=len(iv), tiles=bool(ok and k0 == m)))
    return out


def thinq_rule():
    """Pass 1 (held) variant: claim a 2 KiB chunk when taken iff its byte already filled one. Lines claimed and
    lines touched, from the replayed chunk layout."""
    tot = dict(touched=0, claimed=0, claimed_touched=0, m=0)
    for b in blocks():
        B = load(b)
        ext = thinq_layout(B)
        # recover each chunk's byte order: replay again with ownership (cheap: a second pass)
        L = np.asarray(B.L); thin = np.asarray(B.thin)
        owner = []
        fill = {}
        key = L.astype(np.int32) * 2 + thin.astype(np.int32)
        cut = np.flatnonzero(np.diff(key)) + 1
        st = np.concatenate(([0], cut)); en = np.concatenate((cut, [len(L)]))
        rank = 0
        for s_, e_ in zip(st, en):
            if not thin[s_]:
                continue
            a = int(L[s_]); w = int(e_ - s_)
            f = fill.get(a, CHUNK_RANKS)
            lo = rank & 0xFFFF
            if not (w <= 16 and f + w <= CHUNK_RANKS and lo + w < 65536):
                left = w
                while left:
                    if f == CHUNK_RANKS:
                        owner.append(a); f = 0
                    t = min(left, CHUNK_RANKS - f, 4); f += t; left -= t
            else:
                f += w
            fill[a] = f
            rank += w
        seen = {}
        for cid, (a, e) in enumerate(zip(owner, ext)):
            tl = lines(e)
            tot["touched"] += tl
            if seen.get(a, 0) >= 1:
                tot["claimed"] += 32
                tot["claimed_touched"] += tl
            seen[a] = seen.get(a, 0) + 1
        tot["m"] += int(thin.sum())
    tot["covered_share"] = tot["claimed_touched"] / tot["touched"]
    tot["overclaim_share"] = (tot["claimed"] - tot["claimed_touched"]) / tot["touched"]
    return tot


def regions_x1(g, ranks=False):
    """dead lines a block, per claimable region: (touched lines the claim covers, claimed lines, claim calls,
    per-unit trigger count)"""
    m, ns, init = g["m"], g["strips"], g["init_nodes"]
    hdr = 4 * (5 if ranks else 4) * ns
    hot_end = hdr + 16 * (init + 1)
    tail = max(0, 4 * m - hot_end)
    pages = g["num_pages"]
    tape_touch = 8 * pages - 336 if pages > 96 else 4 * pages
    tape_claim = 8 * pages + 28
    rezero_claim = 8 * (m // 256 + 98)
    wt = 256 + g["put_bytes"]
    r = dict(
        W=dict(stage="wiring", touch=lines(tail), claim=lines(tail), calls=1, units=0),
        X=dict(stage="chase", touch=tape_touch, claim=tape_claim, calls=-(-pages // 8), units=0,
               rezero=rezero_claim),
        E=dict(stage="induction", touch=lines(16 * (init + 1)) + lines(wt), claim=lines(16 * (init + 1)) + lines(wt) + 32,
               calls=1 + -(-wt // 4096), units=init),
        H=dict(stage="huffman", touch=lines(g["huff_syms"]), claim=lines(g["huff_syms"]) + 32,
               calls=-(-g["huff_syms"] // 4096), units=0),
    )
    if not ranks:
        rb = 2 * g["mtf_runs"] + g["huff_syms"] // 4
        r["M"] = dict(stage="mtf", touch=lines(rb), claim=lines(rb) + 32, calls=-(-rb // 4096), units=0)
    return r


def price(regs_list, sel, case, tq=None):
    """case 'ceil': floor costs, attribution 1, residual 0, f_miss = f_nr = 1; 'real': realistic, margin 1.3"""
    c_line = CLAIM_NS["floor"] if case == "ceil" else CLAIM_NS["real"] * MARGIN
    fm, fn = (F_MISS["ceil"], F_NR["ceil"]) if case == "ceil" else (F_MISS["real"], F_NR["real"])
    nb = len(regs_list)
    cost_ms = 0.0
    save_ms = 0.0
    rd_kb = wb_kb = 0.0
    items = {}
    by_stage_lines = {}
    for regs in regs_list:
        for k in sel:
            if k == "T":
                continue
            r = regs.get(k)
            if r is None:
                continue
            claim = r["claim"]
            extra = claim - r["touch"]
            if k == "X":
                # the shipped record() already re-zeroes the whole reserve on S_RZ of blocks: ClaimDead replaces
                # that work, removes its larger over-claim, and adds a claim only on the others
                net_claim = claim - S_RZ * r["rezero"]
                extra = (claim - r["touch"]) - S_RZ * (r["rezero"] - r["touch"])
                rfo_lines = (1 - S_RZ) * r["touch"]
            else:
                net_claim = claim
                rfo_lines = r["touch"]
            unit_ns = 0.0 if case == "ceil" else 0.3 * r["units"]
            c = (net_claim * c_line + r["calls"] * CALL_NS + unit_ns) * 1e-6
            cost_ms += c
            items[k] = items.get(k, 0.0) + c
            rd_kb += rfo_lines * LINE * fm * fn / 1e3
            wb_kb += extra * LINE / 1e3
            st = r["stage"]
            by_stage_lines[st] = by_stage_lines.get(st, 0) + r["touch"]
    for k in sel:
        if k == "T":
            continue
        st = {"W": "wiring", "X": "chase", "E": "induction", "H": "huffman", "M": "mtf"}[k]
        a = 1.0 if case == "ceil" else ATTR[st]
        res = 0.0 if case == "ceil" else RESID[st]
        save_ms += POOL[st] * a * (1 - res) * (nb / X1_BLOCKS)
    if "T" in sel and tq is not None:
        a = 1.0 if case == "ceil" else ATTR["pass1"]
        res = 0.0 if case == "ceil" else RESID["pass1"]
        cov = tq["covered_share"]
        tl = tq["touched"] / 16 * (26_567_581 / X1_BLOCKS) / (tq["m"] / 16)  # touched lines per x1 block
        claim_lines = tl * (cov + tq["overclaim_share"])
        c = claim_lines * nb * c_line * 1e-6
        cost_ms += c
        items["T"] = c
        save_ms += POOL["pass1"] * a * (1 - res) * cov * (nb / X1_BLOCKS)
        rd_kb += tl * cov * nb * LINE * fm * fn / 1e3
        wb_kb += tl * tq["overclaim_share"] * nb * LINE / 1e3
    per_blk_rd = rd_kb / nb
    per_blk_wb = wb_kb / nb
    return dict(case=case, sel="".join(sel), cost_ms_x1=round(cost_ms, 3), stall_saved_ms_x1=round(save_ms, 3),
                net_ms_x1=round(save_ms - cost_ms, 3), cost_items=({k: round(v, 3) for k, v in items.items()}),
                reads_removed_kb_block=round(per_blk_rd, 1), writebacks_added_kb_block=round(per_blk_wb, 1),
                dBpB=round(-(per_blk_rd - per_blk_wb) * KB_TO_BPB, 4))


def main():
    prod = [dict((k, int(float(v))) for k, v in r.items() if k != "block")
            for r in csv.DictReader(open(ROOT / "research/cost-map/results/block-costs.tsv"), delimiter="\t")
            if r["is_open"] == "1"]
    assert len(prod) == 233
    til = tiling_check()
    print("Links tiling (bands' bottom intervals tile [0, m)):", sum(t["tiles"] for t in til), "of", len(til))
    tq = thinq_rule()
    print("ThinQ chunk-at-take rule (byte already filled one): covers %.3f of touched lines, over-claims %.3f"
          % (tq["covered_share"], tq["overclaim_share"]))
    att = json.load(open(HERE / "out/scr_attr.json"))
    res = dict(tiling=til, thinq_rule=tq, prices=dict(CLAIM_NS=CLAIM_NS, MARGIN=MARGIN, F_NR=F_NR, F_MISS=F_MISS,
                                                      POOL=POOL, ATTR=ATTR, RESID=RESID, S_RZ=S_RZ),
               arms={})
    bodies = [("W",), ("W", "X"), ("W", "X", "E"), ("W", "X", "E", "H"), ("W", "T"), ("W", "X", "T"),
              ("W", "X", "E", "H", "T", "M"), ("X",), ("E",), ("H",), ("M",), ("T",)]
    for arm, ranks in (("master", False), ("pr3940", True)):
        regs = [regions_x1(g, ranks) for g in prod]
        res["arms"][arm] = {}
        print(f"\n[{arm}] per block dead lines: W {np.mean([r['W']['touch'] for r in regs]):.0f}, "
              f"X {np.mean([r['X']['touch'] for r in regs]):.0f} (re-zero {np.mean([r['X']['rezero'] for r in regs]):.0f}), "
              f"E {np.mean([r['E']['touch'] for r in regs]):.0f}, H {np.mean([r['H']['touch'] for r in regs]):.0f}"
              + (f", M {np.mean([r['M']['touch'] for r in regs]):.0f}" if not ranks else ""))
        for sel in bodies:
            if ranks and "M" in sel:
                sel = tuple(s for s in sel if s != "M")
            if not sel:
                continue
            row = {}
            for case in ("ceil", "real"):
                p = price(regs, sel, case, tq)
                row[case] = p
            res["arms"][arm]["".join(sel)] = row
            c, r = row["ceil"], row["real"]
            print(f"  {''.join(sel):8s} ceiling {c['net_ms_x1']:6.2f} (stall {c['stall_saved_ms_x1']:5.2f} - claim "
                  f"{c['cost_ms_x1']:4.2f}; dB/B {c['dBpB']:+.3f})   realistic {r['net_ms_x1']:6.2f} (stall "
                  f"{r['stall_saved_ms_x1']:5.2f} - claim {r['cost_ms_x1']:4.2f}; reads -{r['reads_removed_kb_block']:.0f} "
                  f"KB, wb {r['writebacks_added_kb_block']:+.0f} KB a block; dB/B {r['dBpB']:+.3f})")

    # composition (sub-additive): the mechanisms that shrink the set of missing dead lines scale ClaimDead
    base = res["arms"]["master"]["WX"]
    comp = {}
    om1_removed = 0.493
    om1_real, om1_ceil = 8.27, 12.73
    o4_cover = att["c2"]["master"]["covered_kb_block_tight"] / att["production"]["master"]["mean_kb"]["tail"]
    v1_cover = (att["production"]["master"]["mean_kb"]["syms"] + att["production"]["master"]["mean_kb"]["bitmaps"]) \
        / att["production"]["master"]["mean_kb"]["tail"]
    for name, scale, other in (("OM1", 1 - om1_removed, (om1_ceil, om1_real)),
                               ("#3936 O4 (word tape under the tail)", 1 - o4_cover, (None, None)),
                               ("W2 repair V1 (Syms + bitmaps under the tail)", 1 - v1_cover, (3.61, 1.25))):
        cc = base["ceil"]["stall_saved_ms_x1"] * scale - base["ceil"]["cost_ms_x1"] * scale
        rr = base["real"]["stall_saved_ms_x1"] * scale - base["real"]["cost_ms_x1"] * scale
        comp[name] = dict(scale=round(scale, 3), claimdead_wx_given_ceil=round(cc, 2), claimdead_wx_given_real=round(rr, 2),
                          other_ceil=other[0], other_real=other[1])
        print(f"\ncomposition with {name}: ClaimDead-WX scaled by {scale:.3f}: ceiling {cc:.2f}, realistic {rr:.2f}"
              + (f"; the other alone {other[0]} / {other[1]}" if other[0] else ""))
    res["composition"] = comp
    # traffic bound E2
    allb = res["arms"]["master"]["WXEHTM"]
    for case in ("ceil", "real"):
        bpb = 4.121 + allb[case]["dBpB"]
        print(f"E2 with every claim ({case}): {4.121:.3f} -> {bpb:.3f} B/B, wall floor {E2_WALL(4.121):.1f} -> "
              f"{E2_WALL(bpb):.1f} ms (10 GB/s = 83.9 ms); fault coupling {-allb[case]['dBpB'] * FAULT_MS_PER_BPB:.1f} ms x1 "
              f"(UNKNOWN transfer, not credited)")
    res["E2"] = {case: dict(bpb=round(4.121 + allb[case]["dBpB"], 3), wall=round(E2_WALL(4.121 + allb[case]["dBpB"]), 1))
                 for case in ("ceil", "real")}

    # held-out regime: per output byte, same per-line prices; stall per line from the x1 pools
    held = list(csv.DictReader(open(INV / "map/census-data/results/distinct-s20-blocks.tsv"), delimiter="\t"))
    rt = att["heldout"]["ratios"]
    hregs, nbytes = [], 0
    for r in held:
        m, ns, bands = int(r["m"]), int(r["strips"]), int(r["bands"])
        g = dict(m=m, strips=ns, init_nodes=int(rt["nodes_per_strip"] * ns), num_pages=m // 256 + 50,
                 put_bytes=int(rt["putb_per_strip"] * ns), huff_syms=int(rt["syms_per_m"] * m),
                 mtf_runs=int(rt["runs_per_m"] * m))
        hregs.append(regions_x1(g))
        nbytes += int(r["n"])
    x1_w = np.mean([regions_x1(g)["W"]["touch"] for g in prod])
    h_w = np.mean([h["W"]["touch"] for h in hregs])
    per_line_w = POOL["wiring"] / (x1_w * X1_BLOCKS) * 1e6          # ns a tail line, x1
    h = {}
    for case in ("ceil", "real"):
        c_line = CLAIM_NS["floor"] if case == "ceil" else CLAIM_NS["real"] * MARGIN
        a = 1.0 if case == "ceil" else ATTR["wiring"]
        res_ = 0.0 if case == "ceil" else RESID["wiring"]
        net_ns_blk = h_w * (per_line_w * a * (1 - res_) - c_line)
        # per x1-equivalent output volume (209.7 MB = 233 blocks of 900 KB)
        h[case] = dict(tail_lines_block=round(h_w), net_ms_per_x1_volume=round(net_ns_blk * 1e-6 * 209_697_662 / (nbytes / len(held)), 2))
    print(f"\nheld-out W: {h_w:.0f} tail lines a block (x1 {x1_w:.0f}); per-line stall {per_line_w:.2f} ns carried; "
          f"net ms per x1-equivalent volume: ceiling {h['ceil']['net_ms_per_x1_volume']}, realistic {h['real']['net_ms_per_x1_volume']}")
    res["heldout_W"] = h
    json.dump(res, open(HERE / "out/scr_claim.json", "w"), indent=1)


if __name__ == "__main__":
    main()
