#!/usr/bin/env python3
"""Summarize exact scratch-materialization census JSONL across all corpora."""
import json, sys, statistics
from collections import Counter, defaultdict

path = sys.argv[1]
rows = [json.loads(line) for line in open(path)]

by_corpus = defaultdict(list)
for r in rows:
    by_corpus[r["corpus"]].append(r)

print("=== 1. ROUTE BREAKDOWN ===")
for c, rs in by_corpus.items():
    cnt = Counter(r["route"] for r in rs)
    prog = [r for r in rs if r["route"] == "program"]
    fb = [r for r in rs if r["route"] != "program"]
    fb_pre_mb = sum(r["pre_len"] for r in fb) / (1024*1024)
    fb_pre_cap_mb = sum(r["pre_cap"] for r in fb) / (1024*1024)
    fb_runs_mb = sum(r["runs_len"] * 8 for r in fb) / (1024*1024)
    print(f"{c:10s}: total={len(rs):4d} routes={dict(cnt)} | fb_pre={fb_pre_mb:.2f}MiB (cap {fb_pre_cap_mb:.2f}) fb_runs={fb_runs_mb:.2f}MiB")

print("\n=== 2. PAGE TAPE (PROGRAM BLOCKS) ===")
hdr = f"{'corpus':10s} {'blk':>4s} {'allocKB':>7s} {'usedKB':>7s} {'slackP':>6s} {'wLines':>6s} {'u16':>7s} {'m32h8':>7s} {'m32n4':>7s} {'m16h8':>7s} {'uleb':>7s} {'esc3':>7s} {'esc2h':>7s} {'h0':>7s} {'h0d':>7s} {'lit%':>5s} {'pl32%':>5s} {'mxC':>5s}"
print(hdr)
for c, rs in by_corpus.items():
    ps = [r for r in rs if r["route"] == "program"]
    if not ps: continue
    nb = len(ps)
    avg = lambda k: sum(r[k] for r in ps) / nb
    tot_codes = sum(r["total_codes"] for r in ps)
    lit_pct = 100.0 * sum(r["lit_codes"] for r in ps) / tot_codes
    pl32 = 100.0 * sum(r["pure_lit_q32"] for r in ps) / sum(r["total_q32"] for r in ps)
    mx = max(r["max_code"] for r in ps)
    print(f"{c:10s} {nb:4d} {avg('scratch_len')/1024:7.1f} {avg('num_pages')*0.5:7.1f} {avg('slack_pages'):6.1f} {avg('written_lines'):6.0f} "
          f"{avg('tape_u16')/1024:7.1f} {avg('tape_mask32_hi8')/1024:7.1f} {avg('tape_mask32_nib4_eff')/1024:7.1f} "
          f"{avg('tape_mask16_hi8')/1024:7.1f} {avg('tape_uleb128')/1024:7.1f} {avg('tape_esc3')/1024:7.1f} "
          f"{avg('tape_esc2_hi')/1024:7.1f} {avg('tape_h0')/1024:7.1f} {avg('tape_h0_dict')/1024:7.1f} "
          f"{lit_pct:5.1f} {pl32:5.1f} {mx:5d}")

print("\n=== 2b. PAGE TAPE RATIOS VS u16 (exact_codes*2) ===")
for c, rs in by_corpus.items():
    ps = [r for r in rs if r["route"] == "program"]
    if not ps: continue
    base = sum(r["tape_u16"] for r in ps)
    alloc = sum(r["scratch_len"] for r in ps)
    used_p = sum(r["num_pages"]*512 for r in ps)
    print(f"{c:10s}: alloc/u16={alloc/base:.3f} used_pages/u16={used_p/base:.3f} "
          f"m32h8={sum(r['tape_mask32_hi8'] for r in ps)/base:.3f} "
          f"m32n4={sum(r['tape_mask32_nib4_eff'] for r in ps)/base:.3f} "
          f"m16h8={sum(r['tape_mask16_hi8'] for r in ps)/base:.3f} "
          f"m8h8={sum(r['tape_mask8_hi8'] for r in ps)/base:.3f} "
          f"uleb={sum(r['tape_uleb128'] for r in ps)/base:.3f} "
          f"esc3={sum(r['tape_esc3'] for r in ps)/base:.3f} "
          f"esc2h={sum(r['tape_esc2_hi'] for r in ps)/base:.3f} "
          f"h0={sum(r['tape_h0'] for r in ps)/base:.3f} "
          f"h0d={sum(r['tape_h0_dict'] for r in ps)/base:.3f}")
    # Also code bucket distribution
    tot = sum(r["total_codes"] for r in ps)
    lt128 = 100.0 * sum(r["codes_lt_128"] for r in ps) / tot
    lit = 100.0 * sum(r["lit_codes"] for r in ps) / tot
    c256 = 100.0 * sum(r["c256_511"] for r in ps) / tot
    c512 = 100.0 * sum(r["c512_1023"] for r in ps) / tot
    c1k = 100.0 * sum(r["c1024_2047"] for r in ps) / tot
    c2k = 100.0 * sum(r["c2048_4095"] for r in ps) / tot
    c4k = 100.0 * sum(r["c4096p"] for r in ps) / tot
    pl16 = 100.0 * sum(r["pure_lit_q16"] for r in ps) / sum(r["total_q16"] for r in ps)
    pl8 = 100.0 * sum(r["pure_lit_q8"] for r in ps) / sum(r["total_q8"] for r in ps)
    same = 100.0 * sum(r["same_code_adj"] for r in ps) / tot
    streak = sum(r["lit_runs_sum"] for r in ps) / max(1, sum(r["lit_runs_cnt"] for r in ps))
    print(f"   buckets: <128={lt128:.1f}% lit={lit:.1f}% 256..511={c256:.1f}% 512..1023={c512:.1f}% 1k..2k={c1k:.1f}% 2k..4k={c2k:.1f}% 4k+={c4k:.2f}% | pl16={pl16:.1f}% pl8={pl8:.1f}% streak={streak:.2f} adj_eq={same:.2f}%")
    print(f"   x4 (932 blks equiv for wikidata) raw tape: u16={base*4/1e6 if c=='wikidata' else base/1e6:.2f}MB, m32h8={sum(r['tape_mask32_hi8'] for r in ps)*(4 if c=='wikidata' else 1)/1e6:.2f}MB, m32n4={sum(r['tape_mask32_nib4_eff'] for r in ps)*(4 if c=='wikidata' else 1)/1e6:.2f}MB, uleb={sum(r['tape_uleb128'] for r in ps)*(4 if c=='wikidata' else 1)/1e6:.2f}MB")

print("\n=== 3. DICTIONARY (PROGRAM BLOCKS, mean KiB / block) ===")
print(f"{'corpus':10s} {'D':>6s} {'liveD':>6s} {'deadD':>5s} {'sLong':>5s} {'longB':>6s} {'D0':>6s} {'D1':>6s} {'D2u64':>6s} {'D2b8':>6s} {'D3liv':>6s} {'D4u32':>6s} {'D5flt':>6s} {'D6_12':>6s} {'D7_15':>6s} {'D8_4':>6s} {'capKB':>6s} | {'L0':>4s} {'L1':>4s} {'L2':>4s} {'L5':>4s}")
for c, rs in by_corpus.items():
    ps = [r for r in rs if r["route"] == "program"]
    if not ps: continue
    nb = len(ps)
    avg = lambda k: sum(r[k] for r in ps) / nb
    cap = (avg("slots_cap") + avg("widths_cap") + avg("long_cap")) / 1024
    print(f"{c:10s} {avg('d_words'):6.0f} {avg('live_d'):6.0f} {avg('dead_d'):5.0f} {avg('s_long_cnt'):5.1f} {avg('long_len')/1024:6.2f} "
          f"{avg('d0_bytes')/1024:6.2f} {avg('d1_bytes')/1024:6.2f} {avg('d2_bytes')/1024:6.2f} {avg('d2b_bytes')/1024:6.2f} "
          f"{avg('d3_bytes')/1024:6.2f} {avg('d4_bytes')/1024:6.2f} {avg('d5_bytes')/1024:6.2f} {avg('d6_bytes')/1024:6.2f} "
          f"{avg('d7_bytes')/1024:6.2f} {avg('d8_bytes')/1024:6.2f} {cap:6.1f} | "
          f"{avg('d0_live_lines'):4.0f} {avg('d1_live_lines'):4.0f} {avg('d2_live_lines'):4.0f} {avg('d5_live_lines'):4.0f}")

print("\n=== 3b. WORD LENGTH DISTRIBUTION (WIKIDATA & C00) ===")
for c in ["wikidata", "c00", "text", "records"]:
    ps = [r for r in by_corpus.get(c, []) if r["route"] == "program"]
    if not ps: continue
    sh = [sum(r["s_len_hist"][i] for r in ps) for i in range(17)]
    sl = sum(r["s_long_cnt"] for r in ps)
    stot = sum(sh) + sl
    dh = [sum(r["d_len_hist"][i] for r in ps) for i in range(17)]
    dl = sum(r["d_long_cnt"] for r in ps)
    dtot = sum(dh) + dl
    print(f"{c} STATIC (D={stot}): " + " ".join(f"{i}:{100*sh[i]/stot:.1f}%" for i in range(2, 17) if sh[i]) + f" LONG:{100*sl/stot:.1f}%")
    print(f"{c}   <=7: {100*sum(sh[2:8])/stot:.1f}%  8..16: {100*sum(sh[8:17])/stot:.1f}%  >16: {100*sl/stot:.1f}%")
    print(f"{c} DYN (m={dtot}): lit:{100*dh[1]/dtot:.1f}%  <=7:{100*sum(dh[2:8])/dtot:.2f}%  8..16:{100*sum(dh[8:17])/dtot:.2f}%  LONG:{100*dl/dtot:.2f}%")
    print(f"{c} DYN-nonlit: <=7:{100*sum(dh[2:8])/(dtot-dh[1]):.1f}%  8..16:{100*sum(dh[8:17])/(dtot-dh[1]):.1f}%  LONG:{100*dl/(dtot-dh[1]):.1f}%")
    rle_h = sum(r["rle_hits"] for r in ps) / len(ps)
    rle_ac = sum(r["rle_added_codes"] for r in ps) / len(ps)
    rle_al = sum(r["rle_added_long_bytes"] for r in ps) / len(ps)
    dead_l = sum(r["dead_long_bytes"] for r in ps) / len(ps)
    print(f"{c} RLE/dead: avg hits={rle_h:.1f}, added_codes={rle_ac:.1f}, added_long_B={rle_al:.0f}, dead_long_B={dead_l:.0f}, max_word_len={max(r['max_word_len'] for r in ps)}")

print("\n=== 4. PLAN-SIDE BUFFERS (PROGRAM BLOCKS, mean KiB / block) ===")
for c, rs in by_corpus.items():
    ps = [r for r in rs if r["route"] == "program"]
    if not ps: continue
    nb = len(ps)
    avg = lambda k: sum(r[k] for r in ps) / nb
    tot_strips = sum(r["ns"] for r in ps)
    f18 = 100.0 * sum(r["strip_fits_20_18_18"] for r in ps) / max(1, tot_strips)
    f17 = 100.0 * sum(r["strip_fits_20_19_17"] for r in ps) / max(1, tot_strips)
    print(f"{c:10s}: ns={avg('ns'):6.0f} strips={avg('ns')*12/1024:5.1f}KB(cap {avg('strips_cap')*1e-3:5.0f}KB) fit20/18/18={f18:.2f}% fit20/19/17={f17:.2f}% max(f={max(r['max_from'] for r in ps)},t={max(r['max_to'] for r in ps)},w={max(r['max_w'] for r in ps)})")
    print(f"            edges={avg('edges_len')/1024:5.1f}KB(need {avg('edges_need')*4/1024:5.1f}KB) lit_one={avg('lit_one_bytes')/1024:4.1f}KB "
          f"outq={avg('outq_chunks')*2:5.1f}KB(tail_waste={avg('outq_tail_waste')/1024:5.1f}KB) next={avg('outq_next')/1024:4.1f}KB cuts={avg('outq_cuts')/1024:4.1f}KB ovf={avg('outq_ovf'):4.0f}B "
          f"rle_meta=({avg('rle_meta_aa'):.0f}aa,{avg('rle_meta_suf'):.0f}sf,{avg('rle_meta_int'):.0f}in) np={avg('next_page_len')*2/1024:.2f}KB seg={avg('segments'):.0f}")
