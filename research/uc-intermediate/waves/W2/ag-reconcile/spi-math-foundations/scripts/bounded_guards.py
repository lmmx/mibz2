"""Bounded exhaustive checks of two laws the checkpoint's Lean file states only by instance:
(A) psi-cover soundness: for every L over a small alphabet, every p < n and every separator byte c,
    (taken == V and rawSum == n)  <=>  psi is a single cycle (W2 guards: chase taken == V; sum w*rawlen == n).
(B) G1* sufficiency (W2 spi-consumer s3.1): if the RLE1-encoded stream T has no run of >= 4 separator bytes,
    word-local unrle1 (words end at their first separator) concatenates to whole-stream unrle1.
    Also counts the cases with a run >= 4 where word-local decoding differs (G1* is necessary)."""
import itertools, sys

def psi_tab(L):
    n = len(L); order = sorted(range(n), key=lambda i: (L[i], i))  # stable: F-row j -> L-row order[j]
    F = [L[i] for i in order]; return F, order

def cover(L, p, c):
    n = len(L); F, psi = psi_tab(L)
    X = [x for x in range(n) if x == p or L[x] == c]; inX = set(X)
    def fr(x):
        cur = x
        for k in range(1, n + 1):
            cur = psi[cur]
            if cur in inX: return cur, k
        raise AssertionError("no return")
    raw = sum(fr(x)[1] for x in X)
    taken = 0; cur = p
    for _ in range(len(X)):
        taken += 1; cur = fr(cur)[0]
        if cur == p: break
    sc_cur = psi[p]; steps = 1
    while sc_cur != p: sc_cur = psi[sc_cur]; steps += 1
    return (taken == len(X) and raw == n), steps == n

bad = 0; tot = 0; acc = 0
for n in range(1, 8):
    for L in itertools.product(range(3), repeat=n):
        for p in range(n):
            for c in range(3):
                g, sc = cover(list(L), p, c); tot += 1; acc += g
                if g != sc: bad += 1; print("COVER MISMATCH", L, p, c, g, sc)
print(f"(A) alphabet 3, n<=7: cases {tot}, guard-accepts {acc}, mismatches {bad}")

def unrle1(bs):
    out = []; prev = None; run = 0
    for b in bs:
        if run == 4: out += [prev] * b; prev = None; run = 0
        elif run > 0 and b == prev: out.append(b); run += 1
        else: out.append(b); prev = b; run = 1
    return out

def words(T, c):
    w = []; cur = []
    for b in T:
        cur.append(b)
        if b == c: w.append(cur); cur = []
    if cur: w.append(cur)
    return w

C = 44; A = [97, 98, C, 2]
ok = 0; viol = 0; nec = 0; tot = 0
for n in range(1, 10):
    for T in itertools.product(A, repeat=n):
        T = list(T); tot += 1
        loc = sum((unrle1(w) for w in words(T, C)), []); whole = unrle1(T)
        run4 = any(T[i:i + 4] == [C] * 4 for i in range(len(T) - 3))
        if not run4:
            if loc == whole: ok += 1
            else: viol += 1; print("G1* VIOLATION", T)
        elif loc != whole: nec += 1
print(f"(B) alphabet {{a,b,',',0x02}}, n<=9: streams {tot}, no-run>=4 streams {ok + viol}, violations {viol}; run>=4 streams where word-local differs {nec}")
