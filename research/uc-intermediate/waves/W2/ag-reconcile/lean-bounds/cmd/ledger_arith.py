"""Reconcile arithmetic (no measurement): budgets, unit conversions and working-set sums used in lean-bounds.md.
Inputs: W2 frozen/checked numbers and the checkpoint's E0 pooled counts (reproduced on 4 TRAIN blocks)."""
removed, cons, bar = 110.42, 23.57, 9.80
chk = (removed - bar) / 1.3 - cons; one = removed - cons - bar
print(f"constructor budget checked {chk:.2f} ms x1, 1.0x {one:.2f}")
r, ev, words, pcs_max, pcs_raw = 15.549e6, 28.583e6, 0.8625e6, 1.553e6, 1.577e6
walk = chk - 6.35 - 17.51 - 0.83
print(f"walk budget (W2 s8.3) {walk:.2f} ms -> {walk/ev*1e6:.3f} ns/event at 1.838 r; {walk/r*1e6:.3f} ns/event at the N1 floor of r events")
print(f"condition (3) as written: 0.13 r events = {0.13*r/1e6:.2f} M x 11.3 ns = {0.13*r*11.3/1e6:.1f} ms <= walk {walk:.1f}; N1 (E_fwd >= r) makes 0.13 r unreachable")
print(f"per word {chk/words*1e6:.1f} ns chk ({one/words*1e6:.1f} 1.0x); per piece max {chk/pcs_max*1e6:.2f} / raw {chk/pcs_raw*1e6:.2f} ns chk")
Lam_r, pairs_r, uint_r, daf_r, pat_r, pref_r, D_blk, r_blk = 2.402, 2.309, 0.7827, 0.9336, 0.0811, 1.2354, 3619.0, 65239.0
print(f"run-word incidences per distinct word {pairs_r*r_blk/D_blk:.1f}; budget per incidence at 62.4 ns/word {chk/words*1e6/(pairs_r*r_blk/D_blk):.2f} ns")
print(f"trie edges per word {pref_r*r_blk/D_blk:.1f}; events per word {1.838*r_blk/D_blk:.1f}; budget per event at the word budget {chk/words*1e6/(1.838*r_blk/D_blk):.2f} ns")
print(f"dictionary bytes x1 {Lam_r*r/1e6:.2f} M; unshared (prefix/suffix) bytes x1 {uint_r*r/1e6:.2f} M -> {chk/(uint_r*r)*1e6:.2f} ns each chk")
print(f"Patricia nodes x1 {pat_r*r/1e6:.3f} M -> {chk/(pat_r*r)*1e6:.1f} ns a node chk (needs a priced unary-path skip over the {pref_r-pat_r:.3f} r non-branching prefix-trie edges)")
# fragment working set per mean TRAIN block, bytes -> KiB (checkpoint's own minimal pipeline + W2 dictionary/pieces)
kib = lambda b: b / 1024
f_order_u64, lfst_u32, packed_in_u32, by_u8 = 8 * r_blk, 4 * r_blk, 4 * r_blk, 1 * r_blk
dict_kib, pieces_kib = 153.1, 103.0
ws = kib(f_order_u64 + lfst_u32 + packed_in_u32 + by_u8) + dict_kib + pieces_kib
print(f"WS: F-order u64 {kib(f_order_u64):.1f} + lfst u32 {kib(lfst_u32):.1f} + packed input u32 {kib(packed_in_u32):.1f} + bytes {kib(by_u8):.1f}"
      f" + dictionary {dict_kib} + pieces {pieces_kib} = {ws:.0f} KiB; s4 credit needs WS < {2048-0.88*1024:.0f} KiB")
