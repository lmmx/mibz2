#!/usr/bin/env python3
"""Witness 3 for synth/C/b-seed-sys-output-l3-evict.md: the charged price of EvictOutput and the bandwidth bound.

Inputs (all produced by the two witnesses beside this script, plus the x1 counts of synth/tools.py):
  out/l3evict_imc.json        in-situ IMC and PMU of the 0.5.35 direct x4 call (l3evict_imc.py)
  out/l3evict_sim.json        L3 occupancy model, LRU/SRRIP/BRRIP/DRRIP        (l3evict_sim.py)
  out/l3evict_sim-qlru.json   the same, Skylake-family QLRU policies            (l3evict_sim.py --policies ... --tag qlru)

Every number below is either MEASURED (read from the evidence bundle), PRICED (counts x a stated price) or
UNKNOWN (a stated assumption with its range); the class is printed with it. Nothing here is a wall time.

Usage (repository root):  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/l3evict_price.py
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.abspath(os.path.join(HERE, "..", "..")))
import tools as T  # noqa: E402  (synth/tools.py: x1 counts, stage ms, bar)

OUT = os.path.join(HERE, "out")
imc = json.load(open(os.path.join(OUT, "l3evict_imc.json")))
sims = []
for name in ("l3evict_sim.json", "l3evict_sim-qlru.json"):
    p = os.path.join(OUT, name)
    if os.path.exists(p):
        sims += json.load(open(p))["results"]

OUT_X4 = 838_800_784
n = T.N["n"]
lines = -(-n // 64)                       # output lines x1 (block-boundary partial lines add <= 233)
tiles_lo, tiles_hi = -(-n // 32768), -(-n // 32768) + 233
pages = -(-n // 4096)                     # 4 KiB destination pages x1, each one demand-zero fault
tape_pages = -(-2 * T.N["m"] // 512)      # Program tape pages x1 (u16 codes, 512 B a page)
blocks = 233
MEAS_R, MEAS_W = imc["induced"]["read_KB_per_block"], imc["induced"]["write_KB_per_block"]
HWM_KB = 1.492 * 1.048576 * 1000          # Scratch high-water mark 1.492 MiB (frontier/deltas/2026-11-26-worker-l3-footprint.md)
LIVE_KB = (0.845 * 1.048576 * 1000, 0.897 * 1.048576 * 1000)

res = {"counts_x1": dict(lines=lines, tiles=[tiles_lo, tiles_hi], pages=pages, tape_pages=tape_pages, blocks=blocks)}

# ---- 1. calibrate each policy's per-worker scratch W to the measured induced traffic, read the flush arm there
def interp(xs, ys, x):
    for (x0, y0), (x1, y1) in zip(zip(xs, ys), zip(xs[1:], ys[1:])):
        if (y0 - x) * (y1 - x) <= 0 and y0 != y1:
            return x0 + (x - y0) * (x1 - x0) / (y1 - y0)
    return None


def at(xs, ys, x):
    for (x0, y0), (x1, y1) in zip(zip(xs, ys), zip(xs[1:], ys[1:])):
        if x0 <= x <= x1:
            return y0 + (x - x0) * (y1 - y0) / (x1 - x0)
    return None


cal = {}
for pol in sorted({r["policy"] for r in sims}):
    rows = sorted((r for r in sims if r["policy"] == pol), key=lambda r: r["W_KB"])
    Ws = [r["W_KB"] for r in rows]
    shipped_r = [r["shipped"]["induced_read_KB_block"] for r in rows]
    shipped_w = [r["shipped"]["induced_write_KB_block"] for r in rows]
    ev_r = [r["evict"]["induced_read_KB_block"] for r in rows]
    ev_w = [r["evict"]["induced_write_KB_block"] for r in rows]
    W = interp(Ws, shipped_r, MEAS_R)
    if W is None:
        cal[pol] = dict(W_KB=None, note=f"shipped induced read never reaches {MEAS_R} KB/block for W <= {Ws[-1]} KB")
        continue
    sr, sw, er, ew = (at(Ws, v, W) for v in (shipped_r, shipped_w, ev_r, ev_w))
    cal[pol] = dict(W_KB=round(W), consistent_with_footprint=W <= HWM_KB,
                    shipped_KB_block=[round(sr), round(sw)], evict_KB_block=[round(er), round(ew)],
                    removed_fraction=round(1 - (er + ew) / (sr + sw), 3))
res["calibration"] = dict(measured_induced_KB_block=[MEAS_R, MEAS_W], scratch_HWM_KB=round(HWM_KB),
                          live_set_KB=[round(x) for x in LIVE_KB], policies=cal)

# ---- 2. traffic after EvictOutput (bytes per output byte)
bpb = imc["bound"]["B_per_B"]
floor = imc["floor"]["floor_total_B_per_B"]
induced = imc["induced"]["total_B_per_B"]
TAIL = 20.97e6 / OUT_X4                    # the output still in L3 at return is written back inside the call
LENT_RESIDUAL = 1.105 - 0.113              # L194 lent arm: traffic with no output in L3, less the input (older pin)
f_hi = cal.get("QLRU", {}).get("removed_fraction") or 0.87       # dedicated-set policy everywhere
f_q = cal.get("QLRU-A", {}).get("removed_fraction") or 0.835     # documented structure: dedicated + adaptive followers
traffic = dict(
    shipped=bpb,
    optimistic=round(floor + induced * (1 - f_hi) + TAIL, 3),                      # all induced is destination-caused
    realistic=round(floor + LENT_RESIDUAL + (induced - LENT_RESIDUAL) * (1 - f_q) + TAIL, 3),  # L194 split
)
traffic["min_wall_ms_at_ceiling"] = {k: round(v * OUT_X4 / 33.9e9 * 1e3, 1) for k, v in traffic.items()
                                     if isinstance(v, float)}
res["traffic_after_evict_B_per_B"] = traffic

# ---- 3. charged cost of EvictOutput, x1 CPU ms
items = [
    # (what, floor ms, realistic ms, pessimistic ms, class)
    ("CLFLUSHOPT per finished output line (0.2 / 1.0 / 3.0 ns)", lines * 0.2e-6, lines * 1.0e-6, lines * 3.0e-6, "UNKNOWN"),
    ("pacing test per spelled tape page (1 ns, predictable)", tape_pages * 1e-6, tape_pages * 1e-6, tape_pages * 1e-6, "PRICED"),
    ("tile-end branch, one mispredict per tile (3.65 ns)", tiles_hi * 3.65e-6, tiles_hi * 3.65e-6, tiles_hi * 3.65e-6, "PRICED"),
    ("demand-zero fault orders outstanding flushes (0 / 10 / 50 ns a fault)", 0.0, pages * 10e-6, pages * 50e-6, "UNKNOWN"),
    ("Finish's lock waits for the block's last flushes (100 ns a block)", blocks * 1e-4, blocks * 1e-4, blocks * 1e-4, "PRICED"),
    ("feature test once a call (cached)", 0.0, 0.0, 0.0, "PRICED"),
]
cost = {k: round(sum(it[i] for it in items), 2) for k, i in (("floor", 1), ("realistic", 2), ("pessimistic", 3))}
res["cost_items_ms_x1"] = [dict(what=w, floor=round(a, 3), realistic=round(b, 3), pessimistic=round(c, 3), cls=k)
                           for w, a, b, c, k in items]
res["cost_ms_x1"] = cost

# ---- 4. recovered construction time, x1 CPU ms
# route excess: direct minus stream stage counters (cost-map results/i9-prices.json, 0.5.33, ms x4) for the stages
# whose scratch the output displaces: mtf, pass1, induction, wiring, chase (huffman is -2.36: no excess)
EXCESS_X4 = dict(mtf=130.15 - 122.78, pass1=138.14 - 122.29, induction=213.00 - 189.04,
                 wiring=81.92 - 48.09, chase=170.57 - 147.74)
excess = sum(EXCESS_X4.values()) / 4
excess_no_wiring = (sum(EXCESS_X4.values()) - EXCESS_X4["wiring"]) / 4
f_srrip = cal.get("SRRIP", {}).get("removed_fraction") or 0.69
recovered = dict(
    route_excess_x1=round(excess, 2), route_excess_without_wiring_x1=round(excess_no_wiring, 2),
    ceiling=round(excess * 1.0, 2),                                   # all excess is displaced scratch, all removed
    realistic=round(excess_no_wiring / excess * f_q * excess, 2),     # attribution 0.67 (wiring is a route confound)
    low=round(0.5 * f_srrip * excess, 2),                             # attribution 0.5, SRRIP-like removal
)
res["recovered_ms_x1"] = recovered
res["saving_ms_x1"] = dict(
    ceiling=round(recovered["ceiling"] - cost["floor"], 2),
    realistic=round(recovered["realistic"] - cost["realistic"], 2),
    low=round(recovered["low"] - cost["pessimistic"], 2),
    high=round(f_hi * excess - cost["floor"], 2),
    fractions=dict(high_QLRU=f_hi, central_QLRU_A=f_q, low_SRRIP=f_srrip,
                   attribution=dict(ceiling=1.0, central=round(excess_no_wiring / excess, 3), low=0.5)),
    bar=T.BAR_MS,
)

# ---- 5. the bandwidth bound (C2)
b = imc["bound"]
res["bound"] = dict(
    shipped_B_per_B=b["B_per_B"], shipped_GBs=b["GBs"], share_of_ceiling=b["share_of_ceiling"],
    min_wall_ms=b["min_wall_ms_at_this_traffic"], max_GBs=b["max_output_GBs_at_this_traffic"],
    need_B_per_B_at_10GBs=b["affordable_B_per_B_at_10GBs"], need_B_per_B_at_10GBs_85pct=b["affordable_B_per_B_at_10GBs_85pct"],
    cut_needed_B_per_B=round(b["B_per_B"] - b["affordable_B_per_B_at_10GBs"], 3),
    cut_needed_85pct=round(b["B_per_B"] - b["affordable_B_per_B_at_10GBs_85pct"], 3),
    rate_needed_for_10GBs_at_shipped_traffic_GBs=round(b["B_per_B"] * 10.0, 1),
    floor_B_per_B=floor, induced_B_per_B=induced,
)
with open(os.path.join(OUT, "l3evict_price.json"), "w") as f:
    json.dump(res, f, indent=1)
print(json.dumps(res, indent=1))
