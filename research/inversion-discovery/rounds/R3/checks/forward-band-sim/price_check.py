"""Checker: re-price FT Tier B with EXACT x1 counts (all 233 Open blocks, this checker's kernel: agg_all233.txt) and the
charges the candidate omitted.  Prices: map/prices.md s4 (10T; i9p rows), s5 catalogue (1T, labelled).  Budgets:
holes-output.txt:196 (Strips->Bands pf 39.79 / direct 42.67), :190 (ThinQ+Strips->Links pf 48.78 / direct 55.98).
usage: python3 price_check.py"""
N, M = 209697662, 26567581
STRIPS, PIECES, RBLK, ROOTS, RIGID = 755021, 1272957, 517936, 544612, 579899
EV_ROOT, EV_RREM, EV_BCONT, EV_BREM = 544612, 108050, 2376423, 175196
EV = EV_ROOT + EV_RREM + EV_BCONT + EV_BREM           # 3,204,281 exact kernel lookups (no chain-into-R double count)
PUSHES = EV_RREM + EV_BREM                            # 283,246 split outcomes (t < h), one push each
BANDS, INLINE, LONG, LONG_B = 827858, 262001, 106866, 10244526
WALKS, LONGWALKS, SKIPS = 393781, 84218, 186118       # memo walks in F order; walks of length >= 2; rigid already resolved
DEP_HOPS = RIGID - WALKS                              # 186,118 dependent hops inside walks (first hop of a walk is independent)
FILL_GT4, FILL_EXTRA = 119899, 1956665                # idx6: pieces with > 4 boundary entries; entries beyond 4
DRAIN = 0.038
P = dict(radix8=4.1, le16=0.52, le64=1.02, l1mlp=0.67, l2mlp=1.33, l2hop=3.91, bm=3.65, seq=0.006, crc=0.0624,
         chunk=0.017, ev=6.19, psum=0.296)
SRC = dict(radix8="radix_pass_8b i9p:5111-5118", le16="word_copy_le16 i9p:4975", le64="word_copy_le64_avx2 i9p:4996-5004",
           l1mlp="rand_hop_mlp_open_l1 i9p:4954", l2mlp="rand_hop_mlp_open_l2 i9p:4961", l2hop="rand_hop_l2_128k i9p:4912",
           bm="branch_miss i9p:5146", seq="seq_read_l1l2_byte i9p:4874", crc="crc_pclmul s5 1T [A6]",
           chunk="word_copy_chunk32_byte i9p:4989", ev="elim_step_l2_prod i9p:5012 [A-ev]", psum="psum_avx2 s5 1T",
           mix="see line")


def table(title, lines, budget):
    tot = 0.0
    print(f"\n== {title}")
    for name, cnt, ns, src, tag in lines:
        ms = cnt * ns / 1e6
        tot += ms
        print(f"  {tag:<4} {name:<78} {cnt:>12,.0f} x {ns:>6.3f} = {ms:6.3f} ms  [{SRC.get(src, src)}]")
    print(f"  TOTAL {tot:.2f} ms; budget {budget}: margin {budget - tot:+.2f} ms ({(budget - tot) / 8.05:+.2f} bar)")
    return tot


setup_candidate = [
    ("strips bucketed by byte (F order)", STRIPS, P["radix8"], "radix8", ""),
    ("F-piece records (exact pieces 1,272,957, not 1,299,633)", PIECES, P["le16"], "le16", "cnt"),
    ("idx6 fill, one 4-entry store per piece [A5]", PIECES, P["le16"], "le16", "cnt"),
    ("idx6 entries n/64 x 2 B", N / 64 * 2, P["seq"], "seq", ""),
    ("rigid test lookup(pos) per strip (candidate's MLP price kept)", STRIPS, P["l1mlp"] + P["l2mlp"], "l1mlp", ""),
]
memo_candidate = [("rigid-chain precomposition (candidate: one dependent L2 hop + string per rigid piece)", RIGID, P["l2hop"] + P["le64"], "l2hop", "")]
memo_checker = [
    ("memo: first hop of each walk (independent across walks, MLP L2)", WALKS, P["l2mlp"], "l2mlp", "fix"),
    ("memo: dependent hops inside walks of length >= 2", DEP_HOPS, P["l2hop"], "l2hop", "fix"),
    ("memo: state read of already-resolved rigid pieces (skips, MLP L1)", SKIPS, P["l1mlp"], "l1mlp", "fix"),
    ("memo: chain string build", RIGID, P["le64"], "le64", ""),
    ("memo: mispredicts, walk/skip test (minority = skips) + exit of walks >= 2 [NEW]", SKIPS + LONGWALKS, P["bm"], "bm", "NEW"),
]
idx6_new = [
    ("idx6 fill: loop for pieces with > 4 entries, one mispredict each [NEW]", FILL_GT4, P["bm"], "bm", "NEW"),
    ("idx6 fill: entries beyond 4 (2 B each) [NEW]", FILL_EXTRA * 2, P["chunk"], "chunk", "NEW"),
]
walk = [
    ("kernel events, exact (root 544,612 + root rem 108,050 + cont 2,376,423 + rem 175,196)", EV, P["ev"], "ev", "cnt"),
    ("chain-string pushes, one blind 16-B copy per event", EV, P["le16"], "le16", "cnt"),
    ("mispredicts: every band end + every split outcome (exact pushes 283,246) [A4']", BANDS + PUSHES, P["bm"], "bm", "cnt"),
    ("lane drain +3.8% (candidate's ftlanes model, K=8, roots in row order)", EV * DRAIN, P["ev"], "ev", "cnt"),
]
bands = [
    ("band records (D order) + inline16 words [A5]", BANDS + INLINE, P["le16"], "le16", ""),
    ("LONG: hash bytes", LONG_B, P["crc"], "crc", ""),
    ("LONG: probe", LONG, P["l1mlp"], "l1mlp", ""),
    ("LONG: compare + copy bytes", LONG_B, P["chunk"], "chunk", ""),
]
extra = [
    ("roots: domain gaps (a, h, D) compacted from the strip list, branch-free, one small op per strip [NEW]", STRIPS, P["le16"], "le16", "NEW"),
    ("LONG at Open's measured seal increment (18.5 - 9.3 = 9.2 ns/long band, i9p:5061-5068) minus itemised 0.885 ms [NEW]", LONG,
     9.2 - (LONG_B * (P["crc"] + P["chunk"]) + LONG * P["l1mlp"]) / LONG, "mix", "NEW"),
]
interface = [
    ("seal order for the shipped wiring: set bit at I-start in an m-bit map (L1) [NEW]", BANDS, P["l1mlp"], "l1mlp", "NEW"),
    ("seal order: prefix popcount over m/64 words [NEW]", M / 64, P["psum"], "psum", "NEW"),
    ("seal order: rank read + scatter of the 8-B Band record to its rank [NEW]", BANDS, P["l1mlp"] + P["le16"], "mix", "NEW"),
]

print("Exact x1 counts: events", f"{EV:,}", "(candidate 3,372,000), pushes", f"{PUSHES:,}", "(candidate 246,220 split mispredicts),",
      "roots", f"{ROOTS:,}", "(candidate 516,780), pieces", f"{PIECES:,}", "(candidate 1,299,633)")
t0 = table("A. Candidate's Tier B structure with exact counts only (no new charges)",
           setup_candidate + memo_candidate + walk + bands, 39.79)
t1 = table("B. Corrected Tier B, Strips->Bands (exact counts + memo re-priced + idx6 + seal-order interface)",
           setup_candidate + memo_checker + idx6_new + walk + bands + extra + interface, 39.79)
rigid_seq = STRIPS * (P["le16"] - (P["l1mlp"] + P["l2mlp"])) / 1e6
print(f"  variant B-seq: rigid test at a sequential small-op price (lookups are monotone in pos: word_copy_le16 0.52): "
      f"{rigid_seq:+.2f} ms -> {t1 + rigid_seq:.2f} ms, margin {39.79 - t1 - rigid_seq:+.2f}")
ev_part = EV * (1 + DRAIN) * P["ev"] / 1e6
fixed = t1 - ev_part
be = (39.79 - fixed) / (EV * (1 + DRAIN)) * 1e6
be_seq = (39.79 - fixed - rigid_seq) / (EV * (1 + DRAIN)) * 1e6
par = (47.84 - fixed) / (EV * (1 + DRAIN)) * 1e6
print(f"  break-even event price (bar, pf): {be:.2f} ns ({be_seq:.2f} with B-seq); Open parity 47.84: {par:.2f} ns; fixed part {fixed:.2f} ms")
# fused-wiring variant: ThinQ+Strips->Links; Open's wiring 8.99 inside the body + a queue seek per band instead of the reorder
seek = BANDS * 2 * P["l1mlp"] / 1e6
t2 = t1 - sum(c * ns for (_, c, ns, _, _) in interface) / 1e6 + 8.99 + seek
print(f"\n== C. Fused-wiring variant (ThinQ+Strips->Links pf 48.78): B without reorder + Open wiring 8.99 (prices.md s3) + "
      f"chunk-directory seek per band 2 x 0.67 = {seek:.2f} ms -> {t2:.2f} ms, margin {48.78 - t2:+.2f} ms")
# VM decision rule for the native lane (paired-ratio rule, prices.md s6)
print("\n== D. Native-lane decision rule (prices.md s6 paired-ratio rule)")
thr = 39.79 / 47.84
print(f"  reject unless B_FT(all-in) <= {thr:.3f} x Open replaced share in the same interleaved rounds; "
      f"at P10's 236 us/blk -> {thr * 236:.0f} us/blk; at P9's 205-300 -> {thr * 205:.0f}-{thr * 300:.0f} us/blk")
ev_blk = EV / 233
bands_blk = BANDS / 233
lb = ev_blk * 7.9e-3 + bands_blk * 8.5e-3 + 39
print(f"  lower-bound projection of scalar FT on the VM: {ev_blk:,.0f} events/blk x 7.9 ns (P9 floor2: bookkeeping-free "
      f"dependent step, best lane count) + {bands_blk:,.0f} bands/blk x 1 mispredict (~8.5 ns VM) + 39 us pieces table (P9) "
      f"= {lb:.0f} us/blk before idx6, records, splits, chain copies, band records and the reorder")
