#!/usr/bin/env python3
"""Checker witness 3 for synth/INV1/output-memory.md OM1 (`om-role-affine-pool`): the charged price, re-derived.

Checker's own code (it imports nothing from om_pool / om_cache / om_price; it READS their JSON outputs to
reproduce the inventor's arithmetic, and reads out/om1chk_cache.json when present). Build-free.

Sections (printed; JSON in scripts/out/om1chk_price.json):
  1. the inventor's ceiling / realistic / low and its four cost items, recomputed from its own outputs
  2. the credit base: direct-minus-stream route excess of mtf, pass1, induction, wiring and chase
     (research/cost-map/results/i9-prices.json, stage_counters_i9 default, v0.5.33, x4 medians), split into
     extra retired instructions at the stream route's CPI and a CPI-type remainder
  3. the bundle cells insitu-10 and insitu-8 (origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz,
     read with `git show`, sha256 checked): induced IMC traffic, user/kernel cycles, call time, switches,
     kernel cycles a fault, DRAM rate
  4. the checker's charged savings: master, #3940's head (3e28f5db, model-scaled as the inventor does), held-out;
     with an independent in-situ price of capacity traffic (L194, worker-resident-decode/i9/READBACK.md:71-86)
     and the first-touch DRAM-rate coupling band (synth/C/w-feed-w-composition.md C.3; shown, not credited)

Usage (repository root): python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/om1chk_price.py
"""
import hashlib
import io
import json
import os
import statistics
import subprocess
import tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, *[".."] * 6))
OUT = os.path.join(HERE, "out")
BAR = 10.58
OUT_X4, IN_X4, MIB = 838_800_784, 4 * 11_854_933, 2 ** 20
BLOB = "origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz"
SHA = "6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8"
res = {}


def say(*a):
    print(*a, flush=True)


# ------------------------------------------------------------------ 1. the inventor's arithmetic, recomputed
op = json.load(open(os.path.join(OUT, "om_price.json")))
pool = json.load(open(os.path.join(OUT, "om_pool.json")))
arm = op["arms"]["affine_4_0_24-late"]
rem = arm["removed_by_policy"]
fc = {p: rem[p] for p in ("LRU", "QLRU", "QLRU-A")}            # footprint-consistent policies
a = pool["policies"]["affine:4:0:24"]
s = pool["policies"]["shipped"]
extra_cross = (642 - a["own_finish_open"]) / 4       # x1 blocks: measured own finishes 642 (= 932 - 290), model OM1
items = {
    "hand-off": [extra_cross * u * 1e-3 for u in (0.3, 2.0, 6.0)],
    "extra Buffer first touch": [(a["late_bind_buffers"] - s["late_bind_buffers"]) * 285e3 / 4096 * 5308 / 4.9e9
                                 * 1e3 / 4] * 3,
    "take() role test": [0.0, 932 * 2 * 20e-6 / 4, 932 * 2 * 50e-6 / 4],
    "LateBuffer pop": [932 * x * 1e-6 / 4 for x in (60, 150, 400)],
}
cost = [sum(v[i] for v in items.values()) for i in range(3)]
POOL = 25.96
inv = dict(ceiling=POOL * max(fc.values()) - cost[0], realistic=POOL * 0.674 * rem["QLRU-A"] - cost[1],
           low=POOL * 0.5 * min(fc.values()) - cost[2], srrip_ceiling=POOL * rem["SRRIP"] - cost[0])
res["inventor_recomputed"] = dict(removed=rem, extra_cross_x1=extra_cross,
                                  cost_items={k: [round(x, 3) for x in v] for k, v in items.items()},
                                  cost=[round(x, 3) for x in cost], savings={k: round(v, 2) for k, v in inv.items()},
                                  inventor_stated=dict(ceiling=12.73, realistic=8.27, low=5.26, srrip=14.17))
say("1. inventor recomputed:", json.dumps(res["inventor_recomputed"]))

# ------------------------------------------------------------------ 2. credit base: instructions vs CPI
pr = json.load(open(os.path.join(REPO, "research/cost-map/results/i9-prices.json")))["stage_counters_i9"]["default"]
STAGES = ("mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk")
D, S1, T1 = pr["10t_direct"]["stages"], pr["10t_stream"]["stages"], pr["1t"]["stages"]
base = {}
for st in STAGES:
    d, s_ = D[st], S1[st]
    ex_ms = (d["ms_x4"]["median"] - s_["ms_x4"]["median"]) / 4
    cpi_s = s_["cycles_x4_med"] / s_["insns_x4_med"]
    ins_cyc = (d["insns_x4_med"] - s_["insns_x4_med"]) * cpi_s
    cpi_cyc = (d["cycles_x4_med"] - s_["cycles_x4_med"]) - ins_cyc
    ghz = d["ghz"]
    base[st] = dict(route_excess_ms_x1=round(ex_ms, 3),
                    extra_insns_pct=round(100 * (d["insns_x4_med"] / s_["insns_x4_med"] - 1), 2),
                    extra_insns_vs_1t_pct=round(100 * (d["insns_x4_med"] / T1[st]["insns_x4_med"] - 1), 2),
                    insn_part_ms_x1=round(ins_cyc / ghz / 1e6 / 4, 3), cpi_part_ms_x1=round(cpi_cyc / ghz / 1e6 / 4, 3),
                    ipc_stream=round(1 / cpi_s, 3), ipc_direct=round(d["insns_x4_med"] / d["cycles_x4_med"], 3))
tot = {k: round(sum(v[k] for v in base.values()), 2) for k in ("route_excess_ms_x1", "insn_part_ms_x1", "cpi_part_ms_x1")}
cpi_nowire = round(tot["cpi_part_ms_x1"] - base["wiring"]["cpi_part_ms_x1"], 2)
res["credit_base"] = dict(per_stage=base, total=tot, cpi_part_without_wiring_ms_x1=cpi_nowire,
                          threads=dict(direct_workers=10, stream=dict(workers=8, other=["Huffman scanner", "feeder"])))
say("2. credit base:", json.dumps(tot), "CPI without wiring", cpi_nowire)
for st, v in base.items():
    say("   ", st, json.dumps(v))

# ------------------------------------------------------------------ 3. bundle cells, 10 against 8 threads
raw = subprocess.run(["git", "-C", REPO, "show", BLOB], capture_output=True, check=True).stdout
assert hashlib.sha256(raw).hexdigest() == SHA, "bundle sha256 mismatch"
with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
    R = [json.loads(l) for l in tf.extractfile("run-20261223T164557Z/counts.jsonl").read().decode().splitlines()
         if l.strip()]
cells = {}
for d in R:
    c = d.get("cell")
    if not c:
        continue
    e = cells.setdefault(c, dict(rd=[], wr=[], pages=[], cu=[], ck=[], flt=[], call=[], ut=[], st=[], sw=[]))
    if d.get("phase") == "imc":
        e["rd"].append(d["counts"]["uncore_imc/data_reads/"] * MIB)
        e["wr"].append(d["counts"]["uncore_imc/data_writes/"] * MIB)
        if "map_pages" in d["result"]:
            e["pages"].append(d["result"]["map_pages"])
    if d.get("phase") == "count" and d.get("counts") and "cycles:k" in d["counts"]:
        e["cu"].append(d["counts"]["cycles:u"])
        e["ck"].append(d["counts"]["cycles:k"])
        e["flt"].append(d["counts"]["minor-faults"])
    if d.get("phase") == "time" and "call_us" in d["result"]:
        e["call"].append(d["result"]["call_us"] / 1e3)
        e["ut"].append(d["result"]["ut_us"] / 1e3)
        e["st"].append(d["result"]["st_us"] / 1e3)
        e["sw"].append(d["result"]["switches"])
med = lambda v: statistics.median(v) if v else None
micro = cells["micro-w10-shared-fresh-p4500"]
# B/B of a fresh 4 KiB page (median over reps of bytes / pages / 4096) plus the compressed input read twice
floor_r = med([r_ / p_ / 4096 for r_, p_ in zip(micro["rd"], micro["pages"])]) + 2 * IN_X4 / OUT_X4
floor_w = med([w_ / p_ / 4096 for w_, p_ in zip(micro["wr"], micro["pages"])])
cell = {}
for c in ("insitu-10", "insitu-8"):
    e = cells[c]
    r_, w_ = med(e["rd"]) / OUT_X4, med(e["wr"]) / OUT_X4
    call = med(e["call"])
    cell[c] = dict(read_B_per_B=round(r_, 3), write_B_per_B=round(w_, 3),
                   induced_read_KB_block=round((r_ - floor_r) * OUT_X4 / 932 / 1e3, 1),
                   induced_write_KB_block=round((w_ - floor_w) * OUT_X4 / 932 / 1e3, 1),
                   call_ms_x4=round(call, 1), user_ms_x4=round(med(e["ut"]), 1), sys_ms_x4=round(med(e["st"]), 1),
                   user_cycles_M_x4=round(med(e["cu"]) / 1e6, 1), kernel_cycles_M_x4=round(med(e["ck"]) / 1e6, 1),
                   faults=round(med(e["flt"])), kernel_cycles_a_fault=round(med(e["ck"]) / med(e["flt"])),
                   dram_GB_s=round((r_ + w_) * OUT_X4 / (call * 1e-3) / 1e9, 2), switches=med(e["sw"]),
                   cpu_busy_of_workers=round((med(e["ut"]) + med(e["st"])) / call /
                                             (10 if c == "insitu-10" else 8), 3))
res["bundle"] = dict(floor_read_B_per_B=round(floor_r, 3), floor_write_B_per_B=round(floor_w, 3), cells=cell)
say("3. bundle:", json.dumps(res["bundle"]))
c10, c8 = cell["insitu-10"], cell["insitu-8"]
induced_bb = (c10["read_B_per_B"] - floor_r) + (c10["write_B_per_B"] - floor_w)

# ------------------------------------------------------------------ 4. the checker's charged savings
best = max(fc.values())
real = rem["QLRU-A"]
low_rem = min(fc.values())
ident = None
p = os.path.join(OUT, "om1chk_cache.json")
if os.path.exists(p):
    ck = json.load(open(p))
    ident = {k: v.get("removed") for k, v in ck.get("identifiability", {}).items()}
# alternative calibration (schedule-independent residual): measured = model at kappa 1.0 + a constant; the inventor's
# own kappa-1.0 rows (out/om_cache-sweep-*.json shipped, out/om_cache-p3940.json OM1 arm at kappa 1.0)
sweep = {}
for pol in ("LRU", "QLRU", "QLRU-A"):
    shp = [r for r in json.load(open(os.path.join(OUT, f"om_cache-sweep-{pol}.json")))["results"]
           if r["arm"] == "shipped" and abs(r["kappa"] - 1.0) < 1e-9][0]
    om1 = [r for r in json.load(open(os.path.join(OUT, "om_cache-p3940.json")))["results"]
           if r["arm"] == "affine_4_0_24-late" and r["policy"] == pol and abs(r["kappa"] - 1.0) < 1e-9][0]
    xr = 1282.2 - shp["induced_read_KB_block"]
    xw = 1155.8 - shp["induced_write_KB_block"]
    f = 1 - (om1["induced_read_KB_block"] + xr + om1["induced_write_KB_block"] + xw) / (1282.2 + 1155.8)
    sweep[pol] = dict(residual_KB_block=[round(xr, 1), round(xw, 1)], removed=round(f, 4))
handoff_pess = (1.7, 4.3)                       # the inventor's own L263 transfer (output-memory.md s2.1)
cb, cbw = tot["cpi_part_ms_x1"], cpi_nowire
# L194 in-situ price of added capacity traffic (READBACK.md:71-74: res:2 2.42-2.61 vs res:0 1.76-1.84 B/B,
# res:0 0.6-2% faster; lent CPU 1,039 ms a call at ten workers, as synth/C/b-seed-sys-output-l3-evict--1--check.md
# s4.4 reads it). UNKNOWN by transfer.
d_bb = (2.42 - 1.84, 2.61 - 1.76)
c194 = (0.006 * 1039 / 4, 0.02 * 1039 / 4)
pl, ph = c194[0] / d_bb[1], c194[1] / d_bb[0]
pg_ = (pl * ph) ** 0.5
alt_low = min([v["removed"] for v in sweep.values()] + ([x for x in ident.values() if x is not None] if ident else []))
rm_bb = {k: induced_bb * v for k, v in dict(model=real, alt_low=alt_low).items()}
# per-line prices: cycles a removed line implied by each price (x1: 233 blocks; one B/B = OUT_X4/4 bytes)
lines_per_BB = OUT_X4 / 4 / 64
cyc_line = lambda ms_per_BB: ms_per_BB * 1e-3 * 4.9e9 / lines_per_BB
read_lines_removed = 1282.2e3 / 64 * 233 * real          # induced read lines a call x1 removed (model, QLRU-A)
per_line = dict(L194_cycles_a_line=[round(cyc_line(x), 1) for x in (pl, pg_, ph)],
                inventor_implied_cycles_a_line=dict(
                    ceiling=round(cyc_line((inv["ceiling"] + cost[0]) / (induced_bb * best)), 1),
                    realistic=round(cyc_line((inv["realistic"] + cost[1]) / (induced_bb * real)), 1)),
                distillate_3666_cycles_a_spilled_line=3.0,
                saving_at_3_cycles_a_read_line_ms_x1=round(read_lines_removed * 3.0 / 4.9e9 * 1e3 - cost[1], 2))
# first-touch DRAM-rate coupling (w-feed-w-composition.md C.3: 4,270 cycles a fault at 9.42 GB/s, 5,308 at 25.39;
# slope 65.0 below the operating point), at the shipped wall: shown, NOT credited (the record's own convention)
faults_x1 = c10["faults"] / 4
dgbs = rm_bb["model"] * OUT_X4 / (c10["call_ms_x4"] * 1e-3) / 1e9
slope8 = (c10["kernel_cycles_a_fault"] - c8["kernel_cycles_a_fault"]) / (c10["dram_GB_s"] - c8["dram_GB_s"])
band = dict(dram_rate_cut_GB_s=round(dgbs, 2),
            at_65_cycles_per_GBs_ms_x1=round(65.0 * dgbs * faults_x1 / 4.9e9 * 1e3, 2),
            insitu_10_vs_8_slope_cycles_per_GBs=round(slope8, 1),
            at_insitu_slope_ms_x1=round(slope8 * dgbs * faults_x1 / 4.9e9 * 1e3, 2),
            status="UNKNOWN causal transfer; insitu-8 also has 8 faulters, not 10; not credited")
sav = dict(
    ceiling=cb * best - cost[0],                                     # CPI-type base, attribution 1, best removal
    ceiling_srrip=cb * rem["SRRIP"] - cost[0],
    ceiling_inventor_base_and_wiring_excluded=cbw * best - cost[0],
    realistic_cpi_base_no_wiring=cbw * real - cost[1],               # the inventor's own central (no wiring) on CPI base
    realistic_L194=rm_bb["model"] * pg_ - cost[1],                   # the model's traffic cut at the in-situ price
    realistic_L194_alt_calibration=rm_bb["alt_low"] * pg_ - cost[1],
    low=rm_bb["alt_low"] * pl - cost[2] - handoff_pess[1],
    L194_high_at_model_removal=rm_bb["model"] * ph - cost[0],
)
# #3940's head: the inventor's own model-scaled pool there, times the CPI share of the route excess
p39 = {pol: dict(pool_cpi_ms_x1=round(v["pool_ms_x1"] * cb / POOL, 2),
                 removed=v["arms"]["affine_4_0_24-late"]["removed"],
                 ceiling=round(v["pool_ms_x1"] * cb / POOL * v["arms"]["affine_4_0_24-late"]["removed"] - cost[0], 2),
                 realistic_no_wiring=round(v["pool_ms_x1"] * cbw / POOL * v["arms"]["affine_4_0_24-late"]["removed"]
                                           - cost[1], 2))
       for pol, v in op["p3940"].items() if "affine_4_0_24-late" in v["arms"]}
# #3940 also removes Pass 1's route excess (w-feed-w-composition.md:275): its whole CPI part leaves the base
cb39 = cb - base["pass1"]["cpi_part_ms_x1"]
p39_nopass1 = {pol: dict(base_ms_x1=round(cb39 * v["pool_ms_x1"] / (POOL - base["pass1"]["route_excess_ms_x1"]) * 1.0, 2),
                         ceiling=round(cb39 * v["arms"]["affine_4_0_24-late"]["removed"] - cost[0], 2))
               for pol, v in op["p3940"].items() if "affine_4_0_24-late" in v["arms"]}
ho = {pol: {a_: dict(recovered_attr1_cpi_ms_x1=round(x["recovered_attr1_ms_x1"] * cb / POOL, 2), removed=x["removed"])
            for a_, x in v["arms"].items()} for pol, v in op["heldout"].items()}
ho_best = max(x["recovered_attr1_cpi_ms_x1"] for v in ho.values() for x in v.values())
res["checker"] = dict(cost_floor_real_high=[round(x, 3) for x in cost], handoff_pessimistic_L263=handoff_pess,
                      removal=dict(best_footprint_consistent=best, central_QLRU_A=real, low=low_rem, srrip=rem["SRRIP"],
                                   alt_calibration_residual=sweep, alt_calibration_capacity=ident),
                      L194_price_ms_x1_per_B_per_B=[round(pl, 2), round(pg_, 2), round(ph, 2)],
                      removed_B_per_B={k: round(v, 3) for k, v in rm_bb.items()},
                      induced_B_per_B_insitu10=round(induced_bb, 3),
                      savings_master={k: round(v, 2) for k, v in sav.items()},
                      p3940=p39, p3940_cpi_base_without_pass1=dict(cpi_base_ms_x1=round(cb39, 2), by_policy=p39_nopass1),
                      per_line=per_line, heldout=ho, heldout_best_attr1_cpi_ms_x1=ho_best,
                      first_touch_coupling_band=band, bar=BAR,
                      wall_at_0_385={k: round(v * 0.385, 2) for k, v in sav.items()})
say("4. checker:", json.dumps(res["checker"], indent=1))
with open(os.path.join(OUT, "om1chk_price.json"), "w") as f:
    json.dump(res, f, indent=1)
say("wrote", os.path.join(OUT, "om1chk_price.json"))
