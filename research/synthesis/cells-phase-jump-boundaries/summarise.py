#!/usr/bin/env python3
"""Summarise exact phase-jump accounting on the 233 real Wikidata blocks."""
import json
import math
import sys
from pathlib import Path

BIN_LABELS = [
    "|V|=0",
    "|V|=1",
    "|V|=2..3",
    "|V|=4..7",
    "|V|=8..15",
    "|V|=16..31",
    "|V|=32..63",
    "|V|=64..127",
    "|V|=128..255",
    "|V|>=256",
]


def agg(rows, label):
    nb = len(rows)
    n_tot = sum(r["n"] for r in rows)
    d_tot = sum(r["d"] for r in rows)
    runs_tot = sum(r["raw_runs"] for r in rows)

    def S(eng, key):
        return sum(r[eng][key] for r in rows)

    elem_steps = S("elem", "steps")
    elem_ties = S("elem", "ties")
    elem_clos = S("elem", "closures")
    elem_strict = elem_steps - elem_ties
    elem_bwr = S("elem", "build_wr")
    elem_swr = S("elem", "search_wr")
    elem_twr = elem_bwr + elem_swr + S("elem", "maint_wr")
    elem_bsw = S("elem", "build_sw")
    elem_jsw = S("elem", "jump_sw")
    elem_tsw = elem_bsw + elem_jsw + S("elem", "maint_sw")
    elem_rec = S("elem", "recipe_concat")
    elem_w16 = S("elem", "w16")
    elem_long = S("elem", "long")
    elem_ns = S("elem", "ns")

    m1_ph = S("m1", "phases")
    m1_frp = S("m1", "full_rot_phases")
    m1_pop = S("m1", "partial_only_phases")
    m1_tk = S("m1", "total_kappa")
    m1_sfr = S("m1", "steps_full_rot")
    m1_sp = S("m1", "steps_partial")
    m1_mk = max(r["m1"]["max_kappa"] for r in rows)
    m1_mp = max(r["m1"]["max_phase"] for r in rows)
    m1_mv = max(r["m1"]["max_v"] for r in rows)
    m1_wc = S("m1", "stop_wc")
    m1_st = S("m1", "stop_tie")
    m1_stm = S("m1", "stop_tie_mark")
    m1_miz = S("m1", "mark_in_z")
    m1_mc = S("m1", "mark_crossed")
    m1_bwr = S("m1", "build_wr")
    m1_swr = S("m1", "search_wr")
    m1_mwr = S("m1", "maint_wr")
    m1_twr = m1_bwr + m1_swr + m1_mwr
    m1_bsw = S("m1", "build_sw")
    m1_jsw = S("m1", "jump_sw")
    m1_msw = S("m1", "maint_sw")
    m1_tsw = m1_bsw + m1_jsw + m1_msw
    m1_rot = S("m1", "rotations")
    m1_push = S("m1", "pushdowns")
    m1_trot = S("m1", "tie_rot")
    m1_tmwr = S("m1", "tie_mwr")
    m1_tmsw = S("m1", "tie_msw")
    m1_prot = S("m1", "ph_rot")
    m1_pswr = S("m1", "ph_swr")
    m1_pmwr = S("m1", "ph_mwr")
    m1_pmsw = S("m1", "ph_msw")
    m1_rc = S("m1", "recipe_concat")
    m1_rr = S("m1", "recipe_repeat")
    m1_rec = m1_rc + m1_rr
    m1_ns = S("m1", "ns")

    v_ph = [sum(r["m1"]["v_hist_ph"][i] for r in rows) for i in range(10)]
    v_st = [sum(r["m1"]["v_hist_st"][i] for r in rows) for i in range(10)]

    m2_ph = S("m2", "phases")
    m2_frp = S("m2", "full_rot_phases")
    m2_sfr = S("m2", "steps_full_rot")
    m2_sp = S("m2", "steps_partial")
    m2_wc = S("m2", "stop_wc")
    m2_st = S("m2", "stop_tie")
    m2_stm = S("m2", "stop_tie_mark")
    m2_smb = S("m2", "stop_mark_before")
    m2_smf = S("m2", "stop_mark_front")
    m2_twr = S("m2", "build_wr") + S("m2", "search_wr") + S("m2", "maint_wr")
    m2_tsw = S("m2", "build_sw") + S("m2", "jump_sw") + S("m2", "maint_sw")
    m2_rec = S("m2", "recipe_concat") + S("m2", "recipe_repeat")
    m2_ns = S("m2", "ns")

    fl_bwr = S("flat", "build_wr")
    fl_swr = S("flat", "search_wr")
    fl_twr = fl_bwr + fl_swr
    fl_bsw = S("flat", "build_sw")
    fl_jsw = S("flat", "jump_sw")
    fl_msw = S("flat", "maint_sw")
    fl_tsw = fl_bsw + fl_jsw + fl_msw
    fl_rc = S("flat", "recipe_concat")
    fl_rr = S("flat", "recipe_repeat")
    fl_rec = fl_rc + fl_rr
    fl_ns = S("flat", "ns")

    # Ideal zero-rotation static-depth lower bound for updating ancestor sums on strict phases alone:
    # sum over blocks of phases * log2(d/2) (half-live mean size) vs strict steps.
    ideal_bin_path_updates = sum(r["m1"]["phases"] * math.log2(max(2, r["d"] / 2)) for r in rows)
    ideal_b16_path_updates = sum(r["m1"]["phases"] * math.log(max(2, r["d"] / 2), 16) for r in rows)

    print(f"=== {label} ({nb} blocks, n={n_tot:,}, runs={runs_tot:,}, d={d_tot:,}) ===")
    print(f"Elementary: steps={elem_steps:,} (strict={elem_strict:,} [{100*elem_strict/elem_steps:.2f}%], ties={elem_ties:,} [{100*elem_ties/elem_steps:.2f}%], closures={elem_clos:,})")
    print(f"  steps/run = {elem_steps/runs_tot:.4f}, strict/phase(M1) = {elem_strict/m1_ph:.4f}, events(phases+ties) = {m1_ph+elem_ties:,} ({100*(m1_ph+elem_ties)/elem_steps:.2f}% of steps)")
    print(f"M1 (Mark-Crossing Splay Phase Jump):")
    print(f"  phases={m1_ph:,}: full_rot(kappa>=1)={m1_frp:,} ({100*m1_frp/m1_ph:.3f}%), partial_only(kappa==0)={m1_pop:,} ({100*m1_pop/m1_ph:.3f}%)")
    print(f"  strict steps={elem_strict:,}: in full rotations(kappa*|Z|)={m1_sfr:,} ({100*m1_sfr/elem_strict:.3f}%), in partial V={m1_sp:,} ({100*m1_sp/elem_strict:.3f}%)")
    print(f"  total_kappa={m1_tk:,}, max_kappa={m1_mk:,}, max_phase_steps={m1_mp:,}, max_V_count={m1_mv:,}")
    print(f"  stops: winner_change={m1_wc:,} ({100*m1_wc/m1_ph:.2f}%), tie={m1_st:,} ({100*m1_st/m1_ph:.2f}%), of which tie_on_mark={m1_stm:,}")
    print(f"  mark_in_z_phases={m1_miz:,}, mark_crossed_rotations={m1_mc:,}")
    print(f"  M1 tie vs phase attribution:")
    print(f"    on ties  ({elem_ties:,}): rot={m1_trot:,} ({m1_trot/elem_ties:.2f}/tie), maint_wr={m1_tmwr:,} ({100*m1_tmwr/m1_mwr:.1f}%), maint_sw={m1_tmsw:,} ({100*m1_tmsw/m1_msw:.1f}%)")
    print(f"    on phases({m1_ph:,}): rot={m1_prot:,} ({m1_prot/m1_ph:.2f}/ph), search_wr={m1_pswr:,} ({m1_pswr/m1_ph:.2f}/ph vs elem {elem_strict/m1_ph:.2f}/ph), maint_wr={m1_pmwr:,} ({100*m1_pmwr/m1_mwr:.1f}%), maint_sw={m1_pmsw:,} ({100*m1_pmsw/m1_msw:.1f}%)")
    print(f"  Ideal zero-rotation ancestor-sum lower bound (phases only, ties=0):")
    print(f"    binary tree (log2(d/2) per phase): {ideal_bin_path_updates:,.0f} updates ({ideal_bin_path_updates/elem_strict:.2f}x strict cuts)")
    print(f"    B=16 tree   (log16(d/2) per phase): {ideal_b16_path_updates:,.0f} node touches ({ideal_b16_path_updates/elem_strict:.2f}x strict cuts; x16/2 elements copied on split/join = {8*ideal_b16_path_updates/elem_strict:.2f}x)")
    print(f"  Partial-rotation |V| distribution (M1):")
    for i, lbl in enumerate(BIN_LABELS):
        print(f"    {lbl:12s}: phases={v_ph[i]:9,} ({100*v_ph[i]/m1_ph:6.2f}%)  strict_steps={v_st[i]:10,} ({100*v_st[i]/elem_strict:6.2f}%)")
    ge16_ph = sum(v_ph[5:])
    ge16_st = sum(v_st[5:])
    ge32_ph = sum(v_ph[6:])
    ge32_st = sum(v_st[6:])
    print(f"    |V|>=16     : phases={ge16_ph:9,} ({100*ge16_ph/m1_ph:6.2f}%)  strict_steps={ge16_st:10,} ({100*ge16_st/elem_strict:6.2f}%)")
    print(f"    |V|>=32     : phases={ge32_ph:9,} ({100*ge32_ph/m1_ph:6.2f}%)  strict_steps={ge32_st:10,} ({100*ge32_st/elem_strict:6.2f}%)")
    print(f"M2 (Mark-Stopping Splay Phase Jump):")
    print(f"  phases={m2_ph:,} (delta vs M1: +{m2_ph-m1_ph:,}), full_rot={m2_frp:,}, steps_full_rot={m2_sfr:,} ({100*m2_sfr/elem_strict:.3f}%), steps_partial={m2_sp:,}")
    print(f"  stops: winner_change={m2_wc:,}, tie={m2_st:,} (tie_on_mark={m2_stm:,}), stop_mark_before={m2_smb:,}, stop_mark_at_front={m2_smf:,}")
    print(f"Width Reads (separate build / search / maintain / total):")
    print(f"  Elementary: build={elem_bwr:,}  search={elem_swr:,}  maint=0  TOTAL={elem_twr:,}  (1.000x)")
    print(f"  FlatBound : build={fl_bwr:,}  search={fl_swr:,}  maint=0  TOTAL={fl_twr:,}  ({fl_twr/elem_twr:.3f}x; search={fl_swr/elem_swr:.3f}x)")
    print(f"  M1 Splay  : build={m1_bwr:,}  search={m1_swr:,}  maint={m1_mwr:,}  TOTAL={m1_twr:,}  ({m1_twr/elem_twr:.3f}x; search={m1_swr/elem_swr:.3f}x)")
    print(f"  M2 Splay  : TOTAL={m2_twr:,}  ({m2_twr/elem_twr:.3f}x)")
    print(f"Slot / Node Writes (separate build / jump / maintain / total):")
    print(f"  Elementary: build={elem_bsw:,}  jump={elem_jsw:,}  maint=0  TOTAL={elem_tsw:,}  (1.000x)")
    print(f"  FlatBound : build={fl_bsw:,}  jump={fl_jsw:,}  maint={fl_msw:,}  TOTAL={fl_tsw:,}  ({fl_tsw/elem_tsw:.3f}x)")
    print(f"  M1 Splay  : build={m1_bsw:,}  jump={m1_jsw:,}  maint={m1_msw:,}  TOTAL={m1_tsw:,}  ({m1_tsw/elem_tsw:.3f}x)  [rot={m1_rot:,} ({m1_rot/(m1_ph+elem_ties):.2f}/event), push={m1_push:,}]")
    print(f"  M2 Splay  : TOTAL={m2_tsw:,}  ({m2_tsw/elem_tsw:.3f}x)")
    print(f"Output Recipe DAG Nodes:")
    print(f"  Elementary: total={elem_rec:,} (w16={elem_w16:,}, long={elem_long:,})")
    print(f"  FlatBound : total={fl_rec:,} (concat={fl_rc:,}, repeat={fl_rr:,})  ({fl_rec/elem_rec:.3f}x)")
    print(f"  M1 Splay  : total={m1_rec:,} (concat={m1_rc:,}, repeat={m1_rr:,})  ({m1_rec/elem_rec:.3f}x)")
    print(f"  M2 Splay  : total={m2_rec:,}  ({m2_rec/elem_rec:.3f}x)")
    print(f"Devbox Prototype Wall-Clock (NOT workstation i9):")
    print(f"  Elementary: {elem_ns/1e6:.1f} ms (1.00x) | FlatBound: {fl_ns/1e6:.1f} ms ({fl_ns/elem_ns:.2f}x) | M1 Splay: {m1_ns/1e6:.1f} ms ({m1_ns/elem_ns:.2f}x) | M2 Splay: {m2_ns/1e6:.1f} ms ({m2_ns/elem_ns:.2f}x)")
    print()


def main():
    rows = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines() if line.strip()]
    agg(rows, "ALL WIKIDATA BLOCKS")
    eager = [r for r in rows if r["eager_admitted"]]
    lazy = [r for r in rows if r["lazy_admitted"]]
    if eager:
        agg(eager, "EAGER-ADMITTED SUBSET")
    if lazy:
        agg(lazy, "LAZY-ADMITTED SUBSET")

    k_blocks = sum(1 for r in rows if r["m1"]["full_rot_phases"] > 0)
    print(f"Blocks with >=1 complete-rotation phase (kappa>=1): {k_blocks}/{len(rows)}")
    top_k = sorted(rows, key=lambda r: r["m1"]["steps_full_rot"], reverse=True)[:5]
    print("Top 5 blocks by full-rotation steps (kappa*|Z|):")
    for r in top_k:
        m1 = r["m1"]
        strict = r["elem"]["steps"] - r["elem"]["ties"]
        print(f"  blk {r['block']:3d}: n={r['n']:,} d={r['d']:,} strict={strict:,} phases={m1['phases']:,} full_rot_ph={m1['full_rot_phases']:,} steps_full_rot={m1['steps_full_rot']:,} ({100*m1['steps_full_rot']/strict:.2f}%) max_kappa={m1['max_kappa']:,} max_v={m1['max_v']:,}")


if __name__ == "__main__":
    main()
