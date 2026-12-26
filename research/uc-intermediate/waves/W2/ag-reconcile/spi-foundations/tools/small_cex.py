"""Small exact counterexamples (reconciler's script).
 (a) p_psi < r: a valid single-cycle BWT where two adjacent L-runs (last run of byte b, first run of the next present
     byte b') make one psi piece, so 'p_psi == r' is not a law (it is a census fact on the corpus).
 (b) the wrap-word contiguity failure at toy size ('every distinct word is one X-rank interval' is false).
 (c) periodic valid block 'abab': L='bbaa', p=0 -- bzip2/Open decode it (n psi steps from p, wrapping on p's cycle);
     the Lean refInvertBwt returns none (it requires a single cycle).
usage: python3 -I small_cex.py"""
import itertools
import numpy as np

def bwt(t):
    n = len(t); o = sorted(range(n), key=lambda i: (t[i:] + t[:i], i))
    return bytes(t[(i - 1) % n] for i in o), o.index(0), o

def pieces(perm):
    return 1 + sum(1 for k in range(1, len(perm)) if perm[k] != perm[k - 1] + 1)

def runs(L):
    return 1 + sum(1 for k in range(1, len(L)) if L[k] != L[k - 1])

def single_cycle(L, p):
    psi = list(np.argsort(np.frombuffer(L, dtype=np.uint8), kind="stable")); x = p; c = 0
    while True:
        x = psi[x]; c += 1
        if x == p: return c == len(L)

def ref_walk(L, p):
    Lb = np.frombuffer(L, dtype=np.uint8); psi = np.argsort(Lb, kind="stable"); F = Lb[psi]
    out = []; x = p
    for _ in range(len(L)):
        out.append(int(F[x])); x = psi[x]
    return bytes(out)

found = None
for n in range(3, 9):
    for t in itertools.product(b"abc", repeat=n):
        t = bytes(t)
        L, p, o = bwt(t)
        if not single_cycle(L, p): continue
        psi = list(np.argsort(np.frombuffer(L, dtype=np.uint8), kind="stable"))
        if pieces(psi) < runs(L):
            found = (t, L, p, psi); break
    if found: break
t, L, p, psi = found
print(f"(a) T={t!r} L={L!r} p={p} r={runs(L)} p_psi={pieces(psi)} psi={psi} single_cycle=True decode_ok={ref_walk(L,p)==t}")

t = b"b,d,ab,c,ab,e,a"
L, p, o = bwt(t)
X = [i for i in range(len(L)) if L[i] == ord(",") or i == p]
pos = [o[i] for i in X]; st = sorted(pos)
nxt = {s: (st[k + 1] if k + 1 < len(st) else len(t)) for k, s in enumerate(st)}
words = [t[s:nxt[s]] for s in pos]
print(f"(b) T={t!r} single_cycle={single_cycle(L,p)} X-rank order words={words} -> 'ab,' rows at X-ranks "
      f"{[q for q,w in enumerate(words) if w==b'ab,']}, wrap word 'a' at X-rank {words.index(b'a')}")

L, p = b"bbaa", 0
print(f"(c) L={L!r} p={p}: single_cycle={single_cycle(L,p)}; n-step walk from p = {ref_walk(L,p)!r} (bzip2/Open output; "
      f"bwt('abab') = {bwt(b'abab')[:2]})")
