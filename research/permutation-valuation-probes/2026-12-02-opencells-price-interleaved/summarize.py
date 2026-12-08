#!/usr/bin/env python3
"""Apply protocol.md's frozen rules to data/ and write data/summary.json (stdout: table)."""
import csv
import json
import statistics as st
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
SPREAD = 1.25
G_FRAC = 0.02
DISCLOSE = 0.03


def med(xs):
    return st.median(xs) if xs else None


def load(data):
    rows = []
    for p in sorted((data / "raw").glob("r*_*.tsv")):
        tag = p.stem.split("_")  # r{round}_{build}_{inst}
        rnd, build, inst = int(tag[0][1:]), tag[1], tag[2]
        with open(p) as f:
            for row in csv.DictReader(f, delimiter="\t"):
                assert row["build"] == build
                assert row["instrumentation"] == {"inst": "ideal-construction",
                                                  "uninst": "default-uninstrumented"}[inst]
                row["round"], row["instrumentation"] = rnd, inst
                for k in ("wall_ms", "C_ms", "E_ms"):
                    row[k] = float(row[k])
                for k in ("admitted", "refused", "walk_lanes", "walk_fallback"):
                    row[k] = int(row[k])
                rows.append(row)
    return rows


def main():
    data = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "data"
    rows = load(data)
    sched = list(csv.DictReader(open(data / "schedule.tsv"), delimiter="\t"))
    bad_exit = [s for s in sched if s["exit"] != "0"]
    exact = dict(line.rstrip("\n").split("\t", 1) for line in open(data / "exactness" / "exactness.txt"))
    # Order balance: per (round, build), which binary ran first.
    first = {}
    for s in sched:
        key = (int(s["round"]), s["build"])
        first.setdefault(key, s["instrumentation"])
    balance = defaultdict(lambda: {"inst": 0, "uninst": 0})
    for (_, b), i in first.items():
        balance[b][i] += 1

    by = defaultdict(list)
    for r in rows:
        by[(r["build"], r["regime"], r["instrumentation"], r["arm"])].append(r)

    def counters_ok(rs):
        return all(r["admitted"] == 116 and r["refused"] == 0 and
                   r["walk_lanes"] + r["walk_fallback"] == 116 for r in rs)

    out = {"exactness": exact, "nonzero_exits": len(bad_exit), "order_first_counts": balance,
           "cells": {}}
    print(f"exactness pass={exact['pass']} decoded={exact['opencells_decoded_bytes']} B; "
          f"nonzero exits={len(bad_exit)}; first-run balance={dict(balance)}")
    for b in ("baseline", "native"):
        for g in ("WARM", "EVICT64"):
            cell = {}
            valid = True
            for inst in ("inst", "uninst"):
                stream = by[(b, g, inst, "prod_stream_open")]
                block = by[(b, g, inst, "prod_block_open")]
                sw = [r["wall_ms"] for r in stream]
                if inst == "inst":
                    bce = [r["C_ms"] + r["E_ms"] for r in block]
                    if not (counters_ok(stream) and counters_ok(block)):
                        valid = False
                        cell["counter_failure"] = True
                else:
                    bce = [r["wall_ms"] for r in block]
                s_sp = max(sw) / min(sw)
                b_sp = max(bce) / min(bce)
                cell[f"{inst}_stream_spread"] = s_sp
                cell[f"{inst}_block_spread"] = b_sp
                cell[f"{inst}_n"] = len(sw)
                if s_sp > SPREAD or b_sp > SPREAD:
                    valid = False
            cell["valid"] = valid
            g_ = lambda inst, arm, k: [r[k] for r in by[(b, g, inst, arm)]]
            T_un = med(g_("uninst", "prod_stream_open", "wall_ms"))
            T_in = med(g_("inst", "prod_stream_open", "wall_ms"))
            Bw_un = med(g_("uninst", "prod_block_open", "wall_ms"))
            Bw_in = med(g_("inst", "prod_block_open", "wall_ms"))
            C0 = med(g_("inst", "prod_block_open", "C_ms"))
            E0 = med(g_("inst", "prod_block_open", "E_ms"))
            C0s = med(g_("inst", "prod_stream_open", "C_ms"))
            E0s = med(g_("inst", "prod_stream_open", "E_ms"))
            E_pre = med(g_("uninst", "prebuilt_top3gram_flat_c32_1lane", "wall_ms"))
            E_pre_inst = med(g_("inst", "prebuilt_top3gram_flat_c32_1lane", "wall_ms"))
            v2C = med(g_("uninst", "online_top3gram_flat_c32_v2", "C_ms"))
            v2E = med(g_("uninst", "online_top3gram_flat_c32_v2", "E_ms"))
            v2W = med(g_("uninst", "online_top3gram_flat_c32_v2", "wall_ms"))
            # Paired per-round overhead: within-round medians, inst over uninst.
            rho_b, rho_t = [], []
            for rnd in sorted({r["round"] for r in rows}):
                def rm(inst, arm):
                    return med([r["wall_ms"] for r in by[(b, g, inst, arm)] if r["round"] == rnd])
                rho_b.append(rm("inst", "prod_block_open") / rm("uninst", "prod_block_open"))
                rho_t.append(rm("inst", "prod_stream_open") / rm("uninst", "prod_stream_open"))
            rho = med(rho_b)
            gms = G_FRAC * T_un
            C0c, E0c = C0 / rho, E0 / rho
            cell.update(
                T_total_uninst=T_un, T_total_inst=T_in, block_wall_uninst=Bw_un,
                block_wall_inst=Bw_in, C0_block=C0, E0_block=E0, C0_stream=C0s, E0_stream=E0s,
                E_prebuilt=E_pre, E_prebuilt_inst_binary=E_pre_inst, v2_C=v2C, v2_E_hot=v2E,
                v2_CE_wall=v2W, rho_block_median=rho, rho_block_min=min(rho_b),
                rho_block_max=max(rho_b), rho_block_rounds_above_1=sum(x > 1 for x in rho_b),
                rho_stream_median=med(rho_t), rho_stream_min=min(rho_t), rho_stream_max=max(rho_t),
                rho_stream_rounds_above_1=sum(x > 1 for x in rho_t), rounds=len(rho_b),
                overhead_disclosed=abs(rho - 1) > DISCLOSE, g_ms=gms, g5_ms=0.05 * T_un,
                C0_charged=C0c, E0_charged=E0c,
                Cmax_primary=C0c + E0c - E_pre - gms,
                Cmax_hotE=C0c + E0c - v2E - gms,
                Cmax_uncharged=C0 + E0 - E_pre - gms,
                v2_speedup_needed=v2C / (C0c + E0c - E_pre - gms),
            )
            out["cells"][f"{b}_{g}"] = cell
            print(f"{b:8} {g:7} {'VALID' if valid else 'VOID '} T_un={T_un:7.2f} T_in={T_in:7.2f} "
                  f"blk_un={Bw_un:7.2f} blk_in={Bw_in:7.2f} rho_blk={rho:.4f} "
                  f"[{min(rho_b):.4f},{max(rho_b):.4f}] {sum(x > 1 for x in rho_b)}/{len(rho_b)} "
                  f"rho_T={med(rho_t):.4f} C0*={C0c:6.2f} E0*={E0c:6.2f} Epre={E_pre:6.2f} "
                  f"v2C={v2C:7.2f} Ehot={v2E:5.2f} g={gms:5.2f} Cmax={C0c + E0c - E_pre - gms:7.2f}"
                  f" (hot {C0c + E0c - v2E - gms:7.2f}) need {v2C / (C0c + E0c - E_pre - gms):.2f}x")
    mem = []
    if (data / "mem.tsv").exists():
        for line in open(data / "mem.tsv"):
            parts = line.rstrip("\n").split("\t")
            d = {"build": parts[0], "arm": parts[1]}
            for kv in parts[2:]:
                k, v = kv.split("=")
                d[k] = int(v)
            mem.append(d)
    out["memory"] = mem
    for d in mem:
        print("mem", d)
    with open(data / "summary.json", "w") as f:
        json.dump(out, f, indent=1, sort_keys=True, default=dict)
        f.write("\n")


if __name__ == "__main__":
    main()
