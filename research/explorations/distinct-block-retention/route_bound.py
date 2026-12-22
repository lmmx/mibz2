#!/usr/bin/env python3
"""Upper bound of per-block route choice (Open vs Segmented) on each sample group, both priced
by the shared cost model: Open by plan.py's 10t_par_fused stage prices (results/pred-A-10t_par_fused.json
cand_ns per unit), Segmented by plan.py's non-Open formulas (predict_corpus) at 10 threads.
An oracle router (min per block) bounds any admission rule."""
import csv, json
from pathlib import Path
P = json.load(open(Path(__file__).resolve().parents[3] / "research/cost-map/results/i9-prices.json"))
sp = P["non_open_model"]["shared_prices"]
st = json.load(open("results/pred-A-10t_par_fused.json"))["stages"]
ns = {k: v["base_ns"] for k, v in st.items()}
clk = sp["clk_scale_10t_over_1t"]
thr = 10
max_tt = 4 * 900_000
ws = 1.0 + sp["l3_contend_slope_per_extra_worker"] * (thr - 1)
if thr * max_tt > sp["l3_capacity_bytes"]:
    ws *= sp["l3_spill_dram_factor"]
hop = sp["hop_l3_4m_ns_1t"] * ws
KAPPA = 0.104
def open_ns(r):
    g = lambda k: int(r[k])
    return (g("huff_syms") * ns["huffman_scan"] + g("records") * (ns["mtf_rle2"] + ns["pass1"])
            + g("strips") * ns["elim_construct"] + g("steps") * ns["elimination"] + g("bands") * ns["elim_seal"]
            + g("m") * (ns["wiring"] + ns["chase_or_walk"] + ns["spell_settle"]))
def seg_ns(r):
    g = lambda k: int(r[k])
    n, h, rc = g("n"), g("huff_syms"), g("records")
    pj = g("mtf_runs") / n
    fr_thin = g("m") / n
    p_huff = h * sp["huff_sym_ns_10t"]
    p_mtf = (h * sp["mtf_runs_bitmap_ns_per_huff_1t"] + g("mtf_runs") * sp["mtf_runs_steps_ns_per_run_1t"]) * clk
    p_inv = (rc * sp["runs_fill_ns_per_rec_1t"] + n * sp["runs_fill_ns_per_row_1t"]) * clk
    p_walk = n * (sp["seg_walk_seq_ns_per_row_1t"] * clk + fr_thin * sp["seg_walk_thin_ns_per_row_1t"] * clk + pj * hop * sp["seg_walk_mlp12_factor"])
    p_rle = n * sp["rle1_ns_per_n_1t"] * clk  # RLE1 fused into Open's settle; charged here (Segmented's own)
    return p_huff + p_mtf + p_inv + p_walk + p_rle
rows = list(csv.DictReader(open("results/blocks.tsv"), delimiter="\t"))
def group(r):
    s, f = r["sample"], r["file"]
    return "A" if s == "bench1019" else "D" if s == "prefix1214" else ("B" if int(f[1:3]) % 2 else "C")
print(f"hop {hop:.2f} ns (L3 4M x contention {ws:.2f}); Open stage ns: " + ", ".join(f"{k} {v:.3f}" for k, v in ns.items() if v))
print("group  blocks  Open_ms(cpu,x4-scaled)  Seg_ms  oracle_ms  Seg<Open blocks  saving_cpu  saving_wall(k=0.104)  as % of group wall")
OUT = 838765216.0
for G in "ABCD":
    rs = [r for r in rows if group(r) == G and r["route"].startswith("open") and int(r["n"]) >= 800_000]
    o = sum(int(r["out_bytes"]) for r in rs)
    sc = OUT / o
    O = sum(open_ns(r) for r in rs) * sc / 1e6
    Sg = sum(seg_ns(r) for r in rs) * sc / 1e6
    orc = sum(min(open_ns(r), seg_ns(r)) for r in rs) * sc / 1e6
    win = sum(seg_ns(r) < open_ns(r) for r in rs)
    wall = json.load(open(f"results/pred-{G}-10t_par_fused.json"))["predicted"]["wall_ms"]
    sv = (O - orc) * KAPPA
    print(f"{G}      {len(rs):5d}  {O:8.1f}  {Sg:8.1f}  {orc:8.1f}  {win:5d} ({win/len(rs):.0%})  {O-orc:7.1f}  {sv:6.2f} ms  {100*sv/wall:.1f}%")
# crossover in m/n
import statistics
rs = [r for r in rows if r["route"].startswith("open") and int(r["n"]) >= 800_000]
bins = {}
for r in rs:
    b = round(int(r["m"]) / int(r["n"]) * 50) / 50
    bins.setdefault(b, []).append(open_ns(r) / seg_ns(r))
print("\nOpen/Seg by m/n bin (all groups): " + "  ".join(f"{b:.2f}:{statistics.median(v):.2f}(n={len(v)})" for b, v in sorted(bins.items())))
