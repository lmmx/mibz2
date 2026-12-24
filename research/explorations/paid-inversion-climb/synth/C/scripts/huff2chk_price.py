#!/usr/bin/env python3
"""huff2chk_price.py: charged ledger of C-huff-2 (SparseStarts) from the atlas and this check's outputs.

Reproduces the inventor's arithmetic (huffman.md section 3, C-huff-2), then charges what it left out, on x4
(x1 ms = x4 CPU ms / 4; a wall stall at ten workers is 10/4 x1 ms) and on the held-out corpus (as a share of
its call and as an x1-equivalent = share x 352.677). Inputs: tools.atlas() (vocab/prices.md), T.STAGE_MS,
out/huff2chk_chain_{x1,heldout}.json, out/huff2chk_sched.json. Old route counters are quoted from
map/prices.md:48,79 (origin/evidence:stage-counters-i9/run-20261219T092751Z report.md:28,54).

    python3 huff2chk_price.py            -> out/huff2chk_price.json
"""
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE / "out"
sys.path.insert(0, str(HERE.parents[1]))
import tools as T  # noqa: E402

A = T.atlas()
DRAM = A["seq_read_dram_byte"]["ns_10t"]           # 0.3035 CPU ns a byte at ten threads (32.95 GB/s)
BAR, TOTAL = T.BAR_MS, T.TOTAL_MS
X1_BYTES = json.loads((OUT / "huff2chk_chain_x1.json").read_text())["bytes"]
HO = json.loads((OUT / "huff2chk_chain_heldout.json").read_text())
SCH = json.loads((OUT / "huff2chk_sched.json").read_text())
WALL_TO_X1 = 10 / 4                                 # one wall ms at ten workers on x4, in x1 CPU ms
SPAWN_ROUND_X1 = 9 * 20e-3 * WALL_TO_X1             # one round of nine scoped spawns, ~20 us each, serial
PUB_US, WAKE_CPU_US = 0.3, 5.0                      # publication per block; futex wake+wait CPU per wait

r = {}
# --- 1. the inventor's numbers, reproduced
full = X1_BYTES * DRAM / 1e6
r["inventor"] = dict(full_scan_x1=round(full, 3), sparse25_x1=round(0.25 * full, 4),
                     publication_x1=round(431 * PUB_US / 1e3, 4),
                     ceiling_x1=round(full - 0.25 * full - 431 * PUB_US / 1e3, 3),
                     compute_ns_per_byte=round(2.48 * 0.386 / 4.881, 4),
                     compute_full_x1=round(X1_BYTES * 2.48 * 0.386 / 4.881 / 1e6, 3),
                     compute_sparse25_x1=round(0.25 * X1_BYTES * 2.48 * 0.386 / 4.881 / 1e6, 3))
# --- 2. old route counters (0.5.33, scalar finder): magic_scan 23.93 ms CPU x4, 322.0M insns, 117.0M cycles
x4_bytes = 4 * X1_BYTES
r["old_route_magic_scan"] = dict(cpu_ms_x4=23.93, x1=round(23.93 / 4, 3), insns_per_input_byte=round(322.020e6 / x4_bytes, 2),
                                 cycles_per_input_byte=round(117.038e6 / x4_bytes, 3), main_thread_ms=2.36,
                                 note="IPC 2.75: compute-bound; the microbench scalar reference ran 3.51 GB/s on a "
                                      "2.0 GHz Xeon (0.57 cycles/B), so it is not this kernel; I1b at 10T is DRAM-bound")
# --- 3. the family bound: any body that removes the whole pre-scan at zero cost
r["family_bound_x1"] = dict(dram=round(full, 3), dram_plus_spawn_round=round(full + SPAWN_ROUND_X1, 3),
                            stale_plus_spawn_round=round(23.93 / 4 + SPAWN_ROUND_X1, 3), bar=BAR,
                            below_bar=full + SPAWN_ROUND_X1 < BAR and 23.93 / 4 + SPAWN_ROUND_X1 < BAR)
# held-out: whole pre-scan against the held-out call (model epoch CPU + pre-scan + other_overhead by output)
ho_scan_cpu = HO["bytes"] * DRAM / 1e6
ho_call_cpu = SCH["heldout"]["cpu_ms"] + ho_scan_cpu + T.STAGE_MS.get("other", 6.789) * 4 * HO["n_all"] / 838.8e6
r["heldout_family"] = dict(scan_cpu_ms=round(ho_scan_cpu, 2), call_cpu_ms_model=round(ho_call_cpu, 1),
                           share=round(ho_scan_cpu / ho_call_cpu, 4),
                           x1_equivalent=round(ho_scan_cpu / ho_call_cpu * TOTAL, 2), bar_share=round(BAR / TOTAL, 4))


def body(tag, rule, scanned_frac, blocks_x1, calls):
    v = SCH[tag]["rules"][rule]
    w40 = v["w40"]
    stall_med = v["stall_sensitivity_ms_wall"]["median"]
    stall_lo, stall_hi = v["stall_sensitivity_ms_wall"]["min"], v["stall_sensitivity_ms_wall"]["max"]
    if tag == "x4":
        scan_full, unit = full, 1.0
        conv = WALL_TO_X1
        pub = blocks_x1 * PUB_US / 1e3
        waits = w40["waits"] * WAKE_CPU_US / 1e3 / 4
        ft = w40["extra_buffer_first_touch_ms_cpu"] / 4
    else:  # held-out: CPU ms of its own call, reported as share and x1-equivalent
        scan_full, unit = ho_scan_cpu, 1.0
        conv = 10.0
        pub = HO["chained_blocks"] * PUB_US / 1e3
        waits = w40["waits"] * WAKE_CPU_US / 1e3
        ft = w40["extra_buffer_first_touch_ms_cpu"]
    sparse = scanned_frac * scan_full
    ceiling = scan_full - sparse - pub
    real = scan_full - sparse - pub - waits - max(0.0, stall_med) * conv - ft
    lo = scan_full - sparse - pub - waits - stall_hi * conv - ft
    hi = scan_full - sparse - pub - max(0.0, stall_lo) * conv
    out = dict(scan_full=round(scan_full, 3), sparse_scan=round(sparse, 3), publication=round(pub, 3),
               wake_cpu=round(waits, 3), stall_median_wall_ms=stall_med, stall=round(max(0.0, stall_med) * conv, 3),
               extra_buffer_first_touch=round(ft, 3), ceiling=round(ceiling, 3), realistic=round(real, 3),
               realistic_range=[round(lo, 3), round(hi, 3)])
    if tag != "x4":
        for k in ("ceiling", "realistic"):
            out[k + "_share"] = round(out[k] / ho_call_cpu, 4)
            out[k + "_x1_equivalent"] = round(out[k] / ho_call_cpu * TOTAL, 2)
    return out


r["specified_W64_D256_x4"] = body("x4", "win W64 D256 (as specified)", 0.25, 431, 1)
r["specified_W64_D256_heldout_cpu_ms"] = body("heldout", "win W64 D256 (as specified)", 0.25, None, 1)
fx = SCH["x4"]["rules"]["first D256"]["scanned_frac"]
fh = SCH["heldout"]["rules"]["first D256"]["scanned_frac"]
r["refined_first_D256_x4"] = body("x4", "first D256", fx, 431, 1)
r["refined_first_D256_x4"]["ceiling_with_fused_spawn_round"] = round(r["refined_first_D256_x4"]["ceiling"] + SPAWN_ROUND_X1, 3)
r["refined_first_D256_heldout_cpu_ms"] = body("heldout", "first D256", fh, None, 1)
(OUT / "huff2chk_price.json").write_text(json.dumps(r, indent=1))
print(json.dumps(r, indent=1))
