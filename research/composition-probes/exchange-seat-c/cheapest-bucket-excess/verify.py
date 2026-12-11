"""Verification of Theorem 1 (cost(a) <= k_a + k_c + 2) and cheapest-bucket excess census.

Checks four independent components:
1. Constructive zero-error reader `acb_reader` proving cost <= k_a + k_c + 2 from any
   primary in bucket `a`: verified exhaustively on all 24,253 primitive ternary columns
   of lengths n = 3..11 (84,424 column/primary checks) and on 1,000+ random single-cycle
   a_c = 0 columns up to length 150.
2. Exact tightness at n = 12: inclusion-minimal 2-column witness (`babccabbccbb`,
   `baccbabbccbb`) with K = (2, 4, 2) and primary 0 in cheapest bucket `a`, verified by
   both an independent exact minimax solver and Seat B's `affordable`.
3. Exact cheapest-bucket minimax census: exhaustive across all primitive ternary columns
   n = 6..13 (where k_3 - k_2 >= 2 at n = 12..13) and complete across maximal-spread
   run vectors (2, 5, 2) [n = 12..16], (3, 3, 6), (6, 3, 3) [n = 13..15], and
   (3, 7, 3) [n = 14..16].
4. Forward-successor asymmetry in (c, a, b): concrete single-cycle family where naive
   `c -> b -> a` bridge distance grows linearly (3, 4, 6 at r = 2, 4, 6) while
   backward-then-forward complement-split still achieves excess 1..2.
"""
from collections import defaultdict, deque
from functools import cache
from itertools import combinations, product
from pathlib import Path
from runpy import run_path
import random


SEAT_B_ORACLE = Path(__file__).resolve().parents[2] / "ternary-bucket-reachability/check.py"


def is_single_cycle(word: str) -> bool:
    n = len(word)
    psi = sorted(range(n), key=word.__getitem__)
    x = 0
    for step in range(n):
        x = psi[x]
        if x == 0:
            return step == n - 1
    return False


def run_counts(word: str):
    rc = {"a": 0, "b": 0, "c": 0}
    prev = None
    for ch in word:
        if ch != prev:
            rc[ch] += 1
            prev = ch
    return (rc["a"], rc["b"], rc["c"])


def make_records(word: str):
    n = len(word)
    first = "".join(sorted(word))
    psi = sorted(range(n), key=word.__getitem__)
    recs = [None] * n
    offers = {}
    masks = [0] * n
    runs = []
    run_id = [0] * n
    i = 0
    while i < n:
        ch = first[i]
        j = i + 1
        while j < n and first[j] == ch and psi[j] == psi[j - 1] + 1:
            j += 1
        rec = (i, j, psi[i])
        succ = j if j < n and first[j] == ch else first.index(ch)
        rid = len(runs)
        runs.append((ch, i, j, psi[i], succ))
        off = (succ, *range(psi[i], psi[i] + (j - i)))
        offers[rec] = off
        mask = 0
        for y in off:
            mask |= 1 << y
        for x in range(i, j):
            recs[x] = rec
            masks[x] = mask
            run_id[x] = rid
        i = j
    return first, recs, offers, masks, runs, run_id


# ---------------------------------------------------------------------------
# Part 1: Explicit zero-error reader `acb_reader` (Theorem 1: <= k_a + k_c + 2)
# ---------------------------------------------------------------------------

def acb_reader(word: str, primary: int):
    """Reconstruct any primitive ternary column from any primary in bucket `a`
    in at most k_a + k_c + 2 paid legal one-step record queries."""
    n = len(word)
    A, B, C = word.count("a"), word.count("b"), word.count("c")
    ka, kb, kc = run_counts(word)
    first, recs, offers, _, _, _ = make_records(word)
    assert 0 <= primary < A

    elig = {primary}
    queried = set()
    known = [None] * n
    calls = 0

    def query(rank: int):
        nonlocal calls
        assert rank in elig
        rec = recs[rank]
        if rec in queried:
            return rec
        queried.add(rec)
        calls += 1
        lo, hi, src = rec
        ch = first[lo]
        for pos in range(src, src + (hi - lo)):
            known[pos] = ch
        for y in offers[rec]:
            elig.add(y)
        return rec

    # Phase 1: enumerate all k_a runs of `a` (exact cost: k_a calls).
    x = primary
    a_seen = 0
    while a_seen < A:
        lo, hi, _ = query(x)
        a_seen += hi - lo
        x = hi if hi < A else 0

    # Fast path: if any a-run landed in I_c = [A + B, n), enumerate `c` directly.
    c_elig = [y for y in elig if y >= A + B]
    if c_elig:
        x = c_elig[0]
        c_seen = 0
        while c_seen < C:
            lo, hi, _ = query(x)
            c_seen += hi - lo
            x = hi if hi < n else A + B
        for i in range(n):
            if known[i] is None:
                known[i] = "b"
        assert "".join(known) == word
        return calls, calls - (ka + kc), "direct"

    # Otherwise a_c == 0: P_max in [A, A + B), L[n - 1] == b.
    p_max = max(i for i in range(n) if known[i] == "a")
    assert A <= p_max < A + B and p_max in elig

    # Phase 2: walk forward in `b` from rank P_max to the end of `b` (rank A + B - 1).
    x = p_max
    q1 = None
    while True:
        lo, hi, src = query(x)
        if q1 is None:
            q1 = src
        if hi == A + B:
            break
        x = hi

    # Single-cycle implies c_1 >= 1 (otherwise [0, P_max + 1) is a closed psi-invariant set),
    # hence P_max - A = b_1 + c_1 - 1 >= b_1 and Q = q1 > P_max ALWAYS.
    assert q1 > p_max
    Q = q1
    c_post = 0
    for i in range(Q, n):
        if known[i] is None:
            known[i] = "c"
            c_post += 1
    c_pre = C - c_post
    assert c_pre >= 1 and (n - 1) in elig

    # Phase 3: read only the c-runs in L[0:Q) via rank n - 1 -> wrap to A + B.
    if c_post == 0:
        tag = "split-cpost0"
        x = n - 1
        c_seen = 0
        while c_seen < C:
            lo, hi, _ = query(x)
            c_seen += hi - lo
            x = hi if hi < n else A + B
    else:
        tag = "split"
        lo, hi, _ = query(n - 1)
        assert hi == n
        x = A + B
        c_seen = 0
        while c_seen < c_pre:
            lo, hi, _ = query(x)
            c_seen += hi - lo
            x = hi

    for i in range(n):
        if known[i] is None:
            known[i] = "b"
    assert "".join(known) == word
    return calls, calls - (ka + kc), tag


def verify_theorem1():
    print("=== Part 1: Theorem 1 constructive verification (cost(a) <= k_a + k_c + 2) ===")
    total_cols = 0
    total_checks = 0
    max_gap = -99
    branch_counts = defaultdict(int)
    for n in range(3, 12):
        for tup in product("abc", repeat=n):
            if "a" not in tup or "b" not in tup or "c" not in tup:
                continue
            w = "".join(tup)
            if not is_single_cycle(w):
                continue
            total_cols += 1
            A = w.count("a")
            for p in range(A):
                _, gap, tag = acb_reader(w, p)
                assert gap <= 2, f"violation on {w} p={p}: gap={gap}"
                if gap > max_gap:
                    max_gap = gap
                branch_counts[tag] += 1
                total_checks += 1
    print(f"Exhaustive n=3..11: {total_cols} primitive ternary columns, {total_checks} (col, a-primary) checks")
    print(f"  0 mismatches, max(calls - (k_a + k_c)) = {max_gap}, branches = {dict(sorted(branch_counts.items()))}")

    # Larger random single-cycle a_c == 0 stress test (including c_1 == 0 and c_1 >= 1).
    rng = random.Random(20261211)
    rand_tested = 0
    rand_max = -99
    rand_branches = defaultdict(int)
    for trial in range(40000):
        m_ab = rng.randint(0, 14)
        m_ac = 0 if trial % 5 == 0 else rng.randint(1, 14)
        m_bc = rng.randint(1, 14)
        m_ba = m_ab + m_ac
        m_cb = m_ac + m_bc
        if m_ba == 0:
            continue
        sA = ["a"] * rng.randint(1, 25) + ["b"] * m_ab + ["c"] * m_ac
        sB = ["a"] * m_ba + ["b"] * rng.randint(1, 25) + ["c"] * m_bc
        sC = ["b"] * m_cb + ["c"] * rng.randint(1, 25)
        rng.shuffle(sA)
        rng.shuffle(sB)
        rng.shuffle(sC)
        w = "".join(sA + sB + sC)
        if not is_single_cycle(w):
            continue
        A = w.count("a")
        _, gap, tag = acb_reader(w, rng.randrange(A))
        assert gap <= 2, f"violation on {w}: gap={gap}"
        rand_max = max(rand_max, gap)
        rand_branches[tag] += 1
        rand_tested += 1
        if rand_tested >= 1000:
            break
    print(f"Random large a_c=0 single cycles (n up to ~150): {rand_tested} columns tested")
    print(f"  0 mismatches, max(calls - (k_a + k_c)) = {rand_max}, branches = {dict(sorted(rand_branches.items()))}")
    print()


# ---------------------------------------------------------------------------
# Exact minimax solver
# ---------------------------------------------------------------------------

def exact_affordable(cols, primary: int, limit: int) -> bool:
    recs_list = []
    masks_list = []
    for w in cols:
        _, r, _, m, _, _ = make_records(w)
        recs_list.append(r)
        masks_list.append(m)
    all_pool = (1 << len(cols)) - 1
    init_elig = 1 << primary

    @cache
    def fits(pool: int, elig: int, depth: int) -> bool:
        if pool.bit_count() <= 1:
            return True
        if depth == 0:
            return False
        e = elig
        opts = []
        while e:
            lsb = e & -e
            x = lsb.bit_length() - 1
            e ^= lsb
            groups = defaultdict(list)
            p = pool
            while p:
                plsb = p & -p
                i = plsb.bit_length() - 1
                p ^= plsb
                groups[recs_list[i][x]].append(i)
            children = []
            useful = False
            max_sz = 0
            for idxs in groups.values():
                sub = 0
                for i in idxs:
                    sub |= 1 << i
                ne = elig | masks_list[idxs[0]][x]
                if len(groups) > 1 or ne != elig:
                    useful = True
                if len(idxs) > max_sz:
                    max_sz = len(idxs)
                children.append((sub, ne, len(idxs)))
            if not useful:
                continue
            children.sort(key=lambda c: -c[2])
            opts.append((max_sz, -len(children), children))
        opts.sort(key=lambda o: (o[0], o[1]))
        for _, _, children in opts:
            if all(fits(sub, ne, depth - 1) for sub, ne, _ in children):
                return True
        return False

    return fits(all_pool, init_elig, limit)


# ---------------------------------------------------------------------------
# Part 2: Exact tightness witness at n = 12 (cheapest bucket `a`)
# ---------------------------------------------------------------------------

def verify_tightness():
    print("=== Part 2: Exact tightness witness at n = 12 (cheapest bucket `a`) ===")
    pair = ("babccabbccbb", "baccbabbccbb")
    for w in pair:
        assert is_single_cycle(w)
        assert (w.count("a"), w.count("b"), w.count("c")) == (2, 6, 4)
        assert run_counts(w) == (2, 4, 2)
    # Cross-check with both our independent solver and Seat B's `affordable`
    assert not exact_affordable(pair, 0, 5)
    assert exact_affordable(pair, 0, 6)
    tbr = run_path(str(SEAT_B_ORACLE))
    prepped = [tbr["prepare"](w) for w in pair]
    first = prepped[0][0]
    cands_5 = [(p[1], 5, p[3][0]) for p in prepped]
    cands_6 = [(p[1], 6, p[3][0]) for p in prepped]
    assert not tbr["affordable"](first, cands_5, {0}, set(), 0)
    assert tbr["affordable"](first, cands_6, {0}, set(), 0)
    # Also check acb_reader on both columns
    c0, g0, _ = acb_reader(pair[0], 0)
    c1, g1, _ = acb_reader(pair[1], 0)
    assert c0 == 6 and c1 == 6 and g0 == 2 and g1 == 2
    print(f"Pair {pair}: H=(2,6,4), K=(2,4,2), primary=0 (in cheapest bucket `a`, budget=4)")
    print("  Independent exact minimax: 6 (excess +2); Seat B `affordable`: 6 (excess +2); acb_reader: 6")
    print()


# ---------------------------------------------------------------------------
# Part 3: Exhaustive & maximal-spread cheapest-bucket excess census
# ---------------------------------------------------------------------------

def run_orders(rc):
    ka, kb, kc = rc
    tot = ka + kb + kc
    out = []

    def bt(seq, ca, cb, cc):
        if len(seq) == tot:
            out.append("".join(seq))
            return
        last = seq[-1] if seq else ""
        if ca and last != "a":
            bt(seq + ["a"], ca - 1, cb, cc)
        if cb and last != "b":
            bt(seq + ["b"], ca, cb - 1, cc)
        if cc and last != "c":
            bt(seq + ["c"], ca, cb, cc - 1)

    bt([], ka, kb, kc)
    return [o for o in out if o[0] != "a" and o[-1] != "c"]


def compositions(n, k):
    for cuts in combinations(range(1, n), k - 1):
        prev = 0
        res = []
        for c in cuts:
            res.append(c - prev)
            prev = c
        res.append(n - prev)
        yield res


def verify_census():
    print("=== Part 3: Exact cheapest-bucket minimax census ===")
    # 3a) Exhaustive n = 6..13 (filter k3 - k2 >= 2 at n = 12..13 since Seat A's bound caps <= k3 - k2)
    for n in range(6, 14):
        classes = defaultdict(list)
        for tup in product("abc", repeat=n):
            if "a" not in tup or "b" not in tup or "c" not in tup:
                continue
            w = "".join(tup)
            if not is_single_cycle(w):
                continue
            rc = run_counts(w)
            s_rc = sorted(rc)
            if n >= 12 and s_rc[2] - s_rc[1] < 2:
                continue
            hist = (w.count("a"), w.count("b"), w.count("c"))
            classes[(hist, rc)].append(w)
        max_ex = 0 if n < 12 else 1
        hits_ge2 = []
        checked = 0
        for (hist, rc), cols in classes.items():
            if len(cols) <= 1:
                continue
            s_rc = sorted(rc)
            budget = s_rc[0] + s_rc[1]
            k1 = s_rc[0]
            if s_rc[2] - s_rc[1] < max(1, max_ex):
                continue
            a, b, _ = hist
            for p in range(n):
                lidx = 0 if p < a else (1 if p < a + b else 2)
                if rc[lidx] != k1:
                    continue
                checked += 1
                if n >= 12:
                    if not exact_affordable(cols, p, budget + 1):
                        d = budget + 2
                        while not exact_affordable(cols, p, d):
                            d += 1
                        ex = d - budget
                        max_ex = max(max_ex, ex)
                        hits_ge2.append((hist, rc, p, "abc"[lidx], d, budget, ex, len(cols)))
                else:
                    if not exact_affordable(cols, p, budget + max_ex):
                        d = budget + max_ex + 1
                        while not exact_affordable(cols, p, d):
                            d += 1
                        max_ex = d - budget
                        if max_ex >= 2:
                            hits_ge2.append((hist, rc, p, "abc"[lidx], d, budget, max_ex, len(cols)))
        tag = "(all classes)" if n < 12 else "(all classes with k3-k2>=2)"
        print(f"  n={n:2d} {tag:28s}: classes={len(classes):4d}, cheap primaries checked={checked:4d}, max excess={max_ex}, ex>=2 hits={len(hits_ge2)}")
        for h in hits_ge2:
            print(f"    hit: H={h[0]}, K={h[1]}, primary={h[2]} (bucket {h[3]}), cost={h[4]}, budget={h[5]}, excess=+{h[6]}, cols={h[7]}")

    # 3b) Complete scan over maximal-spread run vectors where k3 - k2 >= 3
    print("Maximal-spread run vectors (k3 - k2 >= 3):")
    for rc, ns in [
        ((2, 5, 2), (12, 13, 14, 15, 16)),
        ((3, 3, 6), (13, 14, 15)),
        ((6, 3, 3), (13, 14, 15)),
        ((3, 7, 3), (14, 15, 16)),
    ]:
        orders = run_orders(rc)
        s_rc = sorted(rc)
        budget = s_rc[0] + s_rc[1]
        k1 = s_rc[0]
        ceiling = s_rc[2] - s_rc[1]
        for n in ns:
            classes = defaultdict(list)
            for order in orders:
                for widths in compositions(n, len(order)):
                    w = "".join(ch * l for ch, l in zip(order, widths))
                    if is_single_cycle(w):
                        hist = (w.count("a"), w.count("b"), w.count("c"))
                        classes[hist].append(w)
            ex2_buckets = defaultdict(int)
            ex3_count = 0
            for hist, cols in classes.items():
                if len(cols) <= 1:
                    continue
                a, b, _ = hist
                for p in range(n):
                    lidx = 0 if p < a else (1 if p < a + b else 2)
                    if rc[lidx] != k1:
                        continue
                    if not exact_affordable(cols, p, budget + 1):
                        if not exact_affordable(cols, p, budget + 2):
                            ex3_count += 1
                        else:
                            ex2_buckets["abc"[lidx]] += 1
            print(f"  K={rc} (ceiling={ceiling}), n={n:2d}: classes={len(classes):3d}, ex==2 by bucket={dict(ex2_buckets)}, ex>=3={ex3_count}")
            assert ex3_count == 0
    print()


# ---------------------------------------------------------------------------
# Part 4: Forward-successor asymmetry in (c, a, b)
# ---------------------------------------------------------------------------

def verify_cab_asymmetry():
    print("=== Part 4: Forward-successor asymmetry in (c, a, b) ===")
    for r in (2, 4, 6):
        L1 = "b" * 3 + "a" * 3 + ("a" + "b" * (2 * r + 2)) * r
        mid = "c" * r + "a" * r
        Ic = ("c" * (r + 2) + "b") * r
        w = L1 + mid + Ic
        assert is_single_cycle(w)
        n = len(w)
        A, B, C = w.count("a"), w.count("b"), w.count("c")
        ka, kb, kc = run_counts(w)
        first, recs, offers, _, runs, run_id = make_records(w)
        assert not any(w[p] == "c" for p in range(A))
        # Shortest b-run path from all c-offered ranks to any b-run offering an a-rank:
        start_b = {run_id[p] for p in range(A, A + B) if w[p] == "c"}
        target_b = {rid for rid, (ch, lo, hi, src, succ) in enumerate(runs)
                    if ch == "b" and src < A}
        q = deque((rid, 1) for rid in start_b)
        seen = set(start_b)
        dist = None
        while q:
            u, d = q.popleft()
            if u in target_b:
                dist = d
                break
            ch, lo, hi, src, succ = runs[u]
            nbrs = {run_id[succ]}
            for pos in range(max(src, A), min(src + (hi - lo), A + B)):
                nbrs.add(run_id[pos])
            for v in nbrs:
                if v not in seen:
                    seen.add(v)
                    q.append((v, d + 1))

        # Backward-then-forward complement-split reader on w:
        elig = {A + B}
        queried = set()
        known = [None] * n
        calls = 0

        def query(rank):
            nonlocal calls
            assert rank in elig
            rec = recs[rank]
            if rec in queried:
                return rec
            queried.add(rec)
            calls += 1
            lo, hi, src = rec
            ch = first[lo]
            for pos in range(src, src + (hi - lo)):
                known[pos] = ch
            for y in offers[rec]:
                elig.add(y)
            return rec

        # Enumerate c
        x = A + B
        c_seen = 0
        while c_seen < C:
            lo, hi, _ = query(x)
            c_seen += hi - lo
            x = hi if hi < n else A + B
        p_min = min(i for i in range(n) if known[i] == "c")
        lo0, hi0, src0 = query(p_min)
        cur_lo, cur_hi, cur_src = lo0, hi0, src0
        while cur_src >= A:
            cur_lo, cur_hi, cur_src = query(cur_src)
        Q = cur_src
        # Fill forward in b across [Q, p_min)
        x = cur_hi
        while x < hi0:
            lo, hi, _ = query(x)
            x = hi
        for i in range(Q, p_min):
            if known[i] is None:
                known[i] = "a"
        # Read remaining unknown a-runs outside [Q, p_min)
        a_unk_count = A - sum(1 for i in range(Q, p_min) if known[i] == "a")
        # Start from highest eligible a-rank (lands in L[p_min:n) here)
        x = max(y for y in elig if y < A)
        a_seen = 0
        while a_seen < a_unk_count:
            lo, hi, src = query(x)
            if src < Q or src >= p_min:
                a_seen += hi - lo
            x = hi if hi < A else 0
        for i in range(n):
            if known[i] is None:
                known[i] = "b"
        assert "".join(known) == w
        print(f"  r={r}: n={n:3d}, K={(ka, kb, kc)}, naive dist(c->b->a)={dist}, complement-split calls={calls} (excess={calls - (kc + ka):+d})")


if __name__ == "__main__":
    verify_theorem1()
    verify_tightness()
    verify_census()
    verify_cab_asymmetry()
