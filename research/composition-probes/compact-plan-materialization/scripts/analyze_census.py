#!/usr/bin/env python3
"""Analyze exact scratch-materialization census from census.tsv."""
import csv
import math
import statistics
import sys
from collections import defaultdict

def pct(vals, p):
    if not vals:
        return 0
    s = sorted(vals)
    idx = min(len(s) - 1, max(0, int(round(p * (len(s) - 1)))))
    return s[idx]

def fmt_stats(vals, unit=1.0, dec=1):
    if not vals:
        return "0"
    u = [v / unit for v in vals]
    return (f"mean {statistics.mean(u):.{dec}f}, med {statistics.median(u):.{dec}f}, "
            f"p95 {pct(u, 0.95):.{dec}f}, max {max(u):.{dec}f}")

def main():
    path = sys.argv[1]
    by_corpus = defaultdict(list)
    with open(path, newline="") as f:
        for row in csv.DictReader(f, delimiter="\t"):
            by_corpus[row["corpus"]].append(row)

    for corpus, rows in by_corpus.items():
        prog = [r for r in rows if r["route"] == "prog"]
        non_prog = [r for r in rows if r["route"] != "prog"]
        print(f"\n{'='*80}")
        print(f"CORPUS: {corpus}  total_blocks={len(rows)}  prog={len(prog)}  non_prog={len(non_prog)}")
        if non_prog:
            ll_caps = [int(r["mtf_ll_cap"]) for r in non_prog]
            rec_caps = [int(r["runs_rec_cap"]) for r in non_prog]
            ns_np = [int(r["n"]) for r in non_prog]
            print(f"  non_prog n: {fmt_stats(ns_np, 1024, 1)} KiB | mtf_ll_cap: {fmt_stats(ll_caps, 1024, 1)} KiB | runs_rec_cap: {fmt_stats(rec_caps, 1024, 1)} KiB")
        if not prog:
            continue

        gi = lambda r, k: int(r[k])
        gf = lambda r, k: float(r[k])

        checks_bad = sum(1 for r in prog if r["check_ok"] != "true")
        print(f"  visits==m check mismatches: {checks_bad}")

        print(f"\n  [1] BLOCK GEOMETRY (n={len(prog)} Program blocks)")
        print(f"    n (raw BWT):  {fmt_stats([gi(r,'n') for r in prog], 1024)} KiB")
        print(f"    out_len:      {fmt_stats([gi(r,'out_len') for r in prog], 1024)} KiB")
        print(f"    m (retained): {fmt_stats([gi(r,'m') for r in prog], 1000)} k  ({statistics.mean(gi(r,'m')/gi(r,'n') for r in prog)*100:.2f}% of n)")
        print(f"    ns (strips):  {fmt_stats([gi(r,'ns') for r in prog], 1000)} k")
        print(f"    vocab:        {fmt_stats([gi(r,'vocab') for r in prog], 1, 0)}  (max_code_seen max={max(gi(r,'max_code_seen') for r in prog)})")
        bits_dist = defaultdict(int)
        for r in prog:
            bits_dist[gi(r, "bits")] += 1
        print(f"    bits(m) dist: {dict(sorted(bits_dist.items()))}")

        print(f"\n  [2] PLAN->FINISH BUFFER::PRE (PAGE TAPE, u16 per code, 512 B pages)")
        pre_len = [gi(r, "pre_len") for r in prog]
        pre_cap = [gi(r, "pre_cap") for r in prog]
        touched_pages = [gi(r, "num_pages") * 512 for r in prog]
        live_u16 = [gi(r, "m") * 2 for r in prog]
        tail_waste = [gi(r, "seg_tail_wasted") for r in prog]
        unused_pages = [(gi(r, "max_pages") - gi(r, "num_pages")) * 512 for r in prog]
        print(f"    pre.len (alloc/zero-filled): {fmt_stats(pre_len, 1024)} KiB | pre.cap: {fmt_stats(pre_cap, 1024)} KiB")
        print(f"    num_pages*512 (touched):     {fmt_stats(touched_pages, 1024)} KiB ({fmt_stats([gi(r,'num_pages') for r in prog], 1, 0)} pages)")
        print(f"    m*2 (exact u16 codes):       {fmt_stats(live_u16, 1024)} KiB")
        print(f"    96-seg tail waste:           {fmt_stats(tail_waste, 1024)} KiB ({sum(tail_waste)/sum(touched_pages)*100:.2f}% of touched)")
        print(f"    unused reserved pages:       {fmt_stats(unused_pages, 1024)} KiB ({sum(unused_pages)/sum(pre_len)*100:.2f}% of pre.len)")

        tot_v = sum(gi(r, "visits") for r in prog)
        print(f"\n  [3] TAPE CODE-ID DISTRIBUTION ({tot_v:,} total visits)")
        buckets = [
            ("<128", "visits_lt128"),
            ("<256 (lit)", "visits_lt256"),
            ("256..511", "visits_256_511"),
            ("512..1023", "visits_512_1023"),
            ("1024..2047", "visits_1024_2047"),
            ("2048..4095", "visits_2048_4095"),
            ("4096..8191", "visits_4096_8191"),
            ("8192..16383", "visits_8192_16383"),
            ("16384+", "visits_16384_plus"),
        ]
        for label, key in buckets:
            cnt = sum(gi(r, key) for r in prog)
            print(f"    {label:12s}: {cnt:10,d}  ({cnt/tot_v*100:5.2f}%)")
        v_short8 = sum(gi(r, "visits_short_le8") for r in prog)
        v_long = sum(gi(r, "visits_long") for r in prog)
        v_lit_r8 = sum(gi(r, "lit_in_runs_ge8") for r in prog)
        r4 = sum(gi(r, "lit_runs_ge4") for r in prog)
        r8 = sum(gi(r, "lit_runs_ge8") for r in prog)
        print(f"    lit_or_len<=8 visits: {v_short8:,} ({v_short8/tot_v*100:.2f}%) | LONG visits: {v_long:,} ({v_long/tot_v*100:.2f}%)")
        print(f"    lit runs >=4: {r4:,} | >=8: {r8:,} ({v_lit_r8:,} visits = {v_lit_r8/tot_v*100:.2f}% of all visits)")
        mean_H = sum(gf(r, "entropy_bits") * gi(r, "visits") for r in prog) / tot_v
        print(f"    weighted code entropy: {mean_H:.2f} bits/visit ({mean_H/8*tot_v/len(prog)/1024:.1f} KiB/blk floor)")

        tot_u16 = sum(gi(r, "m") * 2 for r in prog)
        tot_mask8 = sum(gi(r, "tape_mask8") for r in prog)
        tot_tag128 = sum(gi(r, "tape_tag128") for r in prog)
        tot_fixed = sum(gi(r, "tape_fixed_bytes") for r in prog)
        tot_split = sum(gi(r, "tape_split") for r in prog)
        fb_dist = defaultdict(int)
        for r in prog:
            fb_dist[gi(r, "tape_fixed_bits")] += 1
        print(f"\n    TAPE ENCODING COMPARISON (live bytes, excluding page tail waste unless noted):")
        print(f"      touched u16 paged (base): {sum(touched_pages)/len(prog)/1024:6.1f} KiB/blk  (100.0%)  {sum(touched_pages)/len(prog)/64:6.0f} lines/blk")
        print(f"      tight u16 (no seg tails): {tot_u16/len(prog)/1024:6.1f} KiB/blk  ({tot_u16/sum(touched_pages)*100:5.1f}%)  delta {-((sum(touched_pages)-tot_u16)/len(prog)/1024):+.1f} KiB")
        print(f"      mask8 (1b+u8/u16):        {tot_mask8/len(prog)/1024:6.1f} KiB/blk  ({tot_mask8/sum(touched_pages)*100:5.1f}%)  delta {-((sum(touched_pages)-tot_mask8)/len(prog)/1024):+.1f} KiB")
        print(f"      split-plane (lo+1b+hi):   {tot_split/len(prog)/1024:6.1f} KiB/blk  ({tot_split/sum(touched_pages)*100:5.1f}%)  delta {-((sum(touched_pages)-tot_split)/len(prog)/1024):+.1f} KiB")
        print(f"      tag128 (<128=1B,else 2B): {tot_tag128/len(prog)/1024:6.1f} KiB/blk  ({tot_tag128/sum(touched_pages)*100:5.1f}%)  delta {-((sum(touched_pages)-tot_tag128)/len(prog)/1024):+.1f} KiB")
        print(f"      fixed b-bit packed:       {tot_fixed/len(prog)/1024:6.1f} KiB/blk  ({tot_fixed/sum(touched_pages)*100:5.1f}%)  delta {-((sum(touched_pages)-tot_fixed)/len(prog)/1024):+.1f} KiB  bits_dist={dict(sorted(fb_dist.items()))}")
        # What about tight 1-bit + var-code with lit/256..511? Compute exact 1B-tag-ish bound:
        # 2-bit tag per code: 00=<256 (1B), 01=256..4095? No, 10b=1024, 12b=4096.
        # Compute packed-12b-with-esc or literal-byte + 14b!
        ent_bytes = mean_H / 8 * tot_v
        print(f"      entropy floor (ideal):    {ent_bytes/len(prog)/1024:6.1f} KiB/blk  ({ent_bytes/sum(touched_pages)*100:5.1f}%)  delta {-((sum(touched_pages)-ent_bytes)/len(prog)/1024):+.1f} KiB")
        print(f"      next_page (u16):          {sum(gi(r,'next_page_len')*2 for r in prog)/len(prog):.0f} B/blk (cap {sum(gi(r,'next_page_cap')*2 for r in prog)/len(prog):.0f} B) | segments: {sum(gi(r,'segments_len')*6 for r in prog)/len(prog):.0f} B/blk")

        print(f"\n  [4] PLAN->FINISH PROGRAM DICTIONARY (slots[16] + widths[u8] + long)")
        slots_live = [gi(r, "vocab") * 16 for r in prog]
        slots_cap = [gi(r, "slots_cap") * 16 for r in prog]
        widths_live = [gi(r, "vocab") for r in prog]
        widths_cap = [gi(r, "widths_cap") for r in prog]
        long_len = [gi(r, "long_len") for r in prog]
        long_cap = [gi(r, "long_cap") for r in prog]
        tot_dict_base = sum(slots_live) + sum(widths_live) + sum(long_len)
        tot_dict_cap = sum(slots_cap) + sum(widths_cap) + sum(long_cap)
        dead_c = sum(gi(r, "dead_codes_ge256") for r in prog)
        live_c = sum(gi(r, "live_codes_ge256") for r in prog)
        dead_lb = sum(gi(r, "dead_long_bytes") for r in prog)
        live_lb = sum(gi(r, "live_long_bytes") for r in prog)
        print(f"    slots live:   {fmt_stats(slots_live, 1024)} KiB | cap: {fmt_stats(slots_cap, 1024)} KiB")
        print(f"    widths live:  {fmt_stats(widths_live, 1024)} KiB | cap: {fmt_stats(widths_cap, 1024)} KiB")
        print(f"    long live:    {fmt_stats(long_len, 1024)} KiB | cap: {fmt_stats(long_cap, 1024)} KiB")
        print(f"    TOTAL live:   {tot_dict_base/len(prog)/1024:.1f} KiB/blk | cap: {tot_dict_cap/len(prog)/1024:.1f} KiB/blk")
        print(f"    codes >=256:  live={live_c:,}  dead={dead_c:,} ({dead_c/(live_c+dead_c)*100:.2f}% dead!)")
        print(f"    long bytes:   live={live_lb:,}  dead={dead_lb:,} ({dead_lb/(live_lb+dead_lb+1e-9)*100:.2f}% dead!)")

        # Aggregate word length histogram
        wh = [0] * 18
        for r in prog:
            parts = [int(x) for x in r["w_hist"].split(",")]
            for i, x in enumerate(parts):
                wh[i] += x
        tot_ge256 = sum(wh)
        print(f"    word len hist (>=256, {tot_ge256:,} codes):")
        print("      " + " ".join(f"{'LONG' if i==17 else i}:{wh[i]}({wh[i]/tot_ge256*100:.1f}%)" for i in range(18) if wh[i] > 0))

        # Dictionary alternatives (per block mean KiB)
        nb = len(prog)
        non_lit = [gi(r, "vocab") - 256 for r in prog]
        d0 = tot_dict_base
        d1 = sum((gi(r, "vocab") - 256) * 17 + gi(r, "long_len") for r in prog) # elide 0..256
        d1_nib = sum((gi(r, "vocab") - 256) * 16 + (gi(r, "vocab") - 256 + 1) // 2 + gi(r, "long_len") for r in prog)
        # D2: inline8 + overflow (8B slot + 1B len + long + gt8_bytes + 4B? actually long holds gt8_bytes, slot holds (off:32,len:32))
        d2 = sum((gi(r, "vocab") - 256) * 9 + gi(r, "long_len") + gi(r, "inline_gt8_bytes" if "inline_gt8_bytes" in r else "gt8_bytes") for r in prog)
        # D5: inline4 + overflow
        d5 = sum((gi(r, "vocab") - 256) * 5 + gi(r, "long_len") + gi(r, "gt4_bytes") for r in prog)
        # D8: inline12 + overflow
        d8 = sum((gi(r, "vocab") - 256) * 13 + gi(r, "long_len") + gi(r, "gt12_bytes") for r in prog)
        # D4: flat slab + u32 (offset:20, len:12) per code >= 256 (zero 16B slot padding!)
        d4 = sum((gi(r, "vocab") - 256) * 4 + gi(r, "w_bytes_ge256") + gi(r, "long_len") for r in prog)
        # D4_live: flat slab + u32, dead codes & dead long pruned
        d4_live = sum(gi(r, "live_codes_ge256") * 4 + gi(r, "w_bytes_live_ge256") + gi(r, "live_long_bytes") for r in prog)
        # D2_live: inline8 + live long pruned
        # (upper bound ignoring exact live gt8 split)
        d1_live_long = sum((gi(r, "vocab") - 256) * 17 + gi(r, "live_long_bytes") for r in prog)
        # D_slab_off_only: u32 offset array (vocab-256+1)*4 + packed bytes (no len field needed, len = off[i+1]-off[i]!)
        d_off = sum((gi(r, "vocab") - 255) * 4 + gi(r, "w_bytes_ge256") + gi(r, "long_len") for r in prog)
        # D_inl8_packed: inline7 (7B + 1B len in one u64!) + overflow for len>7
        # Approximation using gt8:
        d_u64 = sum((gi(r, "vocab") - 256) * 8 + gi(r, "long_len") + gi(r, "gt8_bytes") for r in prog)
        print(f"\n    DICT ENCODING COMPARISON (live bytes/blk):")
        for lbl, tot in [
            ("D0 shipped slots16+w+long", d0),
            ("D1 elide 0..256 (-4.25 KiB)", d1),
            ("D1+live_long prune", d1_live_long),
            ("D1+nibble widths", d1_nib),
            ("D8 inline12+w+overflow", d8),
            ("D2 inline8+w+overflow", d2),
            ("D_u64 (inline7+len in 8B)~", d_u64),
            ("D5 inline4+w+overflow", d5),
            ("D4 u32(off,len)+flat slab", d4),
            ("D4+live-only prune", d4_live),
        ]:
            print(f"      {lbl:30s}: {tot/nb/1024:6.1f} KiB/blk  ({tot/d0*100:5.1f}%)  delta {(tot-d0)/nb/1024:+6.1f} KiB")

        print(f"\n  [5] PLAN-TIME BUFFERS (PER WORKER, ACTIVE DURING PLAN)")
        edges_len_b = [gi(r, "edges_len") * 4 for r in prog]
        edges_cap_b = [gi(r, "edges_cap") * 4 for r in prog]
        edges_17ns = [(17 * gi(r, "ns") + 12) * 4 for r in prog]
        edges_14ns = [(14 * gi(r, "ns") + 12) * 4 for r in prog]
        edges_12ns = [(12 * gi(r, "ns") + 12) * 4 for r in prog]
        edges_m = [gi(r, "m") * 4 for r in prog]
        gt_m = sum(1 for r in prog if (17 * gi(r, "ns") + 12) > gi(r, "m"))
        gt_m_14 = sum(1 for r in prog if (14 * gi(r, "ns") + 12) > gi(r, "m"))
        nodes_b = [gi(r, "nodes_used") * 16 for r in prog]
        print(f"    edges.len:     {fmt_stats(edges_len_b, 1024)} KiB | cap: {fmt_stats(edges_cap_b, 1024)} KiB")
        print(f"    17*ns+12:      {fmt_stats(edges_17ns, 1024)} KiB  (> m on {gt_m}/{nb} blocks!)")
        print(f"    14*ns+12:      {fmt_stats(edges_14ns, 1024)} KiB  (> m on {gt_m_14}/{nb} blocks!)")
        print(f"    m*4 (links):   {fmt_stats(edges_m, 1024)} KiB | nodes*16: {fmt_stats(nodes_b, 1024)} KiB")
        rle_len_b = [gi(r, "rle_len") for r in prog]
        rle_cap_b = [gi(r, "rle_cap") for r in prog]
        rle_tape_b = [gi(r, "rle_tape_off") for r in prog]
        flat_stop_b = [gi(r, "flat_stop") for r in prog]
        flat_limit_b = [gi(r, "flat_limit") for r in prog]
        rle_live_union = [gi(r, "rle_tape_off") + gi(r, "flat_stop") for r in prog]
        rle_wasted = [gi(r, "rle_len") - (gi(r, "rle_tape_off") + gi(r, "flat_stop")) for r in prog]
        q_exact = [gi(r, "m") * 2 for r in prog]
        q_waste = [gi(r, "rle_tape_off") - gi(r, "m") * 2 for r in prog]
        print(f"    s.rle len:     {fmt_stats(rle_len_b, 1024)} KiB | cap: {fmt_stats(rle_cap_b, 1024)} KiB")
        print(f"    queues bytes:  {fmt_stats(rle_tape_b, 1024)} KiB (vs m*2={statistics.mean(q_exact)/1024:.1f} KiB; chunk+tail waste={statistics.mean(q_waste)/1024:.1f} KiB)")
        print(f"    flat_stop:     {fmt_stats(flat_stop_b, 1024)} KiB (limit {fmt_stats(flat_limit_b, 1024)} KiB)")
        print(f"    rle LIVE union:{fmt_stats(rle_live_union, 1024)} KiB | UNTOUCHED gap: {fmt_stats(rle_wasted, 1024)} KiB")

        strips_b = [gi(r, "strips_len") * 4 for r in prog]
        strips_cap_b = [gi(r, "strips_cap") * 4 for r in prog]
        tot_ns = sum(gi(r, "ns") for r in prog)
        print(f"    ranks.strips:  {fmt_stats(strips_b, 1024)} KiB | cap: {fmt_stats(strips_cap_b, 1024)} KiB")
        print(f"    strip width:   <=127:{sum(gi(r,'strip_le127') for r in prog)/tot_ns*100:.1f}%  <=255:{sum(gi(r,'strip_le255') for r in prog)/tot_ns*100:.1f}%  <=4095:{sum(gi(r,'strip_le4095') for r in prog)/tot_ns*100:.1f}%  <=65535:{sum(gi(r,'strip_le65535') for r in prog)/tot_ns*100:.1f}%  max_w={max(gi(r,'strip_max_w') for r in prog)} max_tb={max(gi(r,'strip_max_tb') for r in prog)}")
        print(f"    ranks.lit+one: {fmt_stats([(gi(r,'lit_cap')+gi(r,'one_cap'))*8 for r in prog], 1024)} KiB")
        print(f"    open.bands:    {fmt_stats([gi(r,'bands_len')*8 for r in prog], 1024)} KiB | cap: {fmt_stats([gi(r,'bands_cap')*8 for r in prog], 1024)} KiB")
        print(f"    rle_meta cap:  {fmt_stats([gi(r,'rm_cap_bytes') for r in prog], 1024)} KiB | aa={statistics.mean(gi(r,'rm_aa') for r in prog):.0f} suf={statistics.mean(gi(r,'rm_suf') for r in prog):.0f} int={statistics.mean(gi(r,'rm_int') for r in prog):.0f} hits={statistics.mean(gi(r,'rm_hits') for r in prog):.0f} rev={statistics.mean(gi(r,'rm_rev') for r in prog):.0f}")

if __name__ == "__main__":
    main()
