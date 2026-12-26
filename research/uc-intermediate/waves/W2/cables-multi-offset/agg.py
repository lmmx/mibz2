#!/usr/bin/env python3
"""Aggregate mo-census JSON lines (one per block) into TRAIN / DEV totals, and cross-check the
single-offset text greedy against W1's twin_check.py best_strict per block (x1 only).
Usage: [MO_THS=1,2,...] python3 agg.py out/train.jsonl [W1 twin_train.jsonl]  ->  text report on stdout, totals JSON in out/<name>.tot.json
"""
import json
import sys
from pathlib import Path

import os

TH = [int(x) for x in os.environ.get("MO_THS", "1,2,4,8,16,32").split(",")]
import gzip


def lines(path):
    raw = gzip.decompress(Path(path).read_bytes()) if path.endswith(".gz") else Path(path).read_bytes()
    return raw.decode().splitlines()


rows = [json.loads(x) for x in lines(sys.argv[1]) if x.strip()]
rows.sort(key=lambda r: r["id"])
M = sum(r["m"] for r in rows)
N = sum(r["n"] for r in rows)
print(f"blocks {len(rows)}  n {N:,}  m {M:,}  lits {sum(r['lits'] for r in rows):,}")
for pre in ("", "c_"):
    if pre + "twins" in rows[0]:
        tt = sum(r[pre + 'twins'] for r in rows)
        tl = sum(r[pre + 'twins_lanes'] for r in rows)
        print(f"  {pre or 'w_'}twins (text frame) {tt:,} = {tt / M:.4f} m; (lanes frame, 96 anchors) {tl:,} = {tl / M:.4f} m")

if len(sys.argv) > 2 and "text_so" in rows[0]:
    w1 = {}
    for x in Path(sys.argv[2]).read_text().splitlines():
        d = json.loads(x)
        w1[d["id"]] = d
    ok = bad = 0
    for r in rows:
        d = w1.get(r["id"])
        if d is None:
            continue
        mine = ([x["events"] for x in r["text_so"][:4]], [x["skip"] for x in r["text_so"][:4]])
        theirs = (d["best_strict"]["copies"], d["best_strict"]["skip"])
        if mine == theirs and d["twins"] == r["twins"] and d["m"] == r["m"]:
            ok += 1
        else:
            bad += 1
            print("MISMATCH", r["id"], mine, theirs)
    print(f"W1 best_strict cross-check (copies, skip at theta 1/2/4/8; m; twins): {ok} blocks identical, {bad} differ")

keys = [k for k in rows[0] if isinstance(rows[0][k], list)]
tot = {}
for k in keys:
    tot[k] = []
    for ti in range(len(TH)):
        agg = {}
        for r in rows:
            for f, v in r[k][ti].items():
                if isinstance(v, list):
                    agg[f] = [a + b for a, b in zip(agg.get(f, [0] * len(v)), v)]
                else:
                    agg[f] = agg.get(f, 0) + v
        tot[k].append(agg)
bk = "lanes_base_quanta" if "lanes_base_quanta" in rows[0] else "c_lanes_base_quanta"
base_q = sum(r[bk] for r in rows)
print(f"lanes baseline quanta (no copies) {base_q:,}")
assert all(r.get("c_lanes_base_quanta", r[bk]) == r[bk] for r in rows)


def line(k, ti):
    a = tot[k][ti]
    ev = a["events"]
    sk = a["skip"]
    s = f"  th {TH[ti]:>2}: events {ev:>9,}  skip/m {sk / M:.4f}  vis/ev {sk / max(ev, 1):6.2f}"
    s += f"  B/ev {a['bytes'] / max(ev, 1):7.1f}  lit-skip {a['skip_lit'] / max(sk, 1):.3f}"
    if k.startswith("text"):
        s += f"  probes/ev {(a['probes_ok'] + a['probes_far']) / max(ev, 1):5.2f} (far {a['probes_far'] / max(ev, 1):.2f})"
        s += f"  b2b {a['b2b'] / max(ev, 1):.3f}"
    else:
        pr = a["probes_ok"] + a["probes_fail"]
        s += f"  rev ev {a['rev_events'] / max(ev, 1):.3f} skip {a['rev_skip'] / max(sk, 1):.3f}"
        s += f"  regs/ev {a['regs'] / max(ev, 1):.3f} (unused {a['recs_unused'] / max(a['regs'], 1):.3f}, dead/ev {a['regs_dead'] / max(ev, 1):.3f})"
        s += f"  probes {pr:,} = {pr / max(ev, 1):.2f}/ev ({a['probes_fail'] / max(pr, 1):.3f} fail; on events {a['probe_visits'] / max(ev, 1):.2f}/ev)"
        s += f"  stacks/walked {a['stack_steps'] / max(a['walked'], 1):.2f}  quanta {a['quanta'] / base_q:.4f}"
        if a["wasted_wait"]:
            s += f"  wait turns/ev {a['wasted_wait'] / max(ev, 1):.1f}"
    s += "  dist ev [" + " ".join(f"{x / max(ev, 1):.3f}" for x in a["dist_ev"]) + "]"
    s += "  segs [" + " ".join(f"{x / max(ev, 1):.3f}" for x in a["segs"]) + "]"
    return s


for k in keys:
    print(k)
    for ti in range(len(TH)):
        print(line(k, ti))
out = Path(sys.argv[1].removesuffix(".gz")).with_suffix(".tot.json")
out.write_text(json.dumps({"blocks": len(rows), "m": M, "n": N, "base_quanta": base_q, "th": TH, "tot": tot}, indent=0))
