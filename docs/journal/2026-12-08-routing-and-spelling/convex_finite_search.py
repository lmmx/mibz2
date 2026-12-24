"""14:01Z checks: G(A^d)=2d-1 for min(2,#1); exhaustive comparison of bounded |chi| (binary, 3-state DFAs, 2 colours, 0<1) against the ordered partially-ordered-automaton criterion."""

import itertools

# 1. min(2,#1) on complete floors: G(A^d) = 2d-1
for d in range(2, 11):
    v = [min(2, bin(r).count("1")) for r in range(2**d)]
    G = 1 + sum(v[i] != v[i + 1] for i in range(len(v) - 1))
    assert G == 2 * d - 1, (d, G)
print("min(2,#1): G(A^d)=2d-1 for d=2..10")


def words(k, d):
    out = [()]
    for L in range(1, d + 1):
        out += list(itertools.product(range(k), repeat=L))
    out.sort()
    return out


def G(fam, f):
    v = [f(w) for w in fam]
    return 1 + sum(v[i] != v[i + 1] for i in range(len(v) - 1))


# 2. Search: binary, 3-state complete DFAs from state 0, 2-colourings. Bounded G(A^{<=d})?
W8, W13 = words(2, 8), words(2, 13)


def run(T, w, q=0):
    for a in w:
        q = T[q][a]
    return q


def minimal(T, col):
    reach = {0}
    st = [0]
    while st:
        q = st.pop()
        for a in (0, 1):
            r = T[q][a]
            if r not in reach:
                reach.add(r)
                st.append(r)
    part = {q: col[q] for q in reach}
    while True:
        sig = {q: (part[q], part[T[q][0]], part[T[q][1]]) for q in reach}
        ids = {s: i for i, s in enumerate(sorted(set(sig.values())))}
        new = {q: ids[sig[q]] for q in reach}
        if len(set(new.values())) == len(set(part.values())):
            break
        part = new
    cls = sorted(set(part.values()))
    rep = {c: min(q for q in reach if part[q] == c) for c in cls}
    MT = {c: (part[T[rep[c]][0]], part[T[rep[c]][1]]) for c in cls}
    MC = {c: col[rep[c]] for c in cls}
    return part[0], MT, MC


def cone(MT, q):
    s = {q}
    st = [q]
    while st:
        p = st.pop()
        for r in MT[p]:
            if r not in s:
                s.add(r)
                st.append(r)
    return s


def predicate(T, col):
    q0, MT, MC = minimal(T, col)
    # po: no cycles other than self-loops
    for q in MT:
        for r in cone(MT, q):
            if r != q and q in cone(MT, r):
                return False, "cycle"
    # ordered: no state with a loop on the larger letter 1 whose 0-successor cone has another colour
    for q in MT:
        if MT[q][1] == q and MT[q][0] != q and any(MC[r] != MC[q] for r in cone(MT, MT[q][0])):
            return False, "order"
    return True, ""


def lastcol(MT, MC, r):
    seen = []
    while r not in seen:
        seen.append(r)
        r = MT[r][1]
    return MC[r]


def pred2(T, col):
    q0, MT, MC = minimal(T, col)
    for q in MT:
        for r in cone(MT, q):
            if r != q and q in cone(MT, r):
                return False
    for q in MT:
        l0, l1 = MT[q][0] == q, MT[q][1] == q
        if l1 and not l0 and any(MC[r] != MC[q] for r in cone(MT, MT[q][0])):
            return False
        if l0 and not l1:
            r = MT[q][1]
            if MC[r] != lastcol(MT, MC, r):
                return False
    return True


agree = dis = 0
nb = 0
for tab in itertools.product(range(3), repeat=6):
    T = [tab[0:2], tab[2:4], tab[4:6]]
    for col in itertools.product((0, 1), repeat=3):
        f = lambda w: col[run(T, w)]
        b = G(W8, f) == G(W13, f)
        nb += b
        if b == pred2(T, col):
            agree += 1
        else:
            dis += 1
print("bounded", nb, "agree", agree, "disagree", dis)
