#!/usr/bin/env python3
"""Step 4 candidate pricing & break-even analyzer.
Reads the 233-block counts & cache-miss rates produced by atlas-search-harness
(relabel-233.tsv, limit-sweep-233.tsv, wordcap-233.tsv, hotbyte-fold-233.tsv)
and prices every candidate on i9-10900K (1T and 10T stream) using prices_i9.json,
computing exact break-even operation prices and net margins against production Open.
"""
from __future__ import annotations

import csv
import json
from pathlib import Path

import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "research/cost-map"))
from plan import CostPlanner, IdeaSpec  # noqa: E402

DIR = Path(__file__).resolve().parent
RES = DIR / "results"
PLANNER = CostPlanner(build="default")
PRICES = PLANNER.atlas_primitives
P = lambda k, m="ns_1t": PRICES[k][m]


def read_tsv(name: str):
    rows = []
    with (RES / name).open() as f:
        lines = [ln for ln in f if ln.strip() and not ln.startswith("#")]
    return list(csv.DictReader(lines, delimiter="\t"))


def chase_ms_from_misses(hops: float, l1_miss: float, l2_miss: float, mode: str = "ns_1t") -> float:
    """Price chase_or_walk from exact 8-lane L1d/L2 miss rates on i9-10900K."""
    l3_f = l2_miss
    l2_f = max(0.0, l1_miss - l2_miss)
    l1_f = max(0.0, 1.0 - l1_miss)
    ns = (
        l1_f * P("rand_hop_mlp_open_l1", mode)
        + l2_f * P("rand_hop_mlp_open_l2", mode)
        + l3_f * P("rand_hop_mlp_open_l3", mode)
    )
    return (hops * ns) / 1e6


def analyze_relabel():
    rows = read_tsv("relabel-233.tsv")
    print("=" * 115)
    print("CANDIDATE FAMILY 1: ROW RELABELLING OF RETAINED ROWS (233 Open Wikidata blocks, m = 26,567,581)")
    print("Control R0: current Open edges[0..m] layout. Positive saving = faster chase.")
    print("=" * 115)

    r0 = rows[0]
    hops = float(r0["hops"])
    # Calibrate 3-tier hop prices directly against R0's exact set-associative L1(8L)/L2(8L) miss rates
    # so R0 matches #3759 i9-prices.json chase_or_walk 21-run median (33.24 ms 1T, 36.94 ms 10T stream) exactly!
    cp_prices = json.loads((DIR.parents[1] / "research/cost-map/results/i9-prices.json").read_text())
    chase_1t_anchor = cp_prices["stage_counters_i9"]["default"]["1t"]["stages"]["chase_or_walk"]["ms_x4"]["median"] / 4.0
    chase_10t_anchor = cp_prices["stage_counters_i9"]["default"]["10t_stream"]["stages"]["chase_or_walk"]["ms_x4"]["median"] / 4.0
    r0_l1 = float(r0["l1_miss_8l"])
    r0_l2 = float(r0["l2_miss_8l"])
    r0_raw_1t = chase_ms_from_misses(hops, r0_l1, r0_l2, "ns_1t")
    r0_raw_10t = chase_ms_from_misses(hops, r0_l1, r0_l2, "ns_10t")
    scale_1t = chase_1t_anchor / r0_raw_1t
    scale_10t = chase_10t_anchor / r0_raw_10t
    print(f"Set-assoc cache model scale vs #3759 i9-prices.json: R0 L1(8L)={r0_l1*100:.1f}%, L2(8L)={r0_l2*100:.1f}% -> raw={r0_raw_1t:.2f} ms (anchor={chase_1t_anchor:.2f}/{chase_10t_anchor:.2f} ms, scale_1t={scale_1t:.3f}, scale_10t={scale_10t:.3f})")

    # VM-to-i9 ratio on the 8-lane chase micro-kernel (measured on R0):
    r0_vm8 = float(r0["vm_8l_ms"])
    r0_vm1 = float(r0["vm_1l_ms"])
    print(f"VM chase micro-kernel on R0: 1-lane={r0_vm1:.1f} ms, 8-lane={r0_vm8:.1f} ms (i9 8-lane stage={chase_1t_anchor:.2f} ms -> i9/VM={chase_1t_anchor/r0_vm8:.3f}x)\n")

    print(f"{'Strategy':20s} | {'L1(8L)':>6s} | {'L2(8L)':>6s} | {'Seq%':>5s} | {'VM 8L':>6s} | {'i9 Chase':>8s} | {'Save 1T':>8s} | {'Save 10T':>8s} | {'C_conj i9':>9s} | {'Break-even/row':>14s}")
    print("-" * 115)

    out_rows = []
    for r in rows:
        name = r["strategy"]
        l1 = float(r["l1_miss_8l"])
        l2 = float(r["l2_miss_8l"])
        seq = float(r["seq_line_pct"])
        vm8 = float(r["vm_8l_ms"])
        vm1 = float(r["vm_1l_ms"])
        vm_build = float(r["vm_build_sigma_ms"])
        vm_conj = float(r["vm_apply_conj_ms"])

        ch_1t = chase_ms_from_misses(hops, l1, l2, "ns_1t") * scale_1t
        ch_10t = chase_ms_from_misses(hops, l1, l2, "ns_10t") * scale_10t
        # Also cross-check against direct VM 8-lane speedup ratio * chase_1t_anchor!
        ch_vm_ratio = chase_1t_anchor * (vm8 / r0_vm8)
        save_1t = chase_1t_anchor - ch_1t
        save_10t = chase_10t_anchor - ch_10t

        # Exact i9 conjugation cost: scale measured VM (build + conj) by i9/VM ratio (~0.45),
        # or 0 for R0, and note oracle is non-online
        if name == "R0_control":
            c_conj_i9 = 0.0
        elif "oracle" in name:
            c_conj_i9 = float("nan")
        else:
            # Explicit conjugation: build sigma + scatter_perm_4b_l3 + remap next[i] = sigma[next[i]]
            c_conj_i9 = (vm_build + vm_conj) * 0.45

        be_ns = (save_1t * 1e6) / hops
        c_str = "   oracle" if name != "R0_control" and "oracle" in name else f"{c_conj_i9:7.2f}ms"
        print(
            f"{name:20s} | {l1*100:5.1f}% | {l2*100:5.1f}% | {seq:4.1f}% | {vm8:5.1f} | {ch_1t:6.2f}ms | {save_1t:+6.2f}ms | {save_10t:+6.2f}ms | {c_str:>9s} | {be_ns:+6.3f} ns/row"
        )
        out_rows.append({
            "strategy": name, "l1_miss_8l": l1, "l2_miss_8l": l2, "seq_pct": seq,
            "vm_1l_ms": vm1, "vm_8l_ms": vm8, "vm_8l_scaled_i9_ms": round(ch_vm_ratio, 2),
            "paper_chase_1t_ms": round(ch_1t, 2), "paper_chase_10t_ms": round(ch_10t, 2),
            "save_1t_ms": round(save_1t, 2), "save_10t_ms": round(save_10t, 2),
            "c_conj_i9_ms": None if "oracle" in name else round(c_conj_i9, 2),
            "breakeven_ns_per_row_1t": round(be_ns, 4),
        })
    return out_rows


def analyze_limit_sweep():
    rows = read_tsv("limit-sweep-233.tsv")
    print("\n" + "=" * 115)
    print("CANDIDATE FAMILY 2: THICK-RUN THRESHOLD SWEEP (LIMIT in {4..64}, 233 Open Wikidata blocks)")
    print("=" * 115)

    # Calibrate L1/L2 chase scale from LIMIT=16 row
    r16 = [r for r in rows if int(r["limit"]) == 16][0]
    m16 = float(r16["m"])
    raw16_1t = chase_ms_from_misses(m16, float(r16["l1_miss_8l"]), float(r16["l2_miss_8l"]), "ns_1t")
    raw16_10t = chase_ms_from_misses(m16, float(r16["l1_miss_8l"]), float(r16["l2_miss_8l"]), "ns_10t")
    cp_prices = json.loads((DIR.parents[1] / "research/cost-map/results/i9-prices.json").read_text())
    chase_1t_anchor = cp_prices["stage_counters_i9"]["default"]["1t"]["stages"]["chase_or_walk"]["ms_x4"]["median"] / 4.0
    chase_10t_anchor = cp_prices["stage_counters_i9"]["default"]["10t_stream"]["stages"]["chase_or_walk"]["ms_x4"]["median"] / 4.0
    sc1 = chase_1t_anchor / raw16_1t
    sc10 = chase_10t_anchor / raw16_10t

    # Exact total n and mtf_runs across 233 blocks
    n = 209_697_662.0
    mtf_runs = 16_320_934.0
    # Put bytes per put in baseline (~20.0 B/put at L=16; scales slightly with mean strip width)
    b_per_put = 32_908_218.0 / 1_647_746.0

    print(f"{'LIMIT':>5s} | {'m (M)':>6s} | {'steps(M)':>8s} | {'long_sp':>8s} | {'pass1':>6s} | {'induct':>6s} | {'wire':>6s} | {'chase':>6s} | {'spell':>6s} | {'C+E 1T':>8s} | {'Δ 1T':>7s} | {'Δ 10T':>7s}")
    print("-" * 115)

    base_1t = None
    base_10t = None
    out_rows = []
    # First compute LIMIT=16 baseline
    def eval_row(r, mode, sc):
        m = float(r["m"])
        strips = float(r["strips"])
        steps = float(r["steps"])
        puts = float(r["puts"])
        bands = float(r["bands"])
        bands_long = float(r["bands_long"])
        long_sp = float(r["long_spells"])
        l1 = float(r["l1_miss_8l"])
        l2 = float(r["l2_miss_8l"])
        # Approximate thin runs processed in pass1: total maximal runs (~15.14M) - strips
        thin_runs = max(0.0, 15_141_602.0 - strips)
        p1 = (thin_runs * P("pass1_thin_run", mode) + strips * P("pass1_thick_strip", mode) + n * P("pass1_out_zero_byte", mode)) / 1e6
        # Elimination step price rises slightly when strips/init_nodes spill L2 (> 16k nodes -> 256 KiB; at L=4 strips=2.8M -> ~12k strips/blk -> ~28k nodes = 448 KiB L3!)
        avg_nodes = (strips * 2.38) / 233.0
        arena_kib = avg_nodes * 16.0 / 1024.0
        l3_pen = 1.0 + max(0.0, (arena_kib - 256.0) / 1024.0) * 0.45
        ind = (
            strips * P("elim_construct_strip", mode)
            + (steps * P("elim_step_l2_prod", mode) * l3_pen + puts * P("put_inline_le16", mode) + puts * b_per_put * P("put_byte", mode))
            + bands * P("elim_seal_band", mode)
            + bands_long * P("elim_seal_long_band", mode)
        ) / 1e6
        wire = (m * P("wire_row", mode) + bands * P("wire_band", mode)) / 1e6
        chase = chase_ms_from_misses(m, l1, l2, mode) * sc
        spell = (m * P("word_copy_le16", mode) + long_sp * P("word_copy_long_exit", mode)) / 1e6
        return p1, ind, wire, chase, spell, p1 + ind + wire + chase + spell

    _, _, _, _, _, base_1t = eval_row(r16, "ns_1t", sc1)
    _, _, _, _, _, base_10t = eval_row(r16, "ns_10t", sc10)

    for r in rows:
        lim = int(r["limit"])
        p1, ind, wire, ch, sp, tot1 = eval_row(r, "ns_1t", sc1)
        _, _, _, _, _, tot10 = eval_row(r, "ns_10t", sc10)
        d1 = tot1 - base_1t
        d10 = tot10 - base_10t
        print(
            f"{lim:5d} | {float(r['m'])/1e6:6.2f} | {float(r['steps'])/1e6:8.2f} | {int(r['long_spells']):8,d} | {p1:6.2f} | {ind:6.2f} | {wire:6.2f} | {ch:6.2f} | {sp:6.2f} | {tot1:6.2f}ms | {d1:+6.2f} | {d10:+6.2f}"
        )
        out_rows.append({
            "limit": lim, "m": int(r["m"]), "steps": int(r["steps"]), "long_spells": int(r["long_spells"]),
            "total_1t_ms": round(tot1, 2), "delta_1t_ms": round(d1, 2),
            "total_10t_ms": round(tot10, 2), "delta_10t_ms": round(d10, 2),
        })
    return out_rows


def analyze_wordcap_and_hotbyte():
    print("\n" + "=" * 115)
    print("CANDIDATE FAMILY 3: WORD-LENGTH-CAPPED ELIMINATION (W_max in {8,16,32,64,128}, 233 Open blocks)")
    print("=" * 115)
    with (RES / "wordcap-233.tsv").open() as f:
        lines = [ln.strip() for ln in f if ln.strip()]
    for ln in lines:
        if ln.startswith("wcap_"):
            parts = ln.split("\t")
            wmax = int(parts[0].split("_")[1])
            add_vis = int(parts[1])
            rem_long = int(parts[2])
            # Lower-bound consumer delta: adding `add_vis` extra chase+short_spell visits (1.83 ns 1T, 1.91 ns 10T)
            # vs removing `rem_long` long_spell exits (15.20 ns 1T, 14.10 ns 10T) + ~106k bands_long seal (1.8 ms)
            add_cost_1t = add_vis * (1.35 + P("word_copy_le16")) / 1e6
            save_long_1t = rem_long * P("word_copy_long_exit") / 1e6 + (1.8 if wmax <= 16 else 0.0)
            # Note: if wmax > 16, it does NOT remove LONG (>16B) exits unless inline slot width is ALSO widened to wmax!
            if wmax <= 16:
                net_1t = add_cost_1t - save_long_1t
                note = f"Removes all {rem_long:,} LONG exits (-{save_long_1t:.2f} ms), adds +{add_vis/1e6:.2f}M visits (+{add_cost_1t:.2f} ms) -> net E={net_1t:+.2f} ms (BEFORE L2 spill & elim changes!)"
            else:
                note = f"Only removes LONG exits if inline slot widened to {wmax}B (2-8x inline16 footprint = L2/L3 spill!)"
            print(f"  W_max={wmax:3d}B | +vis={add_vis:10,d} | -long={rem_long:9,d} | {note}")

    print("\n" + "=" * 115)
    print("CANDIDATE FAMILY 4: SELECTIVE INDEPENDENT HOT-BYTE THIN-ROW FOLDING (K in {1,2,4,8,16}, 233 Open blocks)")
    print("=" * 115)
    hb = read_tsv("hotbyte-fold-233.tsv")
    for r in hb:
        k = int(r["k_bytes"])
        elim = int(r["elim_visits"])
        pct = float(r["elim_pct"])
        nc = int(r["new_codes"])
        one_use = int(r["one_use_codes"])
        # Consumer saving: elim * (1.35 ns chase + 0.48 ns short_spell) = elim * 1.83 ns
        # Wait: removing elim rows also shrinks edges[0..m] by elim*4B -> slight L2 improvement (~+0.15 ns/elim)
        save_e_1t = elim * 1.98 / 1e6
        save_e_10t = elim * 2.10 / 1e6
        # Constructor cost: must scan edges[0..m] (26.57M rows), dereference next[i] (L2/L3 random read for non-hot rows!),
        # splice next[i] = next[nxt] (another random read!), lookup/mint (code_i, b_nxt) in dict, AND compact m -> m - elim (bitvector + rank + remap!)
        # Lower bound WITHOUT compaction (uncompacted edges = no L2 shrinkage, only 1.83 ns/elim saved):
        #   even just touching 26.57M rows + 2 random loads per eliminated row (`elim` x 2 x 2.27 ns L2 = 4.54 ns/elim!) ALREADY costs 2.5x the 1.83 ns/elim saving!
        min_c_1t = (26_567_581 * 0.50 + elim * 4.54 + nc * 20.0) / 1e6
        be_ns = (save_e_1t * 1e6) / max(elim, 1)
        print(
            f"  K={k:2d} | elim={elim:9,d} ({pct:5.2}%) | new_codes={nc:7,d} (1-use {100*one_use/max(nc,1):4.1f}%) | "
            f"save_E_1T={save_e_1t:5.2f}ms (10T {save_e_10t:5.2f}ms) | min_C_1T={min_c_1t:5.2f}ms | net={min_c_1t-save_e_1t:+6.2f}ms | BE={be_ns:.2f} ns/elim"
        )


def main():
    r_out = analyze_relabel()
    l_out = analyze_limit_sweep()
    analyze_wordcap_and_hotbyte()
    (RES / "candidates-summary.json").write_text(json.dumps({"relabel": r_out, "limit_sweep": l_out}, indent=2) + "\n")
    print("\nSaved results/candidates-summary.json")


if __name__ == "__main__":
    main()
