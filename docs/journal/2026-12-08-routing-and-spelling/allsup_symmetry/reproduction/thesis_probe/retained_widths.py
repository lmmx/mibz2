#!/usr/bin/env python3
"""Open's retained rows (L-runs of width <= 16) by run width, on the admitted columns."""

import json, sys

d = sys.argv[1]
m = json.load(open(f"{d}/manifest.json"))
R = single = pairable = quad = 0
for b in m["blocks"]:
    L = open(f"{d}/{b['file']}", "rb").read()
    i, n = 0, len(L)
    while i < n:
        j = i
        while j < n and L[j] == L[i]:
            j += 1
        w = j - i
        if w <= 16:
            R += w
            single += w * (w == 1)
            pairable += 2 * (w // 2)
            quad += 4 * (w // 4)
        i = j
print(f"retained {R} width1 {single} pairable {pairable} quadable {quad}")
