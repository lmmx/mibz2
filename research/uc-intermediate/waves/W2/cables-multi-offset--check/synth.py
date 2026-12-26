#!/usr/bin/env python3
"""Small adversarial blocks in the capture format (bNNNN.{L,T,sa}, manifest.tsv) for cmo-check exactness runs.
BWT of cyclic rotations (ties, if any, by rotation index), primary = row of rotation 0; the stable psi walk from the
primary must reproduce T (checked; a block that fails is skipped, as Open would refuse it).
Usage: python3 synth.py OUTDIR"""
import os
import sys

import numpy as np

out = sys.argv[1]
os.makedirs(out, exist_ok=True)
rng = np.random.default_rng(20261226)


def bwt(T):
    n = len(T)
    r = T.astype(np.int64)
    k = 1
    idx = np.arange(n)
    while True:
        r2 = r[(idx + k) % n]
        o = np.lexsort((idx, r2, r))
        key = np.stack([r[o], r2[o]], 1)
        new = np.zeros(n, np.int64)
        new[1:] = np.cumsum(np.any(key[1:] != key[:-1], 1))
        rr = np.empty(n, np.int64)
        rr[o] = new
        r = rr
        if new[-1] == n - 1 or k >= n:
            break
        k *= 2
    sa = np.lexsort((idx, r))          # row -> rotation start
    L = T[(sa - 1) % n]
    p = int(np.flatnonzero(sa == 0)[0])
    psi = np.argsort(L, kind="stable")
    x, ok = p, True
    F = np.sort(L, kind="stable")
    for t in range(n):
        if F[x] != T[t]:
            ok = False
            break
        x = psi[x]
    return L, sa.astype(np.uint32), p, ok


def rle1_like(n):
    # runs of 4 equal bytes followed by a count byte, and the same tail behind two different contexts
    tail = rng.integers(97, 101, 400).astype(np.uint8)
    parts = []
    while sum(len(x) for x in parts) < n:
        c = rng.integers(0, 3)
        if c == 0:
            parts.append(np.frombuffer(b"y" + b"xxx\x03", np.uint8))   # 3 x: \x03 is a literal
        elif c == 1:
            parts.append(np.frombuffer(b"x" + b"xxx\x03", np.uint8))   # 4 x: \x03 is a count byte
        parts.append(tail.copy())
        parts.append(rng.integers(97, 105, rng.integers(1, 30)).astype(np.uint8))
    return np.concatenate(parts)[:n]


def repeated(n, base_len, alpha, mut):
    base = rng.integers(97, 97 + alpha, base_len).astype(np.uint8)
    reps = []
    while sum(len(x) for x in reps) < n:
        b = base.copy()
        k = rng.random(base_len) < mut
        b[k] = rng.integers(97, 97 + alpha, int(k.sum()))
        reps.append(b)
    return np.concatenate(reps)[:n]


def idlines(n):
    s = []
    while sum(len(x) for x in s) < n:
        q = f"Q{rng.integers(1, 999)}${''.join('0123456789abcdef'[i] for i in rng.integers(0, 16, 8))}-{'abcd'[rng.integers(0, 4)]}\n"
        s.append(np.frombuffer(q.encode(), np.uint8))
    return np.concatenate(s)[:n]


def thue_morse(n):
    return np.array([97 + bin(i).count("1") % 2 for i in range(n)], np.uint8)


def fib_noise(n):
    a, b = "a", "ab"
    while len(b) < n:
        a, b = b, b + a
    t = np.frombuffer(b[:n].encode(), np.uint8).copy()
    k = rng.random(n) < 0.002
    t[k] = 99
    return t


cases = [
    ("random-binary", rng.integers(97, 99, 6000).astype(np.uint8)),
    ("random-4", rng.integers(97, 101, 20000).astype(np.uint8)),
    ("repeat-300x-a8-m1", repeated(30000, 300, 8, 0.01)),
    ("repeat-64x-a4-m5", repeated(20000, 64, 4, 0.05)),
    ("repeat-1000x-a26-m0.2", repeated(40000, 1000, 26, 0.002)),
    ("idlines", idlines(30000)),
    ("thue-morse+noise", np.where(rng.random(16384) < 0.003, 99, thue_morse(16384)).astype(np.uint8)),
    ("fibonacci+noise", fib_noise(17711)),
    ("rle1-contexts", rle1_like(20000)),
    ("near-periodic-ab", np.where(rng.random(12000) < 0.01, 99, np.tile(np.frombuffer(b"abcab", np.uint8), 2400)).astype(np.uint8)),
]
rows = ["ord\tidx\tn\tprimary\tcrc\truns\trecords"]
o = 0
for name, T in cases:
    L, sa, p, ok = bwt(T)
    runs = int(1 + np.count_nonzero(L[1:] != L[:-1]))
    ln = np.diff(np.append(np.flatnonzero(np.r_[True, L[1:] != L[:-1]]), len(L)))
    m = int(np.repeat(ln <= 16, ln).sum()) + (0 if np.repeat(ln <= 16, ln)[p] else 1)
    print(f"{o}: {name:24s} n {len(T):6d} runs {runs:6d} m {m:6d} single-cycle {ok}")
    if not ok or m < 96:
        continue
    T.tofile(f"{out}/b{o:04d}.T")
    L.tofile(f"{out}/b{o:04d}.L")
    sa.tofile(f"{out}/b{o:04d}.sa")
    rows.append(f"{o}\t{o}\t{len(T)}\t{p}\t0\t{runs}\t0")
    o += 1
open(f"{out}/manifest.tsv", "w").write("\n".join(rows) + "\n")
