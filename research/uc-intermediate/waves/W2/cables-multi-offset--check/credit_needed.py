#!/usr/bin/env python3
"""Removed-visit credit (ns, R2 forward credit) that would lift each lanes variant's central net (with U1-U4) to 9.80 at
tau 0, holding every other price at its central value. Usage: python3 credit_needed.py TOT.json"""
import importlib.util
import sys

spec = importlib.util.spec_from_file_location("pc", __file__.replace("credit_needed.py", "price_check.py"))
saved = sys.stdout
sys.stdout = open("/dev/null", "w")
pc = importlib.util.module_from_spec(spec)
sys.argv = [sys.argv[0], sys.argv[1], "x"]
spec.loader.exec_module(pc)
sys.stdout = saved
rows = []
for k in pc.V:
    if not k.startswith("lanes_"):
        continue
    r = pc.body(k, "R2", 0.0)
    need = 1.956 + (9.80 - r["p"][0]["net"]) / (r["sk"] / 1e6)
    rows.append((need, k, r["p"][0]["net"]))
for need, k, net in sorted(rows)[:6]:
    print(f" {k:15s} central {net:6.2f} -> credit needed {need:5.3f} ns (frozen 1.956 [1.71, 2.386])")
