#!/usr/bin/env python3
"""Checker counts (RLE1 clear OFF, word equality) against the inventor's totals (word 'x' and code 'c_x' keys)."""
import json

B = "/home/user/mibz2/research/uc-intermediate/waves/W2"
C = json.load(open(f"{B}/cables-multi-offset--check/out/train.tot.json"))
W = json.load(open(f"{B}/cables-multi-offset/out/train.tot.json"))
WF = json.load(open(f"{B}/cables-multi-offset/out/train_fine.tot.json"))
m = C["m"]
print(f"TRAIN blocks {C['blocks']} m {m} twins text {C['twins_text']} lane {C['twins_lane']} base rounds {C['base_rounds']} "
      f"(inventor base quanta {W['base_quanta']})")
rows = [("text_so_1", "text_so", 1, W), ("text_so_8", "text_so", 8, W), ("text_so_32", "text_so", 32, W),
        ("text_mo_1", "text_mo", 1, W), ("text_mo_8", "text_mo", 8, W), ("text_mo_32", "text_mo", 32, W),
        ("lanes_so_4", "lanes_so", 4, W), ("lanes_so_8", "lanes_so", 8, W), ("lanes_so_16", "lanes_so", 16, W),
        ("lanes_so_32", "lanes_so", 32, W), ("lanes_mo4_8", "lanes_mo4", 8, W), ("lanes_mo8_8", "lanes_mo8", 8, W),
        ("lanes_mo16_16", "lanes_mo16", 16, W), ("lanes_mo32_28", "c_lanes_mo32", 28, WF), ("lanes_mo32_32", "c_lanes_mo32", 32, WF)]
for mine, wk, th, tot in rows:
    a = C["var"][mine]
    b = tot["tot"][wk][tot["th"].index(th)]
    same = all(a[x] == b[y] for x, y in (("events", "events"), ("skip", "skip"), ("rev_ev", "rev_events"), ("regs", "regs"),
                                          ("bytes", "bytes")))
    print(f" {mine:14s} vs {wk:13s} th {th:2d}: skip {a['skip']:8d}/{b['skip']:8d} ev {a['events']:7d}/{b['events']:7d} "
          f"rev {a['rev_ev']:6d}/{b['rev_events']:6d} regs {a['regs']:7d}/{b['regs']:7d} bytes {a['bytes']}/{b['bytes']} "
          f"probes {a['probes_ok'] + a['probes_fail']}/{b['probes_ok'] + b['probes_fail']} {'IDENTICAL' if same else 'differs'}")
