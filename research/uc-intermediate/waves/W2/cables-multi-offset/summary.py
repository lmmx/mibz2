#!/usr/bin/env python3
"""Per-variant summary rows from agg.py totals (code-equality keys), for the angle file's tables.
Usage: python3 summary.py out/train.tot.json [out/train_fine.tot.json]"""
import json
import sys

T = json.load(open(sys.argv[1]))
M = T["m"]


def row(D, key, th):
    a = D["tot"][key][D["th"].index(th)]
    ev, sk = a["events"], a["skip"]
    pr = a["probes_ok"] + a["probes_fail"]
    return (f"{key:16s} th{th:>3} skip/m {sk / M:.4f} ev {ev:>9,} vis/ev {sk / ev:5.2f} B/ev {a['bytes'] / ev:6.1f} "
            f"rev_ev {a['rev_events'] / ev:.3f} rev_sk {a['rev_skip'] / max(sk, 1):.3f} regs/ev {a['regs'] / ev:.3f} "
            f"unused {a['recs_unused'] / max(a['regs'], 1):.3f} probes/ev {pr / ev:6.2f} on-ev {a['probe_visits'] / ev:.2f} "
            f"fail {a['probes_fail'] / max(pr, 1):.3f} q {a['quanta'] / D['base_quanta']:.4f} "
            f"stk/w {a['stack_steps'] / max(a['walked'], 1):.2f}")


print(f"blocks {T['blocks']} m {M:,} n {T['n']:,} n/m {T['n'] / M:.3f} base quanta {T['base_quanta']:,}")
for key in ["c_lanes_so", "c_lanes_mo1", "c_lanes_mo2", "c_lanes_mo4", "c_lanes_mo8", "c_lanes_mo16", "c_lanes_so_sent",
            "c_lanes_mo4_sent"]:
    if key in T["tot"]:
        for th in [4, 8, 16, 32]:
            print(row(T, key, th))
if len(sys.argv) > 2:
    F = json.load(open(sys.argv[2]))
    assert F["m"] == M
    for key in ["c_lanes_so", "c_lanes_mo16", "c_lanes_mo32"]:
        for th in F["th"]:
            print(row(F, key, th))
for key in ["c_text_so", "c_text_mo", "c_text_mof"]:
    for th in T["th"]:
        a = T["tot"][key][T["th"].index(th)]
        print(f"{key:12s} th{th:>3} skip/m {a['skip'] / M:.4f} ev {a['events']:>9,} vis/ev {a['skip'] / a['events']:5.2f} "
              f"B/ev {a['bytes'] / a['events']:6.1f} probes/ev {(a['probes_ok'] + a['probes_far']) / a['events']:.2f} "
              f"far/ev {a['probes_far'] / a['events']:.2f} b2b {a['b2b'] / a['events']:.3f} lit {a['skip_lit'] / a['skip']:.3f}")
sm = 26_567_581 / M
for key, th in [("c_lanes_so", 8), ("c_lanes_so", 32), ("c_lanes_mo16", 16)]:
    a = T["tot"][key][T["th"].index(th)]
    print(f"{key} th {th}: source bytes >= 256K back {a['dist_bytes'][3] * sm / 1e6:.2f} MB x1-eq, copied bytes "
          f"{a['bytes'] * sm / 1e6:.2f} MB x1-eq, records a block {a['regs'] / T['blocks']:.0f}")
