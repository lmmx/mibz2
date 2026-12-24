#!/usr/bin/env python3
"""ident_price.py (cell identifiers, INV1): the charged arithmetic of INV1/identifiers.md, from the census outputs.

Reads out/ident_pairs.json, out/ident_bound.json and out/ident_hexwin.json (run ident_pairs.py, ident_bound.py and
ident_hexwin.py with --json first). Shares measured on the 8+8 captures are applied to the x1 totals (233 Open blocks)
as shares of identifier visits or of literals, never of m, because the capture sample over-weights x1-b270.
Held-out figures are per 209.7 MB of held-out output (the x1 byte count).

Usage: python3 ident_price.py
"""
import json
from pathlib import Path

OUT = Path(__file__).resolve().parent / "out"

# x1 totals and regime ratios (README, map/theory-data.md, synth/INV1/front-joint.md 0.1)
N = 209_697_662
M = 26_567_581
IDV = 11_314_757                     # identifier visits x1, 42.59% of m (theory-data census, 233 blocks)
LIT = 15_147_621                     # MTF literals x1 (synth/INV1/mtf.md)
IDV_HO = 0.3657 * 0.2247 * N         # held-out: 36.57% of m, m/n 0.2247
M_HO = 0.2247 * N
LIT_HO = LIT * 0.1347 / 0.0953       # literals a byte, held-out / x1 captures (front-joint 0.1)
THIN_RUNS = 16_320_934 * 0.968       # runs x thin/runs (front-joint 0.1)

# prices (vocab/prices.md corrections; map/stops-c.md L249; map/theory-data.md table 2)
CHASE_REAL = 1.10    # ns a removed hop, corrected chase
CHASE_OPT = 1.39     # ns a removed hop, L249 measured (0.275 ns/row for a 19.79% cut)
VISIT = 0.557        # ns visit work (spelling a code); L249 measured 0.54
WIRE_ROW = 0.214     # ns
RECORD = 0.22        # ns
ALL_IN = 2.6         # ns, a removed visit, optimistic all-in
PATCH = 0.097 / 0.1979   # ns a deletion: L249's eligible patch, 0.097 ns/row for a 19.79% cut
L249_CLS = 0.057 + 0.088  # ns/row: L249 classification + order/bitset
HOP_L2 = 1.33        # rand_hop_mlp_open_l2
BAND = 8.65          # wire_band, a new band
LONG_PREM = 8.5 - VISIT  # LONG visit kernel measured 8.5-8.8 ns (L257) against a literal visit
MISS = 3.65          # ns a branch mispredict
SLOT = 0.771         # ms x1 for one fused slot on every literal (synth/INV1/mtf.md)
CYC = 34.534e6 / 169.4e6   # ns a cycle (pass1 stage: 34.534 ms, 169.4M cycles)
BAR = 10.58


def ms(count, ns):
    return count * ns / 1e6


def main():
    P = json.loads((OUT / "ident_pairs.json").read_text())
    B = json.loads((OUT / "ident_bound.json").read_text())
    H = json.loads((OUT / "ident_hexwin.json").read_text())
    reg = {"x1": (IDV, M, LIT), "dev": (IDV_HO, M_HO, LIT_HO)}

    print("A. identifier-cell STOP: ceilings of each direction (ms x1; held-out per 209.7 MB)")
    for tag in ("x1", "dev"):
        idv, m, lit = reg[tag]
        b = B[tag]; p = P[tag]
        loc_ub = (b["exact_top_id"] + b["exact_res_id"]) / b["ident"]
        loc_gr = p["rule_ident"]["valid_ident"] / p["ident"]
        pair = p["pairing"] / p["ident"]
        net1 = CHASE_OPT + VISIT + WIRE_ROW - PATCH
        print(f" {tag}: identifier visits {idv/1e6:.3f}M")
        print(f"  A1 one level, local rule at the exact UB {loc_ub:.4f}: {ms(loc_ub*idv, net1):.2f} "
              f"({net1:.3f} ns a deletion = chase {CHASE_OPT} + visit {VISIT} + wire row {WIRE_ROW} - patch {PATCH:.3f})")
        print(f"     perfect pairing {pair:.4f}, selection free: {ms(pair*idv, net1):.2f}; parity by a streak walk "
              f"(>= {HOP_L2} ns an identifier visit): {ms(pair*idv, net1) - ms(idv, HOP_L2):.2f}; radius-1 rule with one "
              f"extra pass over links (>= wire row a row): {ms(pair*idv, net1) - ms(m, WIRE_ROW):.2f}")
        for K in ("16", "40"):
            c = p["chunks"][K]
            rem = c["removed"] / p["ident"] * idv
            words = c["words"] / p["ident"] * idv
            free = ms(rem, (CHASE_OPT - CHASE_REAL) + VISIT)
            paid = free - ms(words, BAND) - ms(words, LONG_PREM if K == "40" else 0.0)
            print(f"  A2 deep, words of <= {K} B: removed {rem/1e6:.3f}M, new words {words/1e6:.3f}M; walk hop >= chase hop "
                  f"({CHASE_REAL}), so net <= {CHASE_OPT - CHASE_REAL + VISIT:.3f} ns a removed visit: free bands {free:.2f}, "
                  f"bands{' and LONG premium' if K == '40' else ''} charged {paid:.2f}")
        rep = b["repeat_removable"] / b["ident"]
        print(f"  A3 repeats (every later copy free, all-in {ALL_IN} ns): {rep:.4f} of identifier visits -> {ms(rep*idv, ALL_IN):.2f}")
        print(f"     local-rule greedy share {loc_gr:.4f} (realistic body size)")

    print("\nB. Pass-1 local pair rule (open question 3 of map/theory-data.md)")
    for tag in ("x1", "dev"):
        idv, m, lit = reg[tag]
        b = B[tag]; p = P[tag]
        loc_ub = (b["exact_top_id"] + b["exact_res_id"]) / b["ident"]
        loc_gr = p["rule_ident"]["valid_ident"] / p["ident"]
        thin = THIN_RUNS * (lit / LIT)
        net_c = CHASE_OPT + VISIT - PATCH
        net_r = CHASE_REAL + VISIT - PATCH
        cls_floor = ms(thin, 5 / 4.0 * CYC)   # 5 uops a thin run at the 4-wide floor
        cls_real = ms(thin, 8 / 2.97 * CYC)   # 8 uops at pass1's IPC 2.97
        bitmap = 0.5 * (lit / LIT)
        print(f" {tag}: ceiling (UB {loc_ub:.4f}, {net_c:.3f} ns a deletion, classification at the 4-wide floor "
              f"{cls_floor:.2f}, thin bitmap {bitmap:.2f}): {ms(loc_ub*idv, net_c) - cls_floor - bitmap:.2f}; "
              f"free classification {ms(loc_ub*idv, net_c):.2f}")
        print(f"     realistic (greedy {loc_gr:.4f}, {net_r:.3f} ns, classification {cls_real:.2f}): "
              f"{ms(loc_gr*idv, net_r) - cls_real - bitmap:.2f}; L249's whole wiring classification for comparison "
              f"{ms(m, L249_CLS):.2f}")

    print("\nC. RankCert16 window-certified 16-entry head (standalone vs the shipped 14-slot move; increment over c1's floor body)")
    for tag in ("x1", "dev"):
        idv, m, lit = reg[tag]
        slot = SLOT * lit / LIT
        R = [r for r in H if r["block"].startswith(tag)]
        lits = sum(r["lits"] for r in R)
        best = None
        for W in (4, 8, 16, 32, 64, 128):
            f = sum(r[f"W{W}"]["cert_lits"] for r in R) / lits
            t = sum(r[f"W{W}"]["transitions"] for r in R) / lits
            fp = sum(r[f"W{W}"]["pure_lits"] for r in R) / lits
            tp = sum(r[f"W{W}"]["pure_transitions"] for r in R) / lits
            gate = (4 + 2 * max(0, W // 16 - 1)) * 1.497 / W   # uops a literal: load, compare, mask, branch per 16
            tr_floor = ms(0.5 * t * lit, MISS)
            tr_real = ms(t * lit, MISS)
            ceil_sa = (14 - 3) * f * slot - gate * slot - tr_floor
            real_sa = (14 - 4) * f * slot - gate * slot - tr_real - 0.2 * slot * f
            inc = (9 - 3) * f * slot - gate * slot - tr_floor
            inc_free = 9 * f * slot - tr_floor
            inc_pure = (9 - 3 + 4) * fp * slot - gate * slot - ms(0.5 * tp * lit, MISS)
            comp = f"; composed with c1 8.53 -> {8.53 + inc:.2f} (free move and gate {8.53 + inc_free:.2f})" if tag == "x1" else ""
            print(f" {tag} W{W:<3d} f {f:.4f} t {t:.4f}: standalone ceiling {ceil_sa:.2f}, realistic {real_sa:.2f}; "
                  f"increment over c1 {inc:.2f} (free move and gate {inc_free:.2f}){comp}; digit-free variant f {fp:.4f} "
                  f"increment {inc_pure:.2f}")
            if best is None or inc_free > best[1]:
                best = (W, inc_free)
        print(f"   largest increment over c1 (free move and gate) W{best[0]} {best[1]:.2f}"
              + (f"; c1 + it = {8.53 + best[1]:.2f} against the bar {BAR}" if tag == "x1" else ""))


if __name__ == "__main__":
    main()
