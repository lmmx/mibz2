#!/usr/bin/env python3
"""Summarize scratch-materialization census JSONL across corpora."""
import json, sys, statistics
from collections import defaultdict

def med(xs):
    return statistics.median(xs) if xs else 0

def mean(xs):
    return statistics.mean(xs) if xs else 0

def p95(xs):
    if not xs:
        return 0
    s = sorted(xs)
    return s[int(0.95 * (len(s) - 1))]

def main():
    path = sys.argv[1]
    by_corpus = defaultdict(list)
    with open(path) as f:
        for line in f:
            row = json.loads(line)
            by_corpus[row["corpus"]].append(row)

    for corp, rows in by_corpus.items():
        prog = [r for r in rows if r["route"] == "program"]
        setl = [r for r in rows if r["route"] == "settled"]
        fb = [r for r in rows if r["route"] == "fallback"]
        print(f"\n==================================================================")
        print(f"CORPUS: {corp} (total={len(rows)}: program={len(prog)}, settled={len(setl)}, fallback={len(fb)})")
        print(f"==================================================================")
        if fb:
            ns = [r["n"] for r in fb]
            pcs = [r["pre_c"] for r in fb]
            lls = [r["ll_c"] for r in fb]
            rrs = [r["rr_l"] for r in fb]
            print(f"  [fallback/non-open] n mean={mean(ns):,.0f} med={med(ns):,.0f} max={max(ns):,.0f} | pre_cap med={med(pcs):,.0f} | ll_cap max={max(lls):,.0f} | runs med={med(rrs):,.0f}")
        if not prog:
            continue

        np_ = len(prog)
        tot_n = sum(r["n"] for r in prog)
        tot_m = sum(r["m"] for r in prog)
        print(f"\n  --- Shape ({np_} Open Program blocks) ---")
        print(f"  n:       mean={tot_n/np_:,.0f} med={med([r['n'] for r in prog]):,.0f} max={max(r['n'] for r in prog):,.0f}")
        print(f"  m:       mean={tot_m/np_:,.0f} med={med([r['m'] for r in prog]):,.0f} max={max(r['m'] for r in prog):,.0f} ({100*tot_m/tot_n:.1f}% of n)")
        print(f"  ns:      mean={mean([r['ns'] for r in prog]):,.0f} med={med([r['ns'] for r in prog]):,.0f} max={max(r['ns'] for r in prog):,.0f}")
        print(f"  syms:    mean={mean([r['syms_len'] for r in prog]):,.0f} med={med([r['syms_len'] for r in prog]):,.0f} max={max(r['syms_len'] for r in prog):,.0f}")
        print(f"  ed_len:  mean={mean([r['ed_len'] for r in prog]):,.0f} med={med([r['ed_len'] for r in prog]):,.0f} (rle_ok={sum(1 for r in prog if r['rle_ok'])}/{np_})")

        # B. M1 Page Tape
        tot_pm = sum(r["pm"] for r in prog)
        tot_raw = tot_pm * 2
        print(f"\n  --- M1: Page Tape ({tot_pm:,} codes, raw u16={tot_raw/np_:,.0f} B/blk) ---")
        print(
            f"  codes:   lit(<256)={100*sum(r['c_lit'] for r in prog)/tot_pm:.2f}%"
            f" | 256-511={100*sum(r['c_256'] for r in prog)/tot_pm:.2f}%"
            f" | 512-1023={100*sum(r['c_512'] for r in prog)/tot_pm:.2f}%"
            f" | 1024-2047={100*sum(r['c_1024'] for r in prog)/tot_pm:.2f}%"
            f" | 2048-4095={100*sum(r['c_2048'] for r in prog)/tot_pm:.2f}%"
            f" | 4096-8191={100*sum(r['c_4096'] for r in prog)/tot_pm:.2f}%"
            f" | >=8192={100*sum(r['c_ge8192'] for r in prog)/tot_pm:.2f}%"
            f" | max={max(r['c_max'] for r in prog)}"
        )
        for label, key in [
            ("esc255 (<255=1B, else 3B)", "e255"),
            ("esc240 (<240=1B, <4080=2B, else 3B)", "e240"),
            ("esc224 (<224=1B, <8160=2B, else 3B)", "e224"),
            ("esc192 (<192=1B, <16320=2B, else 3B)", "e192"),
            ("utf8 (<128=1B, <16384=2B, else 3B)", "u8_128"),
            ("mask16 (2B+16B+wide*1B)", "m16"),
            ("mask32 (4B+32B+wide*1B)", "m32"),
            ("mask64 (8B+64B+wide*1B)", "m64"),
            ("top240 (1B top240, 2B rest)", "t240"),
        ]:
            s = sum(r[key] for r in prog)
            print(f"  {label:38s}: {s/np_:9,.0f} B/blk ({s/tot_pm:.3f} B/code, {100*(s/tot_raw - 1):+6.2f}%)")
        al16 = 100 * sum(r["m16_al"] for r in prog) / sum(r["m16_g"] for r in prog)
        al32 = 100 * sum(r["m32_al"] for r in prog) / sum(r["m32_g"] for r in prog)
        print(f"  all-lit groups: G=16 {al16:.2f}% | G=32 {al32:.2f}%")
        h0m = mean([r["h0"] for r in prog])
        print(f"  adj_eq: {100*sum(r['adj_eq'] for r in prog)/tot_pm:.2f}% | H0 entropy mean: {h0m:.2f} bits/code ({h0m/8:.3f} B/code)")
        tw256_pct = 100 * sum(r["ptw256"] for r in prog) / sum(r["pp256"] * 512 for r in prog)
        tw1024_pct = 100 * sum(r["ptw1024"] for r in prog) / sum(r["pp1024"] * 2048 for r in prog)
        print(f"  pages/tails: pp256 mean={mean([r['pp256'] for r in prog]):.1f} (tail waste={mean([r['ptw256'] for r in prog]):,.0f} B, {tw256_pct:.1f}% of 512B pages)")
        print(f"               pp1024 mean={mean([r['pp1024'] for r in prog]):.1f} (tail waste={mean([r['ptw1024'] for r in prog]):,.0f} B, {tw1024_pct:.1f}% of 2KiB pages!)")
        print(f"               slack256={mean([r['psl256'] for r in prog]):,.0f} B | next_page={mean([r['pnp_b'] for r in prog]):,.0f} B | scratch_len={mean([r['pscr_l'] for r in prog]):,.0f} B")

        # C. M2 Dictionary
        tot_dc = sum(r["dc"] for r in prog)
        tot_dw = tot_dc - 256 * np_
        tot_slots = tot_dc * 16
        tot_widths = tot_dc
        tot_long = sum(r["dll"] for r in prog)
        tot_cur_dict = tot_slots + tot_widths + tot_long
        print(f"\n  --- M2: Dictionary (slots+widths+long = {tot_cur_dict/np_:,.0f} B/blk) ---")
        print(f"  codes:   mean={tot_dc/np_:,.0f} (words={tot_dw/np_:,.0f}, dead={sum(r['ddead'] for r in prog)/np_:,.0f} [{100*sum(r['ddead'] for r in prog)/max(1,tot_dw):.2f}%])")
        print(f"  current: slots={tot_slots/np_:,.0f} B (dead_lits=4,096 B) | widths={tot_widths/np_:,.0f} B | long={tot_long/np_:,.0f} B")
        print(f"  caps:    inline16_cap={mean([r['di16c'] for r in prog]):,.0f} B | widths_cap={mean([r['dwc'] for r in prog]):,.0f} B | long_cap={mean([r['dlcap'] for r in prog]):,.0f} B")
        print(f"  short_b: {sum(r['dsb'] for r in prog)/np_:,.0f} B (used={sum(r['dusb'] for r in prog)/np_:,.0f} B) | long_count={sum(r['dlc'] for r in prog)/np_:,.1f} | long_sum={sum(r['dlbs'] for r in prog)/np_:,.0f} B")
        print(
            f"  long_waste: dup={sum(r['dldup'] for r in prog)/np_:,.0f} B ({100*sum(r['dldup'] for r in prog)/max(1,tot_long):.2f}%)"
            f" | dead={sum(r['dldead'] for r in prog)/np_:,.0f} B ({100*sum(r['dldead'] for r in prog)/max(1,tot_long):.2f}%)"
            f" | adj_prefix_saved={sum(r['dlpref'] for r in prog)/np_:,.0f} B ({100*sum(r['dlpref'] for r in prog)/max(1,tot_long):.2f}%)"
        )
        m2b = sum(r["dm2b"] for r in prog)
        m2bu = sum(r["dm2bu"] for r in prog)
        di8 = sum(r["di8"] for r in prog)
        print(f"  M2b (desc4+slab+long):      {m2b/np_:9,.0f} B/blk ({100*(m2b/tot_cur_dict - 1):+.2f}%, saved={(tot_cur_dict - m2b)/np_:,.0f} B/blk)")
        print(f"  M2b+dedup+used:             {m2bu/np_:9,.0f} B/blk ({100*(m2bu/tot_cur_dict - 1):+.2f}%, saved={(tot_cur_dict - m2bu)/np_:,.0f} B/blk)")
        print(f"  M2 inline8 (9B+ovf+long):   {di8/np_:9,.0f} B/blk ({100*(di8/tot_cur_dict - 1):+.2f}%)")
        hist = [sum(r["dlh"][i] for r in prog) / np_ for i in range(10)]
        labels = ["0", "1", "2-4", "5-8", "9-12", "13-16", "17-32", "33-64", "65-256", ">256"]
        print("  len_hist/blk: " + " | ".join(f"{l}:{v:.1f}" for l, v in zip(labels, hist)))
        avg_sv = sum(r["dwsb"] for r in prog) / max(1, sum(r["dwsv"] for r in prog))
        avg_lv = sum(r["dwlb"] for r in prog) / max(1, sum(r["dwlongv"] for r in prog))
        print(f"  visits/blk: lit={mean([r['dwlv'] for r in prog]):,.0f} short={mean([r['dwsv'] for r in prog]):,.0f} (avg {avg_sv:.2f}B) long={mean([r['dwlongv'] for r in prog]):,.0f} (avg {avg_lv:.2f}B)")
        print(f"  rle_edit: hits={mean([r['rle_hits'] for r in prog]):.1f} added_codes={mean([r['rle_add_c'] for r in prog]):.1f} added_long_b={mean([r['rle_add_lb'] for r in prog]):,.0f} rle_meta_cap={mean([r['rle_mb'] for r in prog]):,.0f} B")

        # D. M3 FlatSlice & nodes
        ts_mean = mean([r["tape_stop"] for r in prog])
        dead_pct = 100 * (1 - sum(r["tape_usurv"] for r in prog) / max(1, sum(r["tape_stop"] for r in prog)))
        cp16_pct = 100 * sum(r["tape_cp16"] for r in prog) / max(1, sum(r["tape_puts"] for r in prog))
        n_pct = 100 * sum(r["nodes_act"] for r in prog) / max(1, sum(r["nodes_most"] for r in prog))
        print(f"\n  --- M3: FlatSlice Arena & Edges ---")
        print(f"  tape_stop: mean={ts_mean:,.0f} B med={med([r['tape_stop'] for r in prog]):,.0f} p95={p95([r['tape_stop'] for r in prog]):,.0f} max={max(r['tape_stop'] for r in prog):,.0f} (limit med={med([r['tape_lim'] for r in prog]):,.0f})")
        print(f"  surviving: sum={mean([r['tape_surv'] for r in prog]):,.0f} B | unique={mean([r['tape_usurv'] for r in prog]):,.0f} B | dead_frac={dead_pct:.1f}%")
        print(f"  puts/blk:  {mean([r['tape_puts'] for r in prog]):,.0f} (copies>16B: {mean([r['tape_cp16'] for r in prog]):,.0f}, {cp16_pct:.1f}%) | max_word={max(r['tape_maxw'] for r in prog):,}")
        print(f"  long_tbl:  hits={mean([r['lt_hits'] for r in prog]):.1f} coll={mean([r['lt_coll'] for r in prog]):.1f} missed_dup={mean([r['lt_mdup'] for r in prog]):.1f} ({mean([r['lt_mdupb'] for r in prog]):,.0f} B/blk)")
        print(f"  nodes:     most={mean([r['nodes_most'] for r in prog]):,.0f} actual={mean([r['nodes_act'] for r in prog]):,.0f} ({n_pct:.1f}%) | edges_need={mean([r['edges_need']*4 for r in prog]):,.0f} B | edges_cap={mean([r['edges_cap']*4 for r in prog]):,.0f} B")

        # E. M4 RankQueues
        tot_r = sum(r["q_ranks"] for r in prog)
        print(f"\n  --- M4: RankQueues (s.rle dst_len med={med([r['q_dst_len'] for r in prog]):,.0f} B, dst_cap max={max(r['q_dst_cap'] for r in prog):,.0f} B) ---")
        print(f"  active_bytes: mean={mean([r['active_b'] for r in prog]):.1f} (le16:{mean([r['q_ble16'] for r in prog]):.1f} le64:{mean([r['q_ble64'] for r in prog]):.1f} le256:{mean([r['q_ble256'] for r in prog]):.1f} gt256:{mean([r['q_bgt256'] for r in prog]):.1f}, max_blen med={med([r['q_max_blen'] for r in prog]):,.0f})")
        for ch, k, nk in [(1008, "q_fo_1008", "q_next_1008"), (504, "q_fo_504", None), (252, "q_fo_252", "q_next_252"), (126, "q_fo_126", "q_next_126"), (63, "q_fo_63", None), (32, "q_fo_32", None)]:
            fo = mean([r[k] for r in prog])
            waste = fo - 2 * mean([r["m"] for r in prog])
            nxt = mean([r[nk] for r in prog]) if nk else 0
            print(f"  CHUNK={ch:4d}: free_offset={fo:9,.0f} B (waste={waste:8,.0f} B, {100*waste/max(1,fo):4.1f}%) | next={nxt:,.0f} B | fo+tape_stop={fo+ts_mean:9,.0f} B")
        print(f"  cuts_b: {mean([r['q_cuts_b'] for r in prog]):,.0f} B | strips_cap_b: {mean([r['strips_cap_b'] for r in prog]):,.0f} B (live={mean([r['ns']*12 for r in prog]):,.0f} B) | lit_one_b: {mean([r['lit_one_b'] for r in prog]):,.0f} B")
        print(
            f"  rank deltas: <=127={100*sum(r['q_dle127'] for r in prog)/tot_r:.2f}%"
            f" | 128-254={100*sum(r['q_dle254'] for r in prog)/tot_r:.2f}%"
            f" | 255-4095={100*sum(r['q_dle4095'] for r in prog)/tot_r:.2f}%"
            f" | >4095={100*sum(r['q_dgt4095'] for r in prog)/tot_r:.2f}%"
        )
        du8 = sum(r["q_du8_esc"] for r in prog)
        duleb = sum(r["q_duleb"] for r in prog)
        print(f"  delta encoded: u8_esc255={du8/np_:,.0f} B/blk ({du8/tot_r:.3f} B/rank) | uleb128={duleb/np_:,.0f} B/blk ({duleb/tot_r:.3f} B/rank) vs u16={2*tot_r/np_:,.0f} B/blk")

if __name__ == "__main__":
    main()
