"""Aggregate c1.py outputs. Usage: python3 agg.py c1_train.jsonl [label]"""
import json
import sys
from collections import Counter

R = [json.loads(l) for l in open(sys.argv[1])]
lab = sys.argv[2] if len(sys.argv) > 2 else sys.argv[1]
S = lambda k: sum(r.get(k, 0) for r in R)
m = S("m")
N = len(R)
print(f"[{lab}] blocks {N}  n {S('n'):,}  m {m:,}  lit {S('lit'):,} ({S('lit')/m:.4f})  lit_s64 {S('lit_s64')/m:.4f}")
per = [r["P"] / r["m"] for r in R]
assert all(r["jw"] == r["m"] - r["P"] for r in R)
print(f"  |P| {S('P'):,} = {S('P')/m:.4f} m  per-block [{min(per):.4f}, {max(per):.4f}]  jw == m-|P| on {N}/{N}")
print(f"  compare-form candidates {S('cand')/m:.4f} m; with literal v {S('cand_lit')/m:.4f} m; non-anchor v {S('cand_nonanchor')/m:.4f} m")
unw = [r["unwritten"] for r in R]
print(f"  UNWRITTEN reads in the single-pass spec: {S('unwritten'):,} = {S('unwritten')/m:.5f} m ({S('unwritten')/S('cand'):.4f} of candidates);"
      f" blocks with >=1: {sum(u > 0 for u in unw)}/{N}; per block min {min(unw)} median {sorted(unw)[N//2]} max {max(unw)};"
      f" in the construction-scratch region v < 17ns+12: {S('unwritten_lo'):,}")
st = [r for r in R if "stale_known" in r]
if st:
    ch = Counter(r["stale_chase"] for r in st)
    fpb = sum(r["stale_false_patch"] > 0 for r in st)
    print(f"  previous-block stale model ({len(st)} blocks): stale reads with known content {sum(r['stale_known'] for r in st):,},"
          f" false patches {sum(r['stale_false_patch'] for r in st):,} on {fpb}/{len(st)} blocks, out-of-range targets"
          f" {sum(r['stale_oob'] for r in st):,} on {sum(r['stale_oob']>0 for r in st)} blocks; chase outcome (inventor's"
          f" taken+pairs check) {dict(ch)}; wiring-count check {dict(Counter(r.get('stale_wiring_check','-') for r in st))}")
print(f"  AaBand conflicts (maximal literal bands with an 'aa' row and a patched row): {S('aa_conf_bands'):,} bands"
      f" ({S('aa_conf_bands')/N:.1f}/block, on {sum(r['aa_conf_bands']>0 for r in R)}/{N} blocks), patched rows inside"
      f" {S('aa_conf_rows'):,} = {S('aa_conf_rows')/m:.4f} m; with a patched first/last row {S('aa_end_bands'):,};"
      f" literal bands {S('lit_bands')/N:.0f}/block")
a2 = [r["alias_cmp2"] for r in R]
print(f"  alias-code anchors probed by edited_length: cmp2 (panic, w[1] of a 1-byte word) {sum(a2)} probes on"
      f" {sum(x > 0 for x in a2)}/{N} blocks; cmp3 (garbage byte) {S('alias_cmp3')} on {sum(r['alias_cmp3']>0 for r in R)} blocks;"
      f" AaBand bytes {S('aa_bytes')/N:.1f}/block")
pairs = [r["pairs"] for r in R]
use = [(r["base_codes"] + 4096 + 52) / r["stop"] for r in R]
use2 = [(2 * r["base_codes"] + 4096 + 96) / r["stop"] for r in R]
print(f"  distinct pairs/block mean {sum(pairs)/N:.0f} max {max(pairs)}; code space base+4096+52 max use {max(use):.3f}"
      f" of stop, 2*base+4096+96 max {max(use2):.3f}, over stop {sum(u > 1 for u in use2)}; base codes mean {S('base_codes')/N:.0f}")
for v in ("base", "tp", "sp"):
    if f"l2{v}_s_acc" not in R[0]:
        continue
    g, gms, gmf, lanes = S(f"l2{v}_g_acc"), S(f"l2{v}_g_ms"), S(f"l2{v}_g_mf"), S(f"l2{v}_lanes")
    sa, sms, qa, qms = S(f"l2{v}_s_acc"), S(f"l2{v}_s_ms"), S(f"l2{v}_q_acc"), S(f"l2{v}_q_ms")
    print(f"  L2 replay [{v}]: gather lanes {lanes/m:.4f} m, gather line accesses {g/m:.4f} m, L2 misses (4-way) {gms/m:.5f} m"
          f" ({gms/max(g,1):.3f} of line accesses, {gms/max(lanes,1):.3f} of lanes), fully-assoc {gmf/m:.5f} m;"
          f" store-line misses {sms/m:.5f} m (acc {sa/m:.4f}); queue-line misses {qms/m:.5f} m (acc {qa/m:.4f})")
if "l2base_s_ms" in R[0]:
    bm = S("l2base_s_ms") + S("l2base_q_ms")
    for v in ("tp", "sp"):
        ext = S(f"l2{v}_s_ms") + S(f"l2{v}_q_ms") - bm
        print(f"  extra store+queue line misses vs shipped single pass [{v}]: {ext/m:+.5f} m")
