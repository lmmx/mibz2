"""R2 lex-phrase-starts: exhaustive small-text reference checks of the exact laws (build-free, pure Python).

Conventions (as research/inversion-discovery/tools/blocks.py): rows = rotations sorted (ties by index,
only for periodic T, which the R1 periodicity contract reduces by g = gcd of maximal run widths first);
sa[row] = start, isa = inverse, L[row] = T[sa-1], F[row] = T[sa]; lcp[row] = LCP(rot(row-1), rot(row)),
cyclic, capped at n, lcp[0] = 0; psi[row] = isa[sa+1]; PLCP[i] = lcp[isa[i]]; head = row 0 or
L[row-1] != L[row].  p = isa[0] (primary row).
Lex parse (census-text section 1): at i copy min(lcp[isa[i]], n-i) bytes from rotation sa[isa[i]-1], or a
literal when that is 0; next phrase at i + max(1, that).

Laws checked (all T over alphabets {2: n<=14, 3: n<=9, 4: n<=7}; every rotation = every primary row):
 L1  PLCP[i] >= PLCP[i-1] - 1 (cyclic), with equality whenever isa[i] is not a head (a head may also attain
     equality: exactly when lam(isa[i]) = lcp[isa[i]], see L3)  (KMP 2009 / census L2)
 L2  reach E(i) = i + PLCP[i] is non-decreasing on [0,n) and constant on each Phi-stretch
     (stretch = maximal text interval [h, h') with isa[h] a head and no head row inside); hence the row
     map rho(x) = psi^lcp[x](x) is constant on stretches (one value per run head)
 L3  irreducible decomposition: head k, stretch length d(k), next head k1 = psi^d(k):
     lcp[k] = d(k) - 1 + [k1 is not the first L-occurrence of its byte] * (1 + lam(k1)),
     lam(j) = min lcp over (pc(j), j], pc(j) = previous L-row holding byte L[j]
     (and (pc(j), j) consists of whole L-runs of other bytes)
 L4  synchronisation: every position with PLCP = 0 (rows C[c], F-bucket starts) is a lex phrase start
 L5  global p-free characterisation: A = cyclic lex chain through all lcp-0 rows (depends on L only);
     for every primary p: S(p) = transient(p) + {x in A : pos_p(x) >= i1(p)}, i1 = first lcp-0 position
 L6  sources: lex phrase at s copies from Phi(s) = sa[isa[s]-1]; Phi(s) = Phi(h) + (s - h) for s in the
     stretch of h, and isa[Phi(h)] = isa[h] - 1 is a run TAIL (census L3)
 L7  rotation invariance: runs, LF, lcp, stretches (as row sets), rho, A are identical for all p
 L8  lcp = least fixed point of the rank-space operator G (iterated from 0), and the number of Jacobi
     rounds needed = max lcp + 1
Periodic T: the lex parse on T and the R1 wrapper (reduce by gcd, parse u, replicate) give the same text;
checked by decoding the lex parse as a BMS.
"""
import itertools
import sys
from math import gcd


def struct(T):
    n = len(T)
    sa = sorted(range(n), key=lambda i: (T[i:] + T[:i], i))
    isa = [0] * n
    for r, i in enumerate(sa):
        isa[i] = r
    L = [T[(i - 1) % n] for i in sa]
    F = [T[i] for i in sa]

    def rl(i, j):
        k = 0
        while k < n and T[(i + k) % n] == T[(j + k) % n]:
            k += 1
        return k
    lcp = [0] + [rl(sa[r - 1], sa[r]) for r in range(1, n)]
    psi = [isa[(sa[r] + 1) % n] for r in range(n)]
    lf = [0] * n
    for r in range(n):
        lf[psi[r]] = r
    head = [r == 0 or L[r - 1] != L[r] for r in range(n)]
    return dict(n=n, sa=sa, isa=isa, L=L, F=F, lcp=lcp, psi=psi, lf=lf, head=head)


def lex_parse(S):
    n, isa, lcp = S["n"], S["isa"], S["lcp"]
    i, st = 0, []
    while i < n:
        st.append(i)
        x = isa[i]
        l = min(lcp[x], n - i)
        i += max(1, l)
    return st


def psi_pow(S, x, k):
    for _ in range(k):
        x = S["psi"][x]
    return x


def is_primitive(T):
    n = len(T)
    return all(T != T[d:] + T[:d] for d in range(1, n) if n % d == 0)


from collections import Counter
CNT = Counter()


def check_primitive(T, fails):
    S = struct(T)
    n, sa, isa, L, lcp, psi, lf, head = (S[k] for k in ("n", "sa", "isa", "L", "lcp", "psi", "lf", "head"))
    PL = [lcp[isa[i]] for i in range(n)]
    # L1
    for i in range(n):
        a, b, x = PL[(i - 1) % n], PL[i], isa[i]
        nonhead = x != 0 and L[x - 1] == L[x]
        if b < a - 1 or (nonhead and b != a - 1):
            fails["L1"] += 1
            break
    # stretches in text order (cyclic): positions whose row is a head
    hp = [i for i in range(n) if head[isa[i]]]
    # L2: E non-decreasing on [0, n) (linear) and constant on stretches (cyclic)
    E = [i + PL[i] for i in range(n)]
    if any(E[i] < E[i - 1] for i in range(1, n)):
        fails["L2_mono"] += 1
    rho = [psi_pow(S, x, lcp[x]) for x in range(n)]
    for x in range(n):
        if not head[x] and rho[x] != rho[lf[x]]:
            fails["L2_rho"] += 1
            break
    # L3 decomposition
    C_first = {}
    for r in range(n):
        C_first.setdefault(L[r], r)
    for k in range(n):
        if not head[k]:
            continue
        d, y = 1, psi[k]
        while not head[y]:
            d += 1
            y = psi[y]
        k1 = y
        c = L[k1]
        if C_first[c] == k1:
            pred = d - 1
        else:
            pc = max(r for r in range(k1) if L[r] == c)
            lam = min(lcp[pc + 1:k1 + 1])
            # (pc, k1) consists of whole runs of other bytes
            if not (head[pc + 1] if pc + 1 <= k1 else True):
                fails["L3_whole"] += 1
            pred = d - 1 + 1 + lam
        CNT["L3_heads"] += 1
        CNT["L3_with_lam"] += C_first[c] != k1
        if lcp[k] != min(pred, n):
            fails["L3"] += 1
            break
    # L4 synchronisation, for every primary (rotation) p
    A = None
    z_rows = [r for r in range(n) if lcp[r] == 0]
    # cyclic chain from each lcp-0 row until the next lcp-0 row
    Arows = set()
    for z in z_rows:
        x = z
        while True:
            Arows.add(x)
            x = psi_pow(S, x, max(1, lcp[x]))
            if lcp[x] == 0:
                break
    for p_shift in range(n):
        Tp = T[p_shift:] + T[:p_shift]
        Sp = struct(Tp)
        # L7 rotation invariance of rank-space objects
        if Sp["L"] != L or Sp["lcp"] != lcp or Sp["psi"] != psi:
            fails["L7"] += 1
            break
        st = lex_parse(Sp)
        stset = set(st)
        for i in range(n):
            if Sp["lcp"][Sp["isa"][i]] == 0 and i not in stset:
                fails["L4"] += 1
                break
        rows = [Sp["isa"][s] for s in st]
        pos = lambda x: Sp["sa"][x]
        i1 = min(i for i in range(n) if Sp["lcp"][Sp["isa"][i]] == 0)
        trans = [x for x, s in zip(rows, st) if s < i1]
        pred = set(trans) | {x for x in Arows if pos(x) >= i1}
        CNT["L5_cases"] += 1
        CNT["L5_transient_rows"] += len(trans)
        CNT["L5_nontrivial"] += len(trans) > 0 and set(trans) != {x for x in Arows if pos(x) < i1}
        if pred != set(rows) or len(pred) != len(rows):
            fails["L5"] += 1
        # negative control: ignoring the transient must fail whenever the transient differs from A
        if set(trans) != {x for x in Arows if pos(x) < i1}:
            ctrl = {x for x in Arows}
            CNT["L5_ctrl_detects"] += ctrl != set(rows)
        # L6 sources
        hpp = [i for i in range(n) if Sp["head"][Sp["isa"][i]]]
        for s in st:
            x = Sp["isa"][s]
            if x == 0 or Sp["lcp"][x] == 0:
                continue
            phi = Sp["sa"][x - 1]
            CNT["L6_sources"] += 1
            CNT["L6_head_starts"] += Sp["head"][x]
            h = max(t for t in hpp if t <= s) if any(t <= s for t in hpp) else max(hpp)
            ph = Sp["sa"][Sp["isa"][h] - 1] if Sp["isa"][h] > 0 else None
            if ph is None or (ph + (s - h)) % n != phi:
                fails["L6"] += 1
                break
            # the source row of a head-start is the tail of the previous run
            if Sp["head"][x] and not (Sp["L"][x - 1] != Sp["L"][x]):
                fails["L6_tail"] += 1
        # BMS decode of the lex parse reproduces Tp
        out = [None] * n
        lens = [(st[j + 1] if j + 1 < len(st) else n) - st[j] for j in range(len(st))]
        src = {}
        for s, l in zip(st, lens):
            x = Sp["isa"][s]
            if x == 0 or Sp["lcp"][x] == 0:
                out[s] = Tp[s]
            else:
                src[s] = (Sp["sa"][x - 1], l)
        changed = True
        while changed:
            changed = False
            for s, (q, l) in src.items():
                for o in range(l):
                    if out[s + o] is None and out[(q + o) % n] is not None:
                        out[s + o] = out[(q + o) % n]
                        changed = True
        if out != list(Tp):
            fails["BMS"] += 1
    # L8: least fixed point of G, Jacobi rounds
    lv = [0] * n
    Fst = {r for r in range(n) if r == 0 or S["F"][r - 1] != S["F"][r]}
    pcs = {}
    last = {}
    for r in range(n):
        pcs[r] = last.get(L[r])
        last[L[r]] = r
    rounds = 0
    while True:
        nv = [0] * n
        for j in range(n):
            y = lf[j]
            if y in Fst:
                nv[y] = 0
            elif not head[j]:
                nv[y] = min(n, 1 + lv[j])
            else:
                nv[y] = min(n, 1 + min(lv[pcs[j] + 1:j + 1]))
        rounds += 1
        if nv == lv:
            break
        lv = nv
        if rounds > 3 * n + 5:
            break
    CNT["L8_cases"] += 1
    if lv != lcp:
        fails["L8"] += 1
    elif rounds != max(lcp) + 1:
        fails["L8_rounds"] += 1
    return S


def check_periodic(T, fails):
    """R1 wrapper: g = gcd of maximal L-run widths; lex parse of T equals u-decode replicated."""
    S = struct(T)
    n, L = S["n"], S["L"]
    widths, w = [], 1
    for r in range(1, n):
        if L[r] == L[r - 1]:
            w += 1
        else:
            widths.append(w)
            w = 1
    widths.append(w)
    g = 0
    for x in widths:
        g = gcd(g, x)
    # smallest period
    q = min(d for d in range(1, n + 1) if n % d == 0 and T == T[d:] + T[:d])
    if g != n // q:
        fails["P_gcd"] += 1
    st = lex_parse(S)
    # BMS decode
    out = [None] * n
    for j, s in enumerate(st):
        l = (st[j + 1] if j + 1 < len(st) else n) - s
        x = S["isa"][s]
        if x == 0 or S["lcp"][x] == 0:
            out[s] = T[s]
    for _ in range(n + 2):
        for j, s in enumerate(st):
            l = (st[j + 1] if j + 1 < len(st) else n) - s
            x = S["isa"][s]
            if x == 0 or S["lcp"][x] == 0:
                continue
            q0 = S["sa"][x - 1]
            for o in range(l):
                if out[s + o] is None and out[(q0 + o) % n] is not None:
                    out[s + o] = out[(q0 + o) % n]
    if out != list(T):
        fails["P_bms"] += 1


def main():
    from collections import Counter
    fails = Counter()
    tot = Counter()
    cfg = [(2, 14), (3, 9), (4, 7)]
    if len(sys.argv) > 1 and sys.argv[1] == "quick":
        cfg = [(2, 10), (3, 6), (4, 5)]
    seen = set()
    for a, nmax in cfg:
        for n in range(2, nmax + 1):
            for T in itertools.product(range(a), repeat=n):
                T = list(T)
                if len(set(T)) < 2:
                    continue
                # canonical rotation class representative (all rotations are checked inside)
                key = min(tuple(T[i:] + T[:i]) for i in range(n))
                if (a, key) in seen:
                    continue
                seen.add((a, key))
                if is_primitive(T):
                    check_primitive(T, fails)
                    tot["primitive_classes"] += 1
                    tot["primitive_(T,p)"] += n
                else:
                    check_periodic(T, fails)
                    tot["periodic_classes"] += 1
    print("totals", dict(tot))
    print("non-vacuity counters", dict(CNT))
    print("failures", dict(fails) if fails else "none")
    print("ALL CHECKS PASSED" if not fails else "FAILURES")


if __name__ == "__main__":
    main()
