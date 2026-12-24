"""Charged budget for the cut-orbit strand constructor + strand-start copy consumer.

Counts: out3_s23.jsonl (starts consumer by Lmin, exact interval-walk hops), out2_s23.jsonl (non-trivial pieces =
lower bound on any grouped walk). Ratios per m / n / long visits on the 23 distinct blocks are scaled to x1
(233 Open blocks): m 26,567,581, n 209,697,662, long_spells 1,707,792, strands from the same ratio.
Hole: Links -> Output (or ThinQ+Bands -> Output if twin bits are fused into wiring), par_fused, bar 8.05 ms x1
(map/prices.md s2; holes.json). A body passes iff net saving >= 8.05 ms.

Saved work (Open's own pf prices, map/prices.md s3, plan.py 0.5.35 weights):
  chase_or_walk 1.433 ns per visit (38.07 ms / m); spell_settle 60.43 ms split out_bytes 0.24 /
  long_spells 16.10 ms (9.43 ns, release-prices.json:43, #3877) / m 0.4935 -> 1.1225 ns per visit.
  Settle (RLE1+CRC) is NOT saved: copied bytes still settle.
New work, three price sets (FLOOR = most favourable, NOMINAL = cited typical):
  copy execution      : long-visit price 9.43 ns per copy (release-prices:43, measured out-of-line copy of
                        a ~100 B segment) + 0.017 ns/B beyond 100 B/copy (word_copy_chunk32_byte 10T, i9p:4989)
  copy decision       : FLOOR 0 (branchless select, labelled); NOMINAL branch_miss 3.65 ns (i9p:5146)
  resume hop per copy : FLOOR 0.512 (chase floor 1T, i9f); NOMINAL 1.433 (chase pf)
  RLE1 frame delta    : FLOOR 0; NOMINAL 0.60 per copy (one L1 load, rand_hop_mlp_open_l1 i9p:4954)
  start-bit test      : per chased visit FLOOR 0.10, NOMINAL 0.40 ns (ESTIMATE: 0.5 / 2 cycles @4.88 GHz on
                        top of the 2.71 cyc/row port-6 chase floor; no catalogue primitive)
  start events        : record lookup per event FLOOR 0.60 (mlp_open_l1 1T), NOMINAL 1.33 (mlp_open_l2 10T)
  record writes       : per write FLOOR 0.60, NOMINAL 1.33
  twin bits (m rows)  : FLOOR 0.02 ns/row (4 B/row x seq_read_l1l2_byte 0.005, fused into wiring);
                        NOMINAL 0.282 ns/row (cmp32_avx2, primitive-catalogue)
  start detection     : reached-scatter per twin pair FLOOR 0.252 (pbig_sse2/elem, catalogue); NOMINAL 1.33
  interval walk       : hops x FLOOR 0.512 at the PIECES lower bound; NOMINAL exact hops x (1.433 + 0.443
                        pext_bmi2 split, catalogue)
  strand records      : per strand FLOOR 0.60, NOMINAL 1.33
  start bitmap        : m bits sequential, FLOOR 0.004, NOMINAL 0.01 ns/row (ESTIMATE)
  12-lane factor      : NOMINAL 0.833 = (1-0.760)/(1-0.712) of the text-order saving (#283,
                        results/links-twin-copies.txt); FLOOR 1.0 (single lane in text order, labelled).
"""
import json
import sys

D = "/home/user/mibz2/research/inversion-discovery/rounds/R1/cut-orbit-copy-lengths/"
M1, N1, LS1 = 26_567_581, 209_697_662, 1_707_792
BAR = 8.05
CHASE, SPELL_V, LONG = 1.433, 0.4935 * 60.43e6 / M1, 9.43

r3 = [json.loads(l) for l in open(D + "out3_s23.jsonl")]
r2 = [json.loads(l) for l in open(D + "out2_s23.jsonl")]
m = sum(r["m"] for r in r3)
n = sum(r["n"] for r in r3)
lv = sum(r["long_visits"] for r in r3)
twin = sum(r["twin_pairs"] for r in r3) / m
strands = sum(r["strands"] for r in r3) / m
hops = sum(r["iwalk_hops"] for r in r3) / m
pieces = sum(r["pieces_nontrivial"] for r in r2) / m
assert sum(r["m"] for r in r2) == m

P = {
    "FLOOR": dict(cmis=0.0, resume=0.512, rle=0.0, bit=0.10, ev=0.60, rw=0.60, tb=0.02, det=0.252,
                  hop=0.512, hops=pieces, rec=0.60, bm=0.004, lane=1.0),
    "FLOOR+LANES": dict(cmis=0.0, resume=0.512, rle=0.0, bit=0.10, ev=0.60, rw=0.60, tb=0.02, det=0.252,
                        hop=0.512, hops=pieces, rec=0.60, bm=0.004, lane=0.833),
    "2xFLOOR+LANES": dict(cmis=0.0, resume=1.024, rle=0.0, bit=0.20, ev=1.20, rw=1.20, tb=0.04, det=0.504,
                          hop=1.024, hops=pieces, rec=1.20, bm=0.008, lane=0.833),
    "NOMINAL-FUSED": dict(cmis=3.65, resume=1.433, rle=0.60, bit=0.40, ev=1.33, rw=1.33, tb=0.10, det=0.40,
                          hop=1.433 + 0.443, hops=hops, rec=1.33, bm=0.01, lane=0.833),
    "NOMINAL": dict(cmis=3.65, resume=1.433, rle=0.60, bit=0.40, ev=1.33, rw=1.33, tb=0.282, det=1.33,
                    hop=1.433 + 0.443, hops=hops, rec=1.33, bm=0.01, lane=0.833),
}
r4 = {json.loads(l)["id"]: json.loads(l) for l in open(D + "out4_ideal_s23.jsonl")}
assert sum(r["m"] for r in r4.values()) == m
print(f"23 blocks m {m:,} n {n:,}; per m: twin {twin:.4f} strands {strands:.5f} exact iwalk hops {hops:.4f} "
      f"pieces (lower bound) {pieces:.4f}; spell per visit {SPELL_V:.4f} ns")
print(f"x1 scale: twin pairs {twin*M1/1e6:.2f}M strands {strands*M1/1e6:.3f}M hops {hops*M1/1e6:.2f}M "
      f"pieces {pieces*M1/1e6:.2f}M")
best = {}
for name, p in P.items():
    print(f"\n== {name} ==")
    print(f"{'Lmin':>4} {'gross':>7} {'copyX':>6} {'decide':>6} {'resume':>6} {'bits':>6} {'events':>6} {'recw':>6} "
          f"| {'twinb':>6} {'detect':>6} {'walk':>6} {'recs':>6} | {'new':>6} {'NET':>7} {'vs bar':>7}")
    for L in r3[0]["starts"]:
        g = lambda k: sum(r["starts"][L][k] for r in r3)  # noqa: E731
        sv, cp, by, ls = g("saved") / m, g("copies") / m, g("bytes") / n, g("long_saved") / lv
        ev, rw = g("events") / m, g("rec_writes") / m
        saved_v, copies, bytes_ = sv * M1, cp * M1, by * N1
        gross = (saved_v * (CHASE + SPELL_V) + ls * LS1 * LONG) / 1e6 * p["lane"]
        copyx = (copies * LONG + max(0.0, bytes_ - 100 * copies) * 0.017) / 1e6
        decide = copies * p["cmis"] / 1e6
        resume = copies * (p["resume"] + p["rle"]) / 1e6
        bits = (1 - sv) * M1 * p["bit"] / 1e6
        evc = ev * M1 * p["ev"] / 1e6
        rwc = rw * M1 * p["rw"] / 1e6
        tb = M1 * p["tb"] / 1e6
        det = twin * M1 * p["det"] / 1e6
        walk = p["hops"] * M1 * p["hop"] / 1e6
        recs = strands * M1 * p["rec"] / 1e6 + M1 * p["bm"] / 1e6
        new = copyx + decide + resume + bits + evc + rwc + tb + det + walk + recs
        net = gross - new
        print(f"{L:>4} {gross:7.2f} {copyx:6.2f} {decide:6.2f} {resume:6.2f} {bits:6.2f} {evc:6.2f} {rwc:6.2f} "
              f"| {tb:6.2f} {det:6.2f} {walk:6.2f} {recs:6.2f} | {new:6.2f} {net:7.2f} {net-BAR:7.2f}")
        if name not in best or net > best[name][1]:
            best[name] = (L, net)
print("\n== IDEAL-COVERAGE BOUND (copies at any chased visit from any earlier partner; cascade and per-row records FREE;"
      " events/record writes charged at the starts-only counts) ==")
ibest = {}
for name, p in P.items():
    row = []
    for L in ["1", "2", "3", "4", "6", "8", "16"]:
        g = lambda k: sum(r[L][k] for r in r4.values())  # noqa: E731
        g3 = lambda k: sum(r["starts"][L][k] for r in r3)  # noqa: E731
        sv, cp, by, ls = g("saved") / m, g("copies") / m, g("bytes") / n, g("long_saved") / lv
        copies, bytes_ = cp * M1, by * N1
        gross = (sv * M1 * (CHASE + SPELL_V) + ls * LS1 * LONG) / 1e6 * p["lane"]
        new = ((copies * LONG + max(0.0, bytes_ - 100 * copies) * 0.017) + copies * (p["cmis"] + p["resume"] + p["rle"])
               + (1 - sv) * M1 * p["bit"] + g3("events") / m * M1 * p["ev"] + g3("rec_writes") / m * M1 * p["rw"]
               + M1 * p["tb"] + twin * M1 * p["det"] + p["hops"] * M1 * p["hop"] + strands * M1 * p["rec"]
               + M1 * p["bm"]) / 1e6
        row.append((L, gross - new))
    b_ = max(row, key=lambda x: x[1])
    ibest[name] = b_
    print(f"{name:>14}: " + "  ".join(f"L{L} {v:6.2f}" for L, v in row))
print("ideal-bound best: " + "; ".join(f"{k}: Lmin {v[0]} net {v[1]:.2f}" for k, v in ibest.items()))
print("\nbest net per price set (ms x1, pf): " + "; ".join(f"{k}: Lmin {v[0]} net {v[1]:.2f} (bar {BAR})"
                                                          for k, v in best.items()))
sys.exit(0)
