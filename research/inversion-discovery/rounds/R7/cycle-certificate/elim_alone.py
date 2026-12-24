"""R7 cycle-certificate: does elimination ALONE certify?  (RANKING-2 seed 1 asks whether Open's 2.67M
elimination steps can certify single-cycle psi.)

Open's elimination pops (selfClose) exactly the psi-cycles that avoid the retained set R (thin rows: maximal
runs of width <= LIM, plus the primary row).  selfClose = 0 therefore certifies only "every cycle meets R".
A false accept of 'elimination alone' = multi-cycle psi with every cycle meeting R.

Part 1: exhaustive small columns (same universe as small.py), LIM in {1, 2}.
Part 2: real blocks (LIM = 16) and their crafted swap variants (same seeds as blocks_cert.py).
Usage: python3 elim_alone.py ID ... > elim_alone.json
"""
from __future__ import annotations

import itertools
import json
import random
import sys
from collections import Counter

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import blocks as B  # noqa: E402
import cc  # noqa: E402


def avoiding_cycles(cid, ncyc, Rmask):
    hit = np.zeros(ncyc, bool)
    hit[np.asarray(cid)[Rmask]] = True
    return int((~hit).sum())


def small():
    st = Counter()
    for sigma, nmax in ((2, 12), (3, 8)):
        for n in range(1, nmax + 1):
            for L in itertools.product(range(sigma), repeat=n):
                L = list(L)
                psi = cc.psi_of(L)
                cid, lens = cc.cycles_of(psi)
                c = len(lens)
                runs = cc.runs_of(L)
                for LIM in (1, 2):
                    thin = np.zeros(n, bool)
                    for s, w, _ in runs:
                        if w <= LIM:
                            thin[s:s + w] = True
                    for p in range(n):
                        Rm = thin.copy()
                        Rm[p] = True
                        a = avoiding_cycles(cid, c, Rm)
                        key = f"LIM{LIM}"
                        st[key + "_pairs"] += 1
                        if c > 1:
                            st[key + "_multi"] += 1
                            if a == 0:
                                st[key + "_multi_all_meet_R(elim-alone false accept)"] += 1
                        if a != (c - len({cid[x] for x in range(n) if Rm[x]})):
                            st["law_fail"] += 1
    st["law_fail"] += 0
    return dict(st)


def real(ids):
    out = []
    for i in ids:
        b = B.load(i)
        L0, n, p = b.L.copy(), b.n, b.p
        rnd = random.Random(1000 + i)  # same variant seeds as blocks_cert.py
        stb = np.flatnonzero(L0[1:] != L0[:-1])
        variants = [("original", L0, [])]
        for k in (1, 2, 3):
            for rep in range(2 if k < 3 else 1):
                Lv = L0.copy()
                picks = sorted(rnd.sample(stb.tolist(), k))
                if not all(b2 - b1 >= 2 for b1, b2 in zip(picks, picks[1:])):
                    continue
                for q in picks:
                    Lv[q], Lv[q + 1] = Lv[q + 1], Lv[q]
                variants.append((f"swap{k}", Lv, picks))
        for label, L, picks in variants:
            psi = np.argsort(L, kind="stable")
            # cycle ids by pointer walk (harness only)
            cid = np.full(n, -1, np.int64)
            psil = psi.tolist()
            cidl = [-1] * n
            k = 0
            for s in range(n):
                if cidl[s] >= 0:
                    continue
                x = s
                while cidl[x] < 0:
                    cidl[x] = k
                    x = psil[x]
                k += 1
            cid = np.array(cidl)
            head = np.ones(n, bool)
            head[1:] = L[1:] != L[:-1]
            stt = np.flatnonzero(head)
            ln = np.diff(np.append(stt, n))
            Rm = np.repeat(ln <= 16, ln)
            Rm[p] = True
            a = avoiding_cycles(cid, k, Rm)
            out.append(dict(block=i, label=label, swaps=picks, cycles=k, avoid_R=a, R_rows=int(Rm.sum()),
                            elim_alone_accepts=(a == 0), single=(k == 1)))
    return out


if __name__ == "__main__":
    res = dict(small=small(), real=real([int(a) for a in sys.argv[1:]]))
    print(json.dumps(res, indent=1))
