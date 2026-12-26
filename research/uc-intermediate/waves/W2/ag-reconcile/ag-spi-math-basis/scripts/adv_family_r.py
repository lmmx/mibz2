#!/usr/bin/env python3
"""The checkpoint's o(r) adversary pair (probe main.rs: ("ab"^k + "ab,cd,") vs ("ab"^k + "ba,cd,")): r of each BWT
column as k grows, plus Hamming distance of the two L columns. usage: python3 -I adv_family_r.py"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from w2_synth_check_copy import block_from_text  # noqa: E402
for k in (16, 64, 256, 1024, 4096):
    a = b"ab" * k + b"ab,cd,"; b = b"ab" * k + b"ba,cd,"
    (la, pa), (lb, pb) = block_from_text(a), block_from_text(b)
    ra = 1 + sum(la[i] != la[i - 1] for i in range(1, len(la))); rb = 1 + sum(lb[i] != lb[i - 1] for i in range(1, len(lb)))
    print(f"k={k:5d} n={len(a):6d} r_A={ra} r_B={rb} hamming(L_A,L_B)={sum(x != y for x, y in zip(la, lb))} p_A={pa} p_B={pb}")
