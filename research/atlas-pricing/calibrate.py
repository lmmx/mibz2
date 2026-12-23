#!/usr/bin/env python3
"""Step 2 calibration: express the current Open decoder as an atlas product (counts x prices)
and verify that the paper total reproduces measured physical i9 stage times (stage-counters-i9
1t and 10t_stream, plus distillate-i9 m3 per-block settled_walk across all 233 Open blocks).
"""
from __future__ import annotations

import csv
import io
import json
import math
import subprocess
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DIR = Path(__file__).resolve().parent
I9_PRICES_DOC = json.loads((ROOT / "research/cost-map/results/i9-prices.json").read_text())
PRICES = I9_PRICES_DOC["atlas_primitives"]


def load_block_costs():
    rows = []
    with (ROOT / "research/cost-map/results/block-costs.tsv").open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            if r["is_open"] == "1":
                rows.append({k: float(v) for k, v in r.items()})
    assert len(rows) == 233
    return rows


def load_footprint():
    by_blk = {}
    with (ROOT / "research/distillate/results/footprint-233.tsv").open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            if r["stage"] == "chase":
                by_blk[int(r["block"])] = {
                    "kib": float(r["KiB"]),
                    "miss32": float(r["miss@32KiB"]),
                    "miss256": float(r["miss@256KiB"]),
                    "p90": float(r["p90_reuse"]),
                }
    return by_blk


def load_i9_m3():
    raw = subprocess.check_output(
        ["git", "show", "origin/evidence:distillate-i9/run-20261218T105848Z.tar.gz"],
        cwd=ROOT,
    )
    out = {}
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        for name in ["default-w1", "default-w10"]:
            text = tf.extractfile(f"run-20261218T105848Z/m3/{name}.tsv").read().decode()
            d = {}
            for i, ln in enumerate(text.splitlines()):
                if i == 0 or not ln.strip():
                    continue
                parts = ln.split("\t")
                blk = int(parts[0])
                ns = sorted(int(x) for x in parts[2:])
                d[blk] = (ns[0] / 1000.0, ns[len(ns) // 2] / 1000.0)  # min_us, med_us
            out[name] = d
    return out


def corr(a, b):
    ma, mb = sum(a) / len(a), sum(b) / len(b)
    num = sum((x - ma) * (y - mb) for x, y in zip(a, b))
    da = math.sqrt(sum((x - ma) ** 2 for x in a))
    db = math.sqrt(sum((y - mb) ** 2 for y in b))
    return num / (da * db) if da > 0 and db > 0 else 0.0


def main():
    blocks = load_block_costs()
    fp = load_footprint()
    m3 = load_i9_m3()

    # Exact aggregate counts across 233 Open Wikidata blocks (1x Wikidata = 209.70 MB)
    def S(k):
        return sum(b[k] for b in blocks)

    n = S("n")
    m = S("m")
    huff_syms = S("huff_syms")
    mtf_runs = S("mtf_runs")
    strips = S("strips")
    # Pass 1 thin runs = mtf_runs - thick_continuation_records (from hot-loop-chain-pass1: 15,141,602 thin+thick = 14,386,587 thin + 755,015 thick)
    # Wait: mtf_runs = 16,320,934 includes 1,179,332 width-127 continuation records absorbed by take_thick
    thin_runs = 14_386_587.0
    steps = S("steps")
    puts = S("puts")
    put_bytes = S("put_bytes")
    bands = S("bands")
    bands_long = S("bands_long")
    long_spells = S("long_spells")
    rle1_runs = S("rle1_runs")

    # Compute L1-hit, L2-hit, and L3-hit hops across 233 blocks from footprint-233.tsv
    hops_l3 = sum(b["m"] * fp[int(b["block"])]["miss256"] for b in blocks)
    hops_l2 = sum(b["m"] * (fp[int(b["block"])]["miss32"] - fp[int(b["block"])]["miss256"]) for b in blocks)
    hops_l1 = m - hops_l2 - hops_l3
    print(f"233-block Open totals: n={n:,.0f}, m={m:,.0f} (L1={hops_l1/m:.1%}, L2={hops_l2/m:.1%}, L3={hops_l3/m:.1%})")
    print(f"  steps={steps:,.0f}, puts={puts:,.0f}, put_bytes={put_bytes:,.0f}, strips={strips:,.0f}, bands={bands:,.0f} (long={bands_long:,.0f}), long_spells={long_spells:,.0f}\n")

    # Measured i9 stage times loaded directly from merged cost-planner price table (#3759,
    # research/cost-map/results/i9-prices.json: 21-run median across core/td_l1a/td_l1b, divided by 4 for 1x Wikidata)
    cp_prices = json.loads((ROOT / "research/cost-map/results/i9-prices.json").read_text())
    sc_1t = cp_prices["stage_counters_i9"]["default"]["1t"]["stages"]
    sc_10t = cp_prices["stage_counters_i9"]["default"]["10t_stream"]["stages"]
    measured_1t = {
        k: sc_1t[k]["ms_x4"]["median"] / 4.0
        for k in ["huffman_scan", "mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk", "spelling", "rle1", "crc"]
    }
    measured_10t_stream = {
        k: sc_10t[k]["ms_x4"]["median"] / 4.0
        for k in ["huffman_scan", "mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk", "spell_settle"]
    }

    p = lambda name, mode="ns_1t": PRICES[name][mode]

    # Paper model (counts x prices), in ms (1e-6 * ns)
    def paper_stages(mode="ns_1t", fused_settle=False):
        s = {}
        s["huffman_scan"] = (huff_syms * p("huff_sym", mode)) / 1e6
        s["mtf_rle2"] = (mtf_runs * p("mtf_run", mode)) / 1e6
        s["pass1"] = (
            thin_runs * p("pass1_thin_run", mode)
            + strips * p("pass1_thick_strip", mode)
            + n * p("pass1_out_zero_byte", mode)
        ) / 1e6
        s["elim_construct"] = (strips * p("elim_construct_strip", mode)) / 1e6
        s["elimination"] = (
            steps * p("elim_step_l2_prod", mode)
            + puts * p("put_inline_le16", mode)
            + put_bytes * p("put_byte", mode)
        ) / 1e6
        s["elim_seal"] = (
            bands * p("elim_seal_band", mode)
            + bands_long * p("elim_seal_long_band", mode)
        ) / 1e6
        s["induction"] = s["elim_construct"] + s["elimination"] + s["elim_seal"]
        s["wiring"] = (m * p("wire_row", mode) + bands * p("wire_band", mode)) / 1e6
        s["chase_or_walk"] = (
            hops_l1 * p("rand_hop_mlp_open_l1", mode)
            + hops_l2 * p("rand_hop_mlp_open_l2", mode)
            + hops_l3 * p("rand_hop_mlp_open_l3", mode)
        ) / 1e6
        s["spelling"] = (
            m * p("word_copy_le16", mode)
            + long_spells * p("word_copy_long_exit", mode)
        ) / 1e6
        if fused_settle:
            s["spell_settle"] = s["spelling"] + (n * p("settle_l1_byte", mode)) / 1e6
        else:
            s["rle1"] = (n * p("rle1_unfused_byte", mode)) / 1e6
            s["crc"] = (n * p("crc_unfused_byte", mode)) / 1e6
        return s

    p1t = paper_stages("ns_1t", fused_settle=False)
    p10t = paper_stages("ns_10t", fused_settle=True)

    print("=== CALIBRATION 1: i9 1T DIRECT (233 Open blocks = 1x Wikidata) ===")
    print(f"{'Stage':18s} | {'Paper ms':>9s} | {'Meas ms':>9s} | {'Ratio':>7s} | {'Diff ms':>8s}")
    print("-" * 62)
    tot_p, tot_m = 0.0, 0.0
    atlas_p, atlas_m = 0.0, 0.0
    atlas_stages = {"pass1", "induction", "wiring", "chase_or_walk", "spelling"}
    for st in ["huffman_scan", "mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk", "spelling", "rle1", "crc"]:
        pm, mm = p1t[st], measured_1t[st]
        tot_p += pm
        tot_m += mm
        if st in atlas_stages:
            atlas_p += pm
            atlas_m += mm
        print(f"{st:18s} | {pm:9.2f} | {mm:9.2f} | {pm/mm:7.3f} | {pm-mm:+8.2f}")
    print("-" * 62)
    print(f"{'ATLAS SCOPE (C+E)':18s} | {atlas_p:9.2f} | {atlas_m:9.2f} | {atlas_p/atlas_m:7.3f} | {atlas_p-atlas_m:+8.2f}")
    print(f"{'TOTAL (9 stages)':18s} | {tot_p:9.2f} | {tot_m:9.2f} | {tot_p/tot_m:7.3f} | {tot_p-tot_m:+8.2f}")
    print(f"  Induction breakdown (1T paper): construct={p1t['elim_construct']:.2f} + elim={p1t['elimination']:.2f} (i9 kernel A=25.67) + seal={p1t['elim_seal']:.2f} = {p1t['induction']:.2f} ms")

    print("\n=== CALIBRATION 2: i9 10T STREAM (core-ms across workers, 1x Wikidata) ===")
    print(f"{'Stage':18s} | {'Paper ms':>9s} | {'Meas ms':>9s} | {'Ratio':>7s} | {'Diff ms':>8s}")
    print("-" * 62)
    tot_p10, tot_m10 = 0.0, 0.0
    for st in ["huffman_scan", "mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk", "spell_settle"]:
        pm, mm = p10t[st], measured_10t_stream[st]
        tot_p10 += pm
        tot_m10 += mm
        print(f"{st:18s} | {pm:9.2f} | {mm:9.2f} | {pm/mm:7.3f} | {pm-mm:+8.2f}")
    print("-" * 62)
    print(f"{'TOTAL (7 stages)':18s} | {tot_p10:9.2f} | {tot_m10:9.2f} | {tot_p10/tot_m10:7.3f} | {tot_p10-tot_m10:+8.2f}")

    # Calibration 3: Per-block settled_walk across all 233 Open blocks vs distillate-i9 m3 (1T and 10T)!
    print("\n=== CALIBRATION 3: PER-BLOCK SETTLED WALK (233 Open blocks vs i9 m3) ===")
    for label, mode, m3_key in [("i9 1T default", "ns_1t", "default-w1"), ("i9 10T default", "ns_10t", "default-w10")]:
        preds = []
        meas_min = []
        meas_med = []
        for b in blocks:
            blk = int(b["block"])
            f = fp[blk]
            bm = b["m"]
            l3_h = bm * f["miss256"]
            l2_h = bm * (f["miss32"] - f["miss256"])
            l1_h = bm - l2_h - l3_h
            chase_us = (
                l1_h * p("rand_hop_mlp_open_l1", mode)
                + l2_h * p("rand_hop_mlp_open_l2", mode)
                + l3_h * p("rand_hop_mlp_open_l3", mode)
            ) / 1000.0
            spell_us = (bm * p("word_copy_le16", mode) + b["long_spells"] * p("word_copy_long_exit", mode)) / 1000.0
            settle_us = (b["n"] * p("settle_l1_byte", mode) + b["rle1_runs"] * 30.0) / 1000.0
            preds.append(chase_us + spell_us + settle_us)
            meas_min.append(m3[m3_key][blk][0])
            meas_med.append(m3[m3_key][blk][1])
        r = corr(preds, meas_min)
        sum_p = sum(preds) / 1000.0
        sum_min = sum(meas_min) / 1000.0
        sum_med = sum(meas_med) / 1000.0
        rmse = math.sqrt(sum((x - y) ** 2 for x, y in zip(preds, meas_min)) / len(preds))
        rel_errs = [abs(x - y) / y for x, y in zip(preds, meas_min)]
        med_ape = sorted(rel_errs)[len(rel_errs) // 2] * 100.0
        print(f"  {label:16s}: paper={sum_p:6.2f} ms vs i9 min={sum_min:6.2f} ms (med={sum_med:6.2f} ms) | ratio={sum_p/sum_min:.3f} | r={r:.4f} (R2={r*r:.4f}) | RMSE={rmse:.1f} us | medAPE={med_ape:.2f}%")

    # Calibration 4: Held-out 116 blocks Open control vs physical i9 wavefront-column-runs!
    h116 = blocks[117:]
    def SH(k):
        return sum(b[k] for b in h116)
    hm = SH("m")
    h_l3 = sum(b["m"] * fp[int(b["block"])]["miss256"] for b in h116)
    h_l2 = sum(b["m"] * (fp[int(b["block"])]["miss32"] - fp[int(b["block"])]["miss256"]) for b in h116)
    h_l1 = hm - h_l2 - h_l3
    h_n = SH("n")
    h_steps = SH("steps")
    h_puts = SH("puts")
    h_put_bytes = SH("put_bytes")
    h_strips = SH("strips")
    h_bands = SH("bands")
    h_bands_long = SH("bands_long")
    h_long_spells = SH("long_spells")
    h_thin = thin_runs * (SH("mtf_runs") / mtf_runs)
    h_a6a = (h_thin * p("pass1_thin_run") + h_strips * p("pass1_thick_strip") + h_n * p("pass1_out_zero_byte")) / 1e6
    h_a6b = (
        h_strips * p("elim_construct_strip")
        + h_steps * p("elim_step_l2_prod")
        + h_puts * p("put_inline_le16")
        + h_put_bytes * p("put_byte")
        + h_bands * p("elim_seal_band")
        + h_bands_long * p("elim_seal_long_band")
    ) / 1e6
    h_wire = (hm * p("wire_row") + h_bands * p("wire_band")) / 1e6
    h_chase = (
        h_l1 * p("rand_hop_mlp_open_l1")
        + h_l2 * p("rand_hop_mlp_open_l2")
        + h_l3 * p("rand_hop_mlp_open_l3")
    ) / 1e6
    h_spell = (hm * p("word_copy_le16") + h_long_spells * p("word_copy_long_exit")) / 1e6
    print("\n=== CALIBRATION 4: HELD-OUT 116 BLOCKS vs i9 WAVEFRONT-RUNS CTRL_OPEN ===")
    print(f"  Current prod Open (paper 1T): C = {h_a6a:.2f} + {h_a6b:.2f} + {h_wire:.2f} = {h_a6a+h_a6b+h_wire:.2f} ms, E = {h_chase:.2f} + {h_spell:.2f} = {h_chase+h_spell:.2f} ms, C+E = {h_a6a+h_a6b+h_wire+h_chase+h_spell:.2f} ms")
    print(f"  Nov research ctrl_open_fwd_4lane (i9 meas): C = 58.81 ms (a6a=23.79, a6b=27.81, wire=7.18), E = 53.24 ms, C+E = 112.06 ms")
    print(f"  Gap explained: current prod Open is {112.06/(h_a6a+h_a6b+h_wire+h_chase+h_spell):.2f}x faster than the Nov research mirror (8-lane out_tail_tour + Slot8 AVX2 pass1 + Narrow flat elim)!")


if __name__ == "__main__":
    main()
