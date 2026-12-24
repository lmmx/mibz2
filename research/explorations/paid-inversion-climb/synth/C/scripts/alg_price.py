#!/usr/bin/env python3
"""alg_price.py (feed-w-algebra, climb w): charged ceilings and realistic savings of five alternative exact
inversion algebras against the shipped stages they replace. Reads out/alg_census.json and
$ALG_SCRATCH/alg_level2_*.npy (run alg_census.py first) and, for the identifier ascent count, the captures.
Prices: synth/tools.py T.atlas() (i9 ten-thread ns), T.N, T.STAGE_MS, corrections in vocab/prices.md:97-104.
Units: x1 CPU ms over the 233 Open blocks, route 10t_direct, release 0.5.35. No wall time anywhere.

Scaling: x1 visit counts scale by T.N["m"] / m(x1 captures); the held-out regime (dev captures) is
scaled to the x1 byte volume, T.N["n"] / n(dev captures) (its m/n is the held-out 0.23).
Evidence classes: every number printed is PRICED (counts x prices) unless marked PROVED (exhaustive
check) or UNKNOWN.
"""
import json
import os
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
SCR = Path(os.environ.get("ALG_SCRATCH", "/home/user/scratch/pic/alg-feed-w"))
SYNTH = HERE.parents[1]
sys.path[:0] = [str(SYNTH), str(SYNTH.parent / "captures")]
import tools as T  # noqa: E402
from load import blocks, load  # noqa: E402

A = T.atlas()


def ns(k):
    return A[k]["ns_10t"]


BAR = T.BAR_MS
MS = 1e-6                      # ns x count -> ms
CHASE_CORR = 29.2              # corrected chase, vocab/prices.md (1.10 ns/hop)
HOP = 1.10                     # corrected chase ns/hop
VISIT_OPT, VISIT_REAL = 2.6, 2.17   # removed visit, vocab/prices.md:97
WIRE_ROW = ns("wire_row")      # 0.214
REC = 0.22                     # tape record per visit (vocab/prices.md:98)
SPELL_IN = ns("word_copy_le16")      # 0.52
SPELL_LONG = ns("word_copy_long_exit")  # 14.11
LONG_EXTRA = SPELL_LONG - SPELL_IN   # inline -> LONG spell
STEP_FLOOR = ns("elim_step_l2_v6")   # 4.5
STEP_L3 = ns("elim_step_l3_v4d")     # 18.0
PUT16 = ns("put_inline_le16")        # 5.55
PUTCOLD = ns("put_cold_gt16")        # 13.8
PUTB = ns("put_byte")                # 0.095
WBAND = ns("wire_band")              # 8.65
MISS = ns("branch_miss")             # 3.65
L1HOP = ns("rand_hop_mlp_open_l1")   # 0.67
L2HOP = ns("rand_hop_mlp_open_l2")   # 1.33
L3HOP = ns("rand_hop_mlp_open_l3")   # 4.45
RANK = ns("rank_wavefront_op")       # 5.2
RADIX4 = ns("radix_pass_4b")         # 2.9
SCAN_FLOOR = 0.10                    # ns/row: vector compare of adjacent links (identification floor)
SEL_FLOOR = 0.15                     # ns/piece: branch-free select of profitable pieces (AVX2 compress emulation)
PROBE = 1.0                          # ns: L1 probe of a merged (word, word) pair against the dictionary


def main():
    C = json.loads((HERE / "out" / "alg_census.json").read_text())
    pooled, blks = C["pooled"], C["blocks"]
    res = {}
    for tag in ("x1", "dev"):
        P = pooled[tag]
        k = T.N["m"] / P["m"] if tag == "x1" else T.N["n"] / P["n"]
        m = P["m"] * k
        R = {"scale": k, "m_scaled": m}

        # F1 Lyndon / bijective: one n-cycle (PROVED by exhaustive check); BWTS is not transmitted
        R["F1_lyndon"] = {"one_cycle_all_blocks": P["one_cycle_all"], "ceiling": 0.0, "realistic": 0.0}

        # F2 cycle leaders: hop count invariant (NestedRef.lean:238,299); lane drain <= 4.6 recorded (L271)
        R["F2_leaders"] = {"hops": m, "ceiling": 4.6, "realistic": 0.0, "note": "recorded L271 lane drain bound"}

        # F3a exit-map factorisation Psi_S = X o psi
        nl = P["nonliteral_visits"] * k
        bands = T.N["bands"] if tag == "x1" else T.N["bands"] * (P["m"] * k) / T.N["m"]  # UNKNOWN scaling for dev
        removed_wiring = bands * WBAND + nl * WIRE_ROW
        extra_lookup = nl * L1HOP
        mp = P["type_mispredict_mean"]
        branch_real = mp["H8"] * m * MISS
        branch_free_alt = m * L1HOP - extra_lookup     # lookup on every hop instead of a branch
        R["F3a_exitmap"] = {
            "nonliteral": nl, "bands": bands, "replaced_ms": removed_wiring * MS,
            "extra_lookup_ms": extra_lookup * MS, "branch_H8_ms": branch_real * MS,
            "branch_H12_ms": mp["H12"] * m * MISS * MS, "branchfree_alt_ms": branch_free_alt * MS,
            "ceiling": (removed_wiring - extra_lookup) * MS,
            "realistic": (removed_wiring - extra_lookup - min(branch_real, branch_free_alt)) * MS,
        }
        # F3b nibble-radix factorisation LF = sigma_hi o sigma_lo: two 16-ary rank ops a hop
        replaced = (T.STAGE_MS["pass1"] + T.STAGE_MS["wire"] + CHASE_CORR) * (m / T.N["m"])
        cost = 2 * RANK * m * MS
        R["F3b_nibble"] = {"replaced_ms": replaced, "cost_ms": cost, "ceiling": replaced - cost,
                           "realistic": replaced - cost}

        # F4 S-adic level 2, one elimination step per labelled piece of Psi_S
        L2 = np.concatenate([np.load(SCR / f"alg_level2_{b['tag']}-b{b['idx']}.npy")
                             for b in blks if b["tag"] == tag])
        l, newp, p16, pgt, pbytes, lcross, nb = (L2[:, i].astype(float) for i in range(7))
        ident_floor = m * SCAN_FLOOR        # identification of pieces on the whole set (bookkeeping rule)
        ident_real = m * WIRE_ROW
        # flattened words (dictionary puts)
        ben_c = l * VISIT_OPT - STEP_FLOOR - p16 * PUT16 - pgt * PUTCOLD - pbytes * PUTB - lcross * LONG_EXTRA
        ben_r = l * VISIT_REAL - STEP_L3 - p16 * PUT16 - pgt * PUTCOLD - pbytes * PUTB - lcross * LONG_EXTRA - nb * WBAND
        # nested references (no puts; emission keeps m level-1 lookups, NestedRef.lean:299)
        nest_c = l * (HOP + REC) - STEP_FLOOR
        nest_r = l * (HOP + REC - SPELL_IN) - STEP_L3 - nb * WBAND
        sel_c, sel_r = ben_c > 0, ben_r > 0
        # whole-set bookkeeping beyond the piece scan: selecting pieces (all pieces, vector select floor)
        # and a dedupe probe of each new merged band against the dictionary (selected pieces only)
        sel_all = len(L2) * k * SEL_FLOOR
        probe_c = float((nb[sel_c] * PROBE).sum() * k)
        sweep = {}
        for band in (0.0, 0.72, MISS, WBAND):
            bb = ben_c - nb * band - nb * PROBE
            sweep[str(band)] = float(bb[bb > 0].sum() * k * MS - ident_floor * MS - sel_all * MS)
        bb = ben_c - nb * PROBE              # the charged ceiling body (bands free): its own selection
        s2 = bb > 0
        charged = {"pieces_selected": float(s2.sum() * k), "rows_removed": float(l[s2].sum() * k),
                   "rows_removed_frac_m": float(l[s2].sum() / P["m"]),
                   "gross_ms": float(ben_c[s2].sum() * k * MS), "probe_ms": float((nb[s2] * PROBE).sum() * k * MS),
                   "identify_ms": ident_floor * MS, "select_ms": sel_all * MS,
                   "puts_le16": float(p16[s2].sum() * k), "puts_gt16": float(pgt[s2].sum() * k),
                   "long_cross": float(lcross[s2].sum() * k)}
        charged["total_ms"] = charged["gross_ms"] - charged["probe_ms"] - charged["identify_ms"] - charged["select_ms"]
        # removed-visit price at which the charged ceiling would reach the bar (bands free / one mispredict a band)
        cross = {}
        base = - STEP_FLOOR - p16 * PUT16 - pgt * PUTCOLD - pbytes * PUTB - lcross * LONG_EXTRA
        for band in (0.0, MISS):
            cross[str(band)] = None
            for v in np.arange(VISIT_OPT, 6.0001, 0.05):
                bb = l * v + base - nb * (PROBE + band)
                if bb[bb > 0].sum() * k * MS - ident_floor * MS - sel_all * MS >= BAR:
                    cross[str(band)] = round(float(v), 2)
                    break
        R["F4_sadic"] = {
            "visit_price_crossing_ns": cross,
            "pieces": len(L2) * k, "rows_per_piece": float(l.mean()),
            "pieces_singleton_frac": float((l == 1).mean()),
            "rows_in_selected_ceiling": float(l[sel_c].sum() * k),
            "selected_pieces_ceiling": float(sel_c.sum() * k),
            "gross_ceiling_ms": float(ben_c[sel_c].sum() * k * MS),
            "ident_floor_ms": ident_floor * MS,
            "free_band_free_select_ms": float(ben_c[sel_c].sum() * k * MS - ident_floor * MS),
            "select_all_pieces_ms": sel_all * MS, "dedupe_probe_ms": probe_c * MS,
            "ceiling": sweep["0.0"], "charged_body": charged,
            "ceiling_by_band_price": sweep,
            "realistic": float(ben_r[sel_r].sum() * k * MS - ident_real * MS
                               - len(L2) * k * MISS * float(min(np.mean(l > 1), np.mean(l == 1))) * MS),
            "long_cross_in_selected": float(lcross[sel_c].sum() * k),
            "nested_ceiling": float(nest_c[nest_c > 0].sum() * k * MS - ident_floor * MS - sel_all * MS),
            "nested_realistic": float(nest_r[nest_r > 0].sum() * k * MS - ident_real * MS),
            "all_pieces_flat_ceiling": float(ben_c.sum() * k * MS - ident_floor * MS),
            "length_hist": {str(x): int((l == x).sum()) for x in (1, 2, 3, 4)} | {">=5": int((l >= 5).sum())},
        }

        # F5 batch / sort inversion: ruling-set list ranking then a radix scatter of (pos, code)
        passes = 2                                   # 17-18 bit positions, 11-bit digits
        replaced = (CHASE_CORR + REC * T.N["m"] * MS) * (m / T.N["m"])
        cost_rank = CHASE_CORR * (m / T.N["m"]) + 0.1 * m * MS     # rulers' walks cover every row + assignment
        cost_sort = passes * RADIX4 * m * MS
        bits = max(b["pos_bits"] for b in blks if b["tag"] == tag)
        cost_wyllie = bits * L2HOP * m * MS
        R["F5_batch"] = {"replaced_ms": replaced, "ruling_set_sort_ms": cost_rank + cost_sort,
                         "wyllie_ms": cost_wyllie, "ceiling": replaced - (cost_rank + cost_sort),
                         "realistic": replaced - (cost_rank + cost_sort)}
        res[tag] = R

    # identifier sector: one-level DAG pull over hex ascents (context for 'cut m')
    asc = {"x1": [0, 0], "dev": [0, 0]}
    for b in blocks():
        B = load(b)
        wlen = np.asarray(B.wlen, np.int64)
        off = np.asarray(B.off, np.int64)
        text = np.asarray(B.text)
        lit = wlen == 1
        d = np.diff(np.r_[0, lit.astype(np.int8), 0])
        s0, e0 = np.flatnonzero(d == 1), np.flatnonzero(d == -1)
        for a, e in zip(s0.tolist(), e0.tolist()):
            if 33 <= e - a <= 64:
                bt = text[off[a:e]].astype(np.int16)
                asc[b[0]][0] += int((bt[1:] > bt[:-1]).sum())   # visit j+1 pulled into j iff b_j < b_(j+1)
                asc[b[0]][1] += e - a
    for tag in ("x1", "dev"):
        P = pooled[tag]
        k = res[tag]["scale"]
        m = res[tag]["m_scaled"]
        frac = asc[tag][0] / asc[tag][1]
        ident = P["ident_visits"] * k
        removed = frac * ident
        save_opt = VISIT_OPT - WIRE_ROW          # in/after wiring the removed row is still wired
        res[tag]["ident"] = {
            "ident_share_of_m": P["ident_visits"] / P["m"], "hex_share_of_ident_bytes": P["ident_hex_bytes"] / P["ident_visits"],
            "ascent_frac": frac, "removed_one_level": removed,
            "ceiling_L2_access": (removed * (save_opt - L2HOP) - m * SCAN_FLOOR) * MS,
            "ceiling_chase_access": (removed * (save_opt - HOP) - m * SCAN_FLOOR) * MS,
            "all_streaks_one_visit_gross": (P["ident_visits"] - P["ident_streaks"]) * k * save_opt * MS,
        }
        # full streak contraction (every identifier streak -> one visit) by repeated one-level pulls:
        # one dependent access per removed visit (chase-hop price), a test of all m rows at level 1 and of the
        # surviving candidates at later levels (geometric, ratio 1 - ascent fraction), one cold LONG put per
        # streak (identifiers are unique words) and the head's spell moving from inline to LONG
        rem = (P["ident_visits"] - P["ident_streaks"]) * k
        streaks = P["ident_streaks"] * k
        mean_len = P["ident_visits"] / P["ident_streaks"]
        later = P["ident_visits"] * k * SCAN_FLOOR * ((1 - frac) / frac)
        terms = {"gross": rem * save_opt, "access": rem * HOP, "test_level1": m * SCAN_FLOOR,
                 "test_later": later, "puts": streaks * (PUTCOLD + mean_len * PUTB), "long_heads": streaks * LONG_EXTRA}
        res[tag]["ident"]["full_streak_terms_ms"] = {kk: v * MS for kk, v in terms.items()}
        res[tag]["ident"]["full_streak_ceiling"] = (terms["gross"] - terms["access"] - terms["test_level1"]
                                                   - terms["test_later"] - terms["puts"] - terms["long_heads"]) * MS
        res[tag]["ident"]["levels_needed"] = float(np.log(mean_len) / np.log(1 / (1 - frac)))
        # removed-visit price (before the wire_row the removed row still pays) at which one level reaches the bar
        res[tag]["ident"]["one_level_crossing_ns"] = WIRE_ROW + HOP + (BAR + m * SCAN_FLOOR * MS) / (removed * MS)
    (HERE / "out" / "alg_price.json").write_text(json.dumps(res, indent=1) + "\n")
    for tag in ("x1", "dev"):
        R = res[tag]
        print(f"== {tag} (scale {R['scale']:.3f}, m_scaled {R['m_scaled']:.0f}); bar {BAR}")
        for f in ("F1_lyndon", "F2_leaders", "F3a_exitmap", "F3b_nibble", "F4_sadic", "F5_batch"):
            print(f"  {f:12s} ceiling {R[f]['ceiling']:9.2f}  realistic {R[f]['realistic']:9.2f}")
        print("  F3a detail", {kk: round(v, 3) for kk, v in R["F3a_exitmap"].items() if isinstance(v, float)})
        print("  F4 detail", {kk: (round(v, 3) if isinstance(v, float) else v) for kk, v in R["F4_sadic"].items()})
        print("  F5 detail", {kk: round(v, 2) for kk, v in R["F5_batch"].items()})
        print("  ident", {kk: (round(v, 4) if isinstance(v, float) else {a: round(b, 3) for a, b in v.items()})
                          for kk, v in R["ident"].items()})


if __name__ == "__main__":
    main()
