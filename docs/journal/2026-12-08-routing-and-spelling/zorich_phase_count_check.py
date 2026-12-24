"""18:25Z: right-end Rauzy induction, counting Zorich phases (maximal runs of strict steps with one winner) and ties,
against d log2 n (Inenaga--Koppl, arXiv 2612.07135, Lemma 20)."""

import sys, math, io, contextlib
import os

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rauzy_lane_packet_check import geometry, moves, step

with contextlib.redirect_stdout(io.StringIO()):
    import recompression_check as rc
    from binary_family_check import Lk
    import observable_recompression_check as oc


def right_end(b):
    steps = phases = ties = 0
    last = None
    while True:
        ms = moves(b)
        if not ms:
            return steps, phases, ties
        m = max(ms, key=lambda m: b[m[0]].top + b[m[0]].width)
        i, j = m
        a, c = b[i], b[j]
        if a.width == c.width:
            ties += 1
            last = None
        else:
            w = i if a.width > c.width else j
            if w != last:
                phases += 1
            last = w
        step(b, m)
        steps += 1


cases = {"L_25": Lk(25), "rotation k=21": oc.rotation(21)}
C = rc.corpus()
for name in (
    "random binary 800",
    "random 4-ary 800",
    "Fibonacci 610",
    "Thue-Morse 1024",
    "journal text 2500",
    "periodic+noise 1500",
):
    cases[name] = C[name]
print(f"{'case':20s} {'n':>5s} {'d':>5s} | steps phases ties | phases/(d log2 n)")
for name, col in cases.items():
    b = geometry(col)
    d = len(b)
    n = len(col)
    s, p, t = right_end(dict(b))
    print(f"{name:20s} {n:5d} {d:5d} | {s:5d} {p:6d} {t:4d} | {p / (d * math.log2(n)):.3f}")
