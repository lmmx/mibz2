"""17:24Z: ChatGPT's binary family L_k = 10 (1^{2k}00)(1^{2k-2}00)...(1^2 00) under atom-level (corner-move) induction.
Per k: single LF cycle, n = (k+1)(k+2), r = 2k+2, r_2 - 1, initial corners z_0, the connection spectrum, the free-first
largest-cell schedule (S, U), synchronous rounds when each round takes a maximal set of moves with pairwise disjoint
participants (free moves first), and the exact optimum S for n <= 30."""

import os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rauzy_lane_packet_check import geometry, moves, step, landing, footprint
from rauzy_pieces import pieces, opt
from connection_spectrum_check import structure
from wake_rule_check import is_free


def Lk(k):
    return tuple(int(c) for c in "10" + "".join("1" * (2 * j) + "00" for j in range(k, 0, -1)))


def disjoint_rounds(b):
    R = S = U = 0
    while True:
        ms = moves(b)
        if not ms:
            return R, S, U
        fr = [m for m in ms if is_free(b, m)]
        pool = fr if fr else sorted(ms, key=lambda m: -min(b[m[0]].width, b[m[1]].width))
        used = set()
        batch = []
        for m in pool:
            if used.isdisjoint(m):
                batch.append(m)
                used |= set(m)
        for m in batch:
            p = landing(b, m)
            U += p is not None and p not in footprint(b)
            step(b, m)
            S += 1
        R += 1


if __name__ == "__main__":
    print(" k    n    r  r2-1  z0    S    U  rounds  OPT   longest connections")
    for k in range(1, 26):
        col = Lk(k)
        b = geometry(col)
        n = len(col)
        assert b and len(b) == 2 * k + 2 and n == (k + 1) * (k + 2)
        L = sorted((len(c) for c in structure(b)[3].values()), reverse=True)
        assert L == list(range(2 * k + 1, 2, -2)) + [1] * (k + 1)
        R, S, U = disjoint_rounds(dict(b))
        o = opt(b) if n <= 30 else None
        print(
            f"{k:2d} {n:4d} {len(b):4d} {pieces(col, 2) - 1:5d} {L.count(1):3d} {S:4d} {U:4d} {R:6d} {str(o):>4s}   {L[:4]}"
        )
