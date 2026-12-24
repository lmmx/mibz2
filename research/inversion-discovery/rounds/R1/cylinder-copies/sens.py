"""Sensitivity of the adaptive rows (reads all233_adapt.jsonl): registration room under (a) the standard optimistic
prices of price.py and (b) the cheapest conceivable accounting (no twin-bitmap pass: twin bits from the loaded link
line; output offsets as 4-byte stores at the 0.017 ns/B output byte-store floor, prices.md s0)."""
import json
import sys

HOP, SROW, WC64, BYTE, MISS, SEQ, SIMD = 1.433, 1.729, 1.02, 0.017, 3.65, 0.214, 0.2815
M, BAR, STORE4 = 26_567_581, 8.05, 4 * 0.017
rs = [json.loads(l) for l in open(sys.argv[1])]
for key in [k for k in rs[0]["greedy"] if k.startswith(("ANY", "SEG"))]:
    g = lambda f: sum(r["greedy"][key][f] for r in rs)
    D, C, V, Bc, X = g("decisions"), g("copies"), g("copied_visits"), g("copied_bytes"), g("chased")
    ceil = (V * (HOP + SROW) - C * (HOP + WC64) - Bc * BYTE) / 1e6
    std = (MISS * min(C, D - C) + D * SIMD + V * SIMD + M * SEQ) / 1e6
    cheap = (MISS * min(C, D - C) + D * SIMD + V * SIMD + M * STORE4) / 1e6
    for tag, o in (("std", std), ("cheapest", cheap)):
        room = ceil - o - BAR
        print(f"{key:11s} {tag:8s} ceil {ceil:6.2f} other {o:6.2f} room {room:6.2f} ms = {room * 1e6 / X:7.3f} ns per chased visit")
