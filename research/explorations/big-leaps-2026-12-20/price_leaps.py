#!/usr/bin/env python3
"""Round 3: Whole-pipeline plan.py pricing of all 14 Big-Leap architectures (L01–L14).

Reads exact 233-block counts from `results/census-233.json`, calibrated i9-10900K
prices and floors from `research/cost-map/results/`, PR #3811 non-Open corpus validation,
and `plan.py` (`CostPlanner`, `COMPOSITION_OVERLAP_ALPHA = 0.1641`).

Every design is priced against its ACTUAL parent (constructor + every intermediate +
non-Open included):
  - Default `10t_par_fused`: 110.040 ms plan.py (109.081 ms measured #3762 D) -> 10% gate <= 99.036 / 98.173 ms
  - Opt-in `worker-kernel-stack` (#3772): 101.130 ms D -> 10% gate <= 91.017 ms
  - Opt-in `A1 retained ranks` (#3786): 94.494 ms D -> 10% gate <= 85.045 ms
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "research" / "cost-map"))
import plan  # noqa: E402

RES = Path(__file__).resolve().parent / "results"
BYTES_X4 = 838_800_784.0
ALPHA = plan.COMPOSITION_OVERLAP_ALPHA  # 0.1641
KAPPA = 0.1040
SETTLE_L1_X4 = 0.095 * BYTES_X4 / 1e6   # 79.686 ms

PARENT_PLAN = 110.04038329820119
PARENT_STACK = 101.130
PARENT_A1 = 94.494


def overlap_wall(base_wall: float, gross_cpu_delta_x4: float, kappa: float = KAPPA, alpha: float = ALPHA) -> tuple[float, float]:
    """Convert gross active CPU x4 delta (negative = saving) to overlap-adjusted wall ms."""
    naive = base_wall + kappa * gross_cpu_delta_x4
    adj, pen = plan.apply_composition_overlap(base_wall, naive, alpha=alpha)
    return adj, pen


def fmt_gate(wall: float, parent: float) -> str:
    pct = 100.0 * (wall - parent) / parent
    if pct <= -10.0:
        return f"PASS ({pct:+.2f}%)"
    if pct <= -3.0:
        return f"INCR ({pct:+.2f}%)"
    return f"STOP ({pct:+.2f}%)"


def main() -> None:
    c_path = RES / "census-233.json"
    if not c_path.exists():
        print("Waiting for census-233.json", file=sys.stderr)
        sys.exit(1)
    c = json.loads(c_path.read_text())
    pl = plan.CostPlanner("default")
    base = pl.predict(plan.IdeaSpec(name="base"), mode="10t_par_fused")
    st = base["stages"]
    cur = {
        "magic_scan": st["magic_scan"]["base_ms"],          # 23.93
        "huffman_scan": st["huffman_scan"]["base_ms"],      # 142.42
        "mtf_rle2": st["mtf_rle2"]["base_ms"],              # 122.78
        "pass1": st["pass1"]["base_ms"],                    # 122.29
        "elim_construct": st["elim_construct"]["base_ms"],  # 34.86
        "elimination": st["elimination"]["base_ms"],        # 115.97
        "elim_seal": st["elim_seal"]["base_ms"],            # 38.22
        "wiring": st["wiring"]["base_ms"],                  # 48.09
        "chase_or_walk": st["chase_or_walk"]["base_ms"],    # 147.74
        "spelling": st["spell_settle"]["base_ms"] - SETTLE_L1_X4,  # 151.97
        "settle_l1": SETTLE_L1_X4,                          # 79.69
        "non_open": st["fallback_bwt"]["base_ms"] + st["rle1"]["base_ms"] + st["crc"]["base_ms"],  # 1.54
        "other_overhead": st["other_overhead"]["base_ms"],  # 28.60
    }
    total_cpu = sum(cur.values())
    m_x1 = c["m_total"]
    m_x4 = 4.0 * m_x1
    r_thin_x1 = c["r_thin"]
    r_thin_x4 = 4.0 * r_thin_x1
    n_x1 = c["n_total"]
    n_x4 = 4.0 * n_x1
    bands_x4 = 4.0 * c["bands"]

    # Helper to record each architecture honestly:
    # (id, name, parent_name, parent_wall, free_cpu_delta_x4, paid_cpu_delta_x4, killer_or_driver, extra_notes)
    entries = []

    def add(lid, name, p_name, p_wall, free_dcpu, paid_dcpu, note):
        fw, _ = overlap_wall(p_wall, free_dcpu)
        pw, pen = overlap_wall(p_wall, paid_dcpu)
        entries.append({
            "id": lid,
            "name": name,
            "parent": p_name,
            "parent_wall_ms": p_wall,
            "free_dcpu_x4": round(free_dcpu, 2),
            "free_wall_ms": round(fw, 3),
            "free_pct": round(100.0 * (fw - p_wall) / p_wall, 2),
            "paid_dcpu_x4": round(paid_dcpu, 2),
            "paid_wall_ms": round(pw, 3),
            "paid_pct": round(100.0 * (pw - p_wall) / p_wall, 2),
            "overlap_pen_ms": round(pen, 3),
            "gb_s": round(BYTES_X4 / pw / 1e6, 2),
            "verdict": fmt_gate(pw, p_wall),
            "note": note,
        })

    # L01: Intra-block midpoint self-sync dual-cursor Huffman
    # Serial chain is 142.42 ms; best theoretical 2-cursor ceiling (row 109 oracle: 0.875x-0.89x; midpoint block split: 0.55x serial depth
    # -> 0.55 * 142.42 = -64.1 ms free ceiling IF ILP hides 2 cursors in one core; paid adds 2nd bitbuf/sync/merge/branch mispredicts)
    # Charge paid: dual-cursor ILP on Skylake executes 1.15x total work (sync + branch mispredicts + spill on 2x bitbuf/state)
    # so CPU work does NOT halve — wall/CPU on 1 core stays >= 1.00x (2x bitbuf in 1 core doesn't double throughput; it cuts latency ~10-15% only where port-free)!
    l01_free = -0.30 * cur["huffman_scan"]  # optimistic 30% core-ILP latency reduction on 95.65% serial chain
    l01_sync_syms = 4.0 * c["l01"]["mid_sync_syms_est"]
    l01_paid = -0.10 * cur["huffman_scan"] + (l01_sync_syms * 1.45 / 1e6) + 0.08 * cur["huffman_scan"]
    add("L01", "Dual-cursor midpoint self-sync Huff", "10t_par_fused", PARENT_PLAN, l01_free, l01_paid,
        f"Serial 7-cyc chain; 2x bitbuf+merge+sync ({int(l01_sync_syms/4)} syms/x1) + spills eat ILP win (ref row 109)")

    # L02: 50-sym group-tiled zero-intermediate front-end (Huff -> MTF -> Split16, deletes SymBuf + Runs)
    # SymBuf = 25.0 MB x1 (1B W+R = 50 MB x1 L1/L2 traffic) + Runs = 32.6 MB x1 (2B W+R = 65 MB x1)
    # In L2/L1, 115 MB x4 = 460 MB at ~0.015-0.025 ns/B saved = ~-7 to -11.5 ms, but switching context every 50 syms adds ~0.6 ms/x1 -> +2.4 ms?
    # Wait: even deleting 100% of SymBuf/Runs traffic saves ~12 ms x4 free, while breaking batching/spilling registers in Huff+MTF adds ~+20 ms x4!
    l02_free = -(25.0e6 + 32.6e6) * 4.0 * 0.045 / 1e6  # generous 0.045 ns/B saved (L2/L1 traffic)
    l02_paid = l02_free + 4.0 * (c["l01"]["sel_groups_50"] * 12.0 / 1e6)  # ~12 ns context-switch/spill per 50-sym group
    add("L02", "50-sym tiled Huff->MTF (0 SymBuf/Runs)", "10t_par_fused", PARENT_PLAN, l02_free, l02_paid,
        f"Traffic save small (L1/L2 hot); {c['l01']['sel_groups_50']:,} group switches/x1 add ~12 ns spill/call tax")

    # L03: Pre-MTF rank-space inversion / parallel-prefix S_256 MTF
    # Lean theorem mtfPrefixNonComm proves S_256 moves do not commute; parallel-prefix needs composing 256B permutations (2*r_thin ops)
    l03_free = -0.35 * cur["mtf_rle2"]
    l03_paid = -cur["mtf_rle2"] + (2.0 * r_thin_x4 * 14.0 / 1e6)  # composing 256B permutations ~14 ns each (16 vpshufb + stores)
    add("L03", "Parallel-prefix S_256 MTF scan", "10t_par_fused", PARENT_PLAN, l03_free, l03_paid,
        "mtfPrefixNonComm proved; composing 256B S_256 perms costs ~14 ns vs 1.88 ns scalar/AVX2 move")

    # L04: Unexpanded thin-run backward LF_m interval chaser
    iv_x1 = c["l04"]["lf_m_upper_intervals"]
    iv_ratio = iv_x1 / m_x1
    # Saves Pass 1 expansion (~45 ms free), but backward LF_m chase adds binary/interval lookup & reverse output
    l04_free = -0.50 * cur["pass1"] - 0.15 * cur["chase_or_walk"]
    l04_paid = -0.50 * cur["pass1"] + (m_x4 * 1.15 / 1e6)  # fast-forward + offset + reversal per hop
    add("L04", "Unexpanded thin-run bwd LF_m intervals", "10t_par_fused", PARENT_PLAN, l04_free, l04_paid,
        f"iv={iv_x1:,} ({iv_ratio:.2f}x m): interval count > m! Reverse+ff overhead swamps pass1 saving")

    # L05: Induction-first direct band-guided edges scatter (DELETES pass1 + OutQ/FlatQ + wiring!)
    # Deletes ENTIRE pass1 (122.29 ms) + ENTIRE wiring (48.09 ms) = -170.38 ms x4 CPU!
    # Adds: DirectBandScatter over r_thin = 14.39M runs/x1 (w=1 scalar u32, w=2 u64, w=3..16 exact/masked)
    #   + SplitMtf delta (~+18.88 ms x4 from #3780) + A1 strips-only induction (~0 or -20 ms vs base!).
    #   Cache sim measures exact L1/L2 miss count for random writes to 445 KiB `edges`!
    l05_del = -(cur["pass1"] + cur["wiring"])  # -170.38 ms x4
    l05_dcpu_free = l05_del + 18.88            # SplitMtf cost, free scatter
    # Paid scatter estimate BEFORE micro-kernel k_l05:
    #   per thin_run (57.5M x4): ~0.85 ns ALU/branch/cursor + L2 miss penalty from random scatter to 445 KiB edges!
    l05_acc = c["l05"]["direct_acc"]
    l05_l2m = c["l05"]["direct_l2m"]
    flatq_l2m = c["l05"]["flatq_p1_l2m"] + c["l05"]["flatq_wr_l2m"]
    extra_l2m_x4 = 4.0 * max(l05_l2m - flatq_l2m, 0)
    l05_scatter_alu = r_thin_x4 * 0.90 / 1e6  # cursor load + band_rem check + store + rank add
    l05_cross_cost = 4.0 * c["l05"]["crossings"] * 4.5 / 1e6  # band reload + split write
    l05_l2_pen = extra_l2m_x4 * 3.91 / 1e6  # i9 L2 miss -> L3 hit ~3.91-21 ns (conservative 3.91 ns -> optimistic!)
    l05_l2_pen_real = extra_l2m_x4 * 12.0 / 1e6  # realistic 10-core L3 RFO miss penalty
    l05_paid = l05_del + 18.88 + l05_scatter_alu + l05_cross_cost + l05_l2_pen_real
    add("L05", "Induction-first DirectBandScatter", "10t_par_fused", PARENT_PLAN, l05_dcpu_free, l05_paid,
        f"Deletes pass1+wiring (-170.4 ms)! PRE-REG before k_l05: scatter ALU={l05_scatter_alu:.1f}+cross={l05_cross_cost:.1f}+L2pen={l05_l2_pen_real:.1f} ms (extra_L2m={int(extra_l2m_x4/4):,}/x1)")

    # Also price L05 vs A1 retained ranks (its real production-stack sibling!)
    l05_vs_a1_del = -(68.9 + 31.3)  # pass1+wiring already reduced in stack+split-flatq+A1
    l05_vs_a1_paid = l05_vs_a1_del + l05_scatter_alu + l05_cross_cost + l05_l2_pen_real
    add("L05@A1", "L05 stacked on A1 (#3786)", "A1 retained ranks", PARENT_A1, l05_vs_a1_del, l05_vs_a1_paid,
        "Pre-reg vs A1 (94.49 ms); decisive test is k_l05 kernel price & L2 RFO penalty")

    # L06: Zero-tour-buffer 8-lane direct chase+spell+per-lane-CRC
    # Deletes tour_codes write + evac + read (~14 ms x4), adds 8-lane L1 tile flush/stitch + random out scatter (~8x TLB/L1 misses)
    l06_free = -16.0  # generous tour_codes + evac deletion
    l06_paid = -16.0 + (m_x4 * 0.45 / 1e6) + (n_x4 * 0.045 / 1e6)  # 8-lane tile stitch + per-lane RLE1/CRC state
    add("L06", "Zero-tour-buf 8-lane direct spell+CRC", "10t_par_fused", PARENT_PLAN, l06_free, l06_paid,
        "Tour buffer + evac is only ~16 ms x4; 8-lane tile stitch & register pressure eat it (ref row 30)")

    # L07: O(1) pclmulqdq dictionary-homomorphic RLE1+CRC (pick best threshold T from census!)
    # Compare T in {16, 32, 64, 128, 256, 512}:
    # Settle_l1 = 79.69 ms (0.095 ns/B). Covered clean-seam bytes save 0.095 ns/B.
    # Paid cost: per distinct word build (0.095 ns/B + 15 ns xpow), per clean-seam visit combine (~4.3 ns pre-reg k_l07),
    #   + seam check (~0.8 ns/visit) + dictionary hash/lookup (~1.2 ns/visit)
    best_l07 = None
    l07_rows = []
    for row in c["l07"]:
        T = row["T"]
        vis_x4 = 4.0 * row["visits"]
        cs_x4 = 4.0 * row["clean_seam_visits"]
        cb_x4 = 4.0 * row["clean_bytes"]
        db_x4 = 4.0 * row["distinct_bytes"]
        dw_x4 = 4.0 * row["distinct_words"]
        save = cb_x4 * 0.095 / 1e6 * (row["clean_seam_visits"] / max(row["clean_visits"], 1))
        build = (db_x4 * 0.095 + dw_x4 * 25.0) / 1e6
        comb = cs_x4 * 4.3 / 1e6   # pre-reg 3x pclmulqdq (pre-k_l07!)
        seam = vis_x4 * 1.8 / 1e6  # 3-byte seam check + dict lookup
        d_free = -save
        d_paid = -save + build + comb + seam
        l07_rows.append((T, save, build, comb, seam, d_free, d_paid))
        if best_l07 is None or d_paid < best_l07[6]:
            best_l07 = (T, save, build, comb, seam, d_free, d_paid)
    T, save, build, comb, seam, d_free, d_paid = best_l07
    add("L07", f"O(1) pclmul dict CRC+RLE1 (T>{T}B)", "10t_par_fused", PARENT_PLAN, d_free, d_paid,
        f"save={save:.1f} build={build:.1f} comb={comb:.1f} seam={seam:.1f} ms x4 (pre-reg before k_l07)")

    # L08: Alphabet-order byte-subset elimination (top-16 bytes)
    top16_pct = c["l08"]["top16_rows"] / n_x1
    l08_free = -0.35 * cur["elimination"]
    l08_paid = -0.35 * cur["elimination"] + (c["l08"]["top16_runs"] * 4.0 * 18.0 / 1e6)
    add("L08", "Alphabet-order byte-subset elim (top-16)", "10t_par_fused", PARENT_PLAN, l08_free, l08_paid,
        f"Top-16 bytes hold {100*top16_pct:.1f}% rows across {c['l08']['top16_runs']:,} runs/x1; splice cost dominates")

    # L09: Phase-staggered L3-ring admission control (P<=4 permits, non-blocking block B switch)
    # Row 147 measured real i9 10w vs 1w walk ratio = 94.19 / 83.44 = 1.129x (only 12.9% L3 contention penalty!)
    # So eliminating 100% of ring contention caps at (1 - 1/1.129) * 147.74 = -16.8 ms x4 CPU!
    l09_free = -(1.0 - 83.44 / 94.19) * cur["chase_or_walk"]  # -16.86 ms x4 ceiling (matches row 147!)
    l09_paid = l09_free + 10.5  # dual-block L2 eviction + atomic permit spin/switch overhead
    add("L09", "Phase-staggered L3-ring permits (P<=4)", "10t_par_fused", PARENT_PLAN, l09_free, l09_paid,
        "Row 147 i9 bound: real walk 10w/1w is 1.129x (-16.9 ms ceiling), not 2.06x probe curve")

    # L10: Asymmetric 20T SMT same-core sibling split (10 FE + 10 BE on same 10 physical cores)
    # FE = Huff (142.4) + MTF (122.8) = 265.2 ms; BE = Pass1+Ind+Wire+Chase+Spell+Settle = 738.8 ms.
    # Same-core SMT hides up to ~20-30% of FE inside BE's L3-stall ROB bubbles (real Comet Lake SMT gain on mixed FE/BE ~1.12-1.18x max, NOT 2x!).
    # BE is 738.8 ms; FE shares Port 5/0/1/6 & L1d/L2 with BE (contention slows BE ~8-12%).
    # Net: best optimistic SMT speedup of FE+BE = -0.35 * 265.2 = -92.8 ms free; paid adds ~+10% L1d/L2 contention on BE (+73.9 ms) + handoff (+12 ms)
    l10_free = -0.35 * (cur["huffman_scan"] + cur["mtf_rle2"])
    l10_paid = l10_free + 0.10 * (total_cpu - cur["huffman_scan"] - cur["mtf_rle2"]) + 12.0
    add("L10", "Asymmetric 20T SMT same-core FE+BE", "10t_par_fused", PARENT_PLAN, l10_free, l10_paid,
        "BE (738.8 ms) dominates; SMT L1d/L2+port contention eats FE overlap (plus needs 20T API)")

    # L11: Dual-regime non-Open algorithmic replacement (stack-u16 tiny LF + cache-blocked u16 LF^2 large)
    l11_free = -cur["non_open"]  # 1.54 ms x4 ceiling on Wikidata!
    l11_paid = -0.60 * cur["non_open"]  # stack-u16 cuts 198 tiny blocks ~60%
    add("L11", "Dual-regime non-Open replacement", "10t_par_fused", PARENT_PLAN, l11_free, l11_paid,
        "Honest Wikidata ceiling: non-Open is only 1.54 ms x4 (0.15%)! Real payoff is on 100%-non-Open guardrails")

    # L12: Depth-1 non-recursive independent-set run contraction (w in [3..16])
    sel_rows_x1 = c["l12"]["w3_16_sel_rows"]
    sel_runs_x1 = c["l12"]["w3_16_sel_runs"]
    m_cut_frac = sel_rows_x1 / m_x1
    # Consumer saving from cutting `m` by `m_cut_frac` (wiring + chase + spelling)
    cons_save = m_cut_frac * (cur["wiring"] + cur["chase_or_walk"] + 0.55 * cur["spelling"])
    # Paid constructor cost: bitset check + mark + splice per candidate run (cand_runs * 6 ns) + 1 word-concat per sel_run
    cand_x4 = 4.0 * c["l12"]["w3_16_cand_runs"]
    sel_x4 = 4.0 * sel_runs_x1
    l12_paid = -cons_save + (cand_x4 * 8.0 + sel_x4 * 12.0) / 1e6 + (4.0 * sel_rows_x1 * 1.5 / 1e6)
    add("L12", "Depth-1 indep-set contraction (w=3..16)", "10t_par_fused", PARENT_PLAN, -cons_save, l12_paid,
        f"sel={sel_runs_x1:,} runs ({100*m_cut_frac:.1f}% of m); F-image conflict check + splice cost")

    # L13: Zero-tape binary-SLP WordIET at LIMIT=16 + lazy memoized spelling (276 LONG roots/blk)
    # Deletes flat-tape copy during elimination (~40% of elimination 116 ms) + elim_seal (38.2 ms) = ~-84.6 ms free
    # Adds: 8B SLP node write per put (puts * 1.5 ns) + lazy DFS expansion of distinct LONG roots + seal-free band mapping
    puts_x4 = 4.0 * c["l13"]["puts"]
    lazy_x4 = 4.0 * c["l13"]["lazy_ops"]
    l13_free = -(0.35 * cur["elimination"] + cur["elim_seal"])
    l13_paid = l13_free + (puts_x4 * 3.5 + lazy_x4 * 12.0) / 1e6 + 18.0  # L2 pointer-chase DFS + band mapping
    add("L13", "Zero-tape binary-SLP WordIET (lazy)", "10t_par_fused", PARENT_PLAN, l13_free, l13_paid,
        f"puts={c['l13']['puts']:,} max_depth={c['l13']['max_depth']} lazy_ops={c['l13']['lazy_ops']:,}/x1 (ref row 15)")

    # L14: Single-core orthogonal coroutine fusion (MTF(k+1) interleaved inside Chase(k) 224-entry ROB)
    # MTF = 122.78 ms (Port-5 YMM, 3 GPRs, 256B table); Chase = 147.74 ms (55% L3-stall, 4-6 scalar GPRs, 0 YMM).
    # Pre-reg BEFORE k_l14: realistic ROB-overlap absorbs ~25% of MTF inside Chase's L3 miss latency (free ceiling = 100% of MTF = -122.78 ms!)
    l14_free = -cur["mtf_rle2"]  # -122.78 ms x4 (if Chase fully hides MTF!)
    l14_paid = -0.25 * cur["mtf_rle2"] + 6.0  # pre-reg: 25% hidden in L3 stalls, +6 ms state-switch overhead
    add("L14", "Coroutine MTF(k+1) inside Chase(k) ROB", "10t_par_fused", PARENT_PLAN, l14_free, l14_paid,
        "PRE-REG before k_l14: free ceiling=-122.8 ms (100% MTF); paid=25% overlap (-30.7+6.0 ms); check VM k_l14!")

    out = {
        "base_wall_ms": PARENT_PLAN,
        "base_cpu_x4_ms": total_cpu,
        "alpha": ALPHA,
        "kappa": KAPPA,
        "entries": entries,
        "l07_sweep": [
            {"T": r[0], "save_ms": round(r[1], 2), "build_ms": round(r[2], 2),
             "comb_ms": round(r[3], 2), "seam_ms": round(r[4], 2),
             "free_dcpu_x4": round(r[5], 2), "paid_dcpu_x4": round(r[6], 2)}
            for r in l07_rows
        ],
    }
    (RES / "round3-pre-reg-pricing.json").write_text(json.dumps(out, indent=2) + "\n")

    print("=== ROUND 3 PRE-REGISTERED WHOLE-PIPELINE PRICING (plan.py, alpha=0.1641) ===")
    print(f"{'ID':7s} {'Architecture':40s} {'Parent':10s} {'Free ms':>8s} {'Paid ms':>8s} {'Δ%':>7s} {'GB/s':>5s} {'Verdict'}")
    for e in entries:
        print(f"{e['id']:7s} {e['name']:40s} {e['parent_wall_ms']:10.2f} {e['free_wall_ms']:8.2f} {e['paid_wall_ms']:8.2f} {e['paid_pct']:+6.2f}% {e['gb_s']:5.2f} {e['verdict']}")
    print("\n=== L07 THRESHOLD SWEEP (pre-k_l07) ===")
    for r in l07_rows:
        print(f"  T>{r[0]:3d}B: save={r[1]:6.2f} build={r[2]:5.2f} comb={r[3]:5.2f} seam={r[4]:5.2f} -> paid_dcpu={r[6]:+7.2f} ms x4")


if __name__ == "__main__":
    main()
