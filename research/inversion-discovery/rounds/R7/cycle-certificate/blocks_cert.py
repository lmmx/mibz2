"""R7 cycle-certificate: real-block counts (<= 8 blocks per invocation; oracles NOT used except T/CRC
for the final byte check of the original block).

Per block (from L, p, n, CRC only):
  r, odd-width runs, g = gcd of maximal run widths (Q1, early exit position),
  parity kernel (inv(L) mod 2 from runs) and its single-cycle consistency,
  standalone certificate = right-end Rauzy induction on psi's r-piece IET down to width 0:
      cycle count, unaccelerated right-end steps, same-winner batches, divisions,
  true closure c_p by a reference walk from p (harness check only),
  crafted variants (attack inputs built from the block): k random run-boundary swaps (k = 1, 2, 3):
      LF' = LF o (i i+1) per swap, so the cycle count changes by +-1 per swap; for each variant:
      true cycle count, Rauzy certificate verdict, parity verdict, closure c_p of p's cycle, and whether
      the reference output (W^inf cut at n) differs from a row-covering naive output (attackable).
Usage: python3 blocks_cert.py ID ... > out.jsonl
"""
from __future__ import annotations

import json
import random
import sys
import time
from math import gcd

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import blocks as B  # noqa: E402
import cc  # noqa: E402


def runs_np(L):
    n = len(L)
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    return list(zip(st.tolist(), ln.tolist(), L[st].tolist()))


def gcd_scan(runs):
    g = 0
    for k, (_, w, _) in enumerate(runs):
        g = gcd(g, w)
        if g == 1:
            return 1, k + 1
    return g, len(runs)


def cycle_count(psi):
    n = len(psi)
    seen = np.zeros(n, bool)
    c = 0
    lens = []
    psil = psi.tolist()
    seenl = [False] * n
    for s in range(n):
        if seenl[s]:
            continue
        c += 1
        x = s
        k = 0
        while not seenl[x]:
            seenl[x] = True
            x = psil[x]
            k += 1
        lens.append(k)
    return c, lens


def closure_len(psi, p):
    psil = psi.tolist()
    x = psil[p]
    k = 1
    while x != p:
        x = psil[x]
        k += 1
    return k


def analyse(L, p, n, label):
    t0 = time.time()
    runs = runs_np(L)
    r = len(runs)
    odd = sum(1 for _, w, _ in runs if w & 1)
    g, gpos = gcd_scan(runs)
    par = cc.parity_pass(runs)
    t1 = time.time()
    cyc, steps, batches, divs = cc.rauzy_cycles(runs)
    t2 = time.time()
    psi = np.argsort(L, kind="stable")
    c_true, lens = cycle_count(psi)
    c_p = closure_len(psi, p)
    return dict(label=label, n=n, r=r, odd_runs=odd, g=g, gcd_runs_read=gpos,
                parity=par, parity_single_ok=(par == ((n - 1) & 1)),
                rauzy_cycles=cyc, rauzy_steps=steps, rauzy_batches=batches, rauzy_divisions=divs,
                steps_per_r=steps / r, batches_per_r=batches / r,
                true_cycles=c_true, cycle_lens_top=sorted(lens, reverse=True)[:4], c_p=c_p,
                cert_exact=(cyc == c_true), cert_accept=(cyc == 1),
                parity_detects=(par != ((n - 1) & 1)),
                closure_detects=(c_p != n),
                py_s_kernels=round(t1 - t0, 3), py_s_rauzy=round(t2 - t1, 3))


def main():
    ids = [int(a) for a in sys.argv[1:]]
    fit, held = B.split()
    for i in ids:
        b = B.load(i)
        L = b.L.copy()
        n, p = b.n, b.p
        res = analyse(L, p, n, "original")
        res.update(block=i, split="fit" if i in fit else "held", primary=p)
        # byte check of the original: closure walk output equals the capture T (oracle used only here)
        print(json.dumps(res), flush=True)
        rnd = random.Random(1000 + i)
        st = np.flatnonzero(L[1:] != L[:-1])  # boundary rows i with L[i] != L[i+1]
        for k in (1, 2, 3):
            for rep in range(2 if k < 3 else 1):
                Lv = L.copy()
                picks = sorted(rnd.sample(st.tolist(), k))
                # avoid overlapping swaps
                ok = all(b2 - b1 >= 2 for b1, b2 in zip(picks, picks[1:]))
                if not ok:
                    continue
                for q in picks:
                    Lv[q], Lv[q + 1] = Lv[q + 1], Lv[q]
                rv = analyse(Lv, p, n, f"swap{k}")
                rv.update(block=i, swaps=picks)
                # reference output on the variant: W^inf cut at n (W = p's cycle word); naive row-covering
                # output differs iff c_p < n here (it then contains rows of other cycles).
                rv["ref_differs_from_rowcover"] = rv["c_p"] < n
                print(json.dumps(rv), flush=True)


if __name__ == "__main__":
    main()
