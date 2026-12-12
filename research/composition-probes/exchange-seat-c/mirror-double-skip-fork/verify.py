"""Resolve the consecutive double-skip mirror-prefix question (2026-12-12-0051-seat-c-mirror-one-skip-depth4#1).

Proves:
  1. Universal upper bound: every consecutive double-skip (b_4 -> b_1, skipping b_2, b_3)
     reconstructs in <= k_c + k_a + 3 total calls (<= t + 4 post-descent calls) via an
     explicit deterministic reader, and in <= k_c + k_a + 2 (<= t + 3 post-descent calls)
     whenever b_3 is offered by b_4 (s_4 + w_4 > b_3.lo, automatic for r = 4), or
     s_3 > h - u_{r-1} (automatic for w_3 = 1), or h not in b_3.
  2. Sharpness (Unfilled Depth-5 / k_c + k_a + 3 Fork): an exact 2 x 3 = 6-column
     inclusion-minimal primitive Cartesian product FORK6 = {P1, P2} x {S1, S2, S3} at
     n = 59, H = (17, 30, 12), K = (6, 12, 6), t = 1, where:
       - All 12 c-primaries (47..58) produce the identical 10-call unfilled post-descent
         transcript (no premature filling of b_2 or b_3).
       - World 1 alone (P1 x {S1,S2,S3}) finishes in 3 more calls (13 = k_c + k_a + 1).
       - World 2 alone (P2 x {S1,S2,S3}) finishes in 3 more calls (13 = k_c + k_a + 1).
       - Together, FORK6 forces 5 more calls (15 = k_c + k_a + 3), a +2 adaptive fork
         penalty: decide(4, starts=eligible) == False, decide(5, starts=eligible) == True.
       - Cross-checked against Seat B's unmodified decide(), upstream prepare(), and an
         independent recursive adversary.
"""

from collections import Counter, defaultdict
from itertools import product
from pathlib import Path
from random import Random
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
SEAT_B = PROBES / "exchange-seat-b"
UPSTREAM = run_path(str(PROBES / "ternary-bucket-reachability/check.py"))["prepare"]
bridge = run_path(str(SEAT_B / "mirror-bridge/check.py"))
Column = bridge["Column"]
Reader = bridge["Reader"]
decide = run_path(str(SEAT_B / "bucket-access/check.py"))["decide"]

# Two double-skip prefixes of length P = 31 (r = 6, h = 16, A = 17, t = 1, w_3 = 2):
#   P1 (World 1): h = 16 lies in b_3 = [15, 17); a_2 = [13, 15) ends <= h - u_5 = 15.
#   P2 (World 2): h = 16 lies in a_2 = [13, 18); b_3 = [18, 20) >= A = 17.
P1 = "bbbbbbaaaaaabaabbaaaaabbaabbabb"
P2 = "bbbbbbaaaaaabaaaaaabbabbaabbabb"

# Three t = 1 suffixes of length 28 (total n = 59), sharing all 12 c-positions:
S_CORE = (
    "ccccbbbbccbbbccbbccabcbbcbbb",  # S1 (a at 50)
    "ccccbbbbccbbbccbbccbbcabcbbb",  # S2 (a at 53)
    "ccccbbbbccbbbccbbccbbcbbcbba",  # S3 (a at 58)
)
SUFFIX_PATTERN = "cccc....cc...cc..cc..c..c..."

# Exact 2 x 3 = 6-column inclusion-minimal fork core FORK6 (A..F):
FORK6 = (
    P1 + S_CORE[0],  # A: (P1, S1)
    P1 + S_CORE[1],  # B: (P1, S2)
    P1 + S_CORE[2],  # C: (P1, S3)
    P2 + S_CORE[0],  # D: (P2, S1)
    P2 + S_CORE[1],  # E: (P2, S2)
    P2 + S_CORE[2],  # F: (P2, S3)
)


def observe_double_skip(column, primary):
    """Run c-enumeration + backward mirror b-descent; return unfilled post-descent state
    iff descent reaches b_1, ends at P, and skips ONLY the two consecutive b-runs b_2, b_3."""
    r = Reader(column, primary)
    r.enumerate(primary)
    _, trace = r.bridge()
    p = r.known.index("c")
    ordered = [rec for _, rec in reversed(trace)]
    if ordered[0][0] != column.a or ordered[0][2] != 0:
        return None
    if ordered[-1][2] + ordered[-1][1] - ordered[-1][0] != p:
        return None
    gaps = [
        (idx, left[1], right[0], left, right)
        for idx, (left, right) in enumerate(zip(ordered, ordered[1:]))
        if left[1] != right[0]
    ]
    if len(gaps) != 1 or gaps[0][0] != 0:
        return None
    _, gap_lo, gap_hi, b1_rec, b4_rec = gaps[0]
    b2_rec = column.records[column.successor(b1_rec)]
    if b2_rec[0] != gap_lo or b2_rec[1] >= gap_hi:
        return None
    b3_rec = column.records[column.successor(b2_rec)]
    if b3_rec[1] != gap_hi:
        return None
    r_pref = len(ordered) + 2  # b_1, b_4..b_r visited + 2 skipped (b_2, b_3)
    return r, ordered, p, r_pref, b1_rec, b4_rec


def finish_double_skip(column, primary):
    """Explicit deterministic reader from the UNFILLED consecutive double-skip state.
    Achieves <= k_c + k_a + 3 universally, and <= k_c + k_a + 2 whenever:
      - h not in b_3, OR
      - b_3 is already offered by b_4 (s_4 + w_4 > b_3.lo, automatic for r = 4), OR
      - s_3 > h - u_{r-1} (automatic for w_3 = 1).
    """
    seen = observe_double_skip(column, primary)
    if seen is None:
        return None
    r, ordered, p, r_pref, b1_rec, b4_rec = seen
    after_descent = len(r.paid)

    a_total = b1_rec[0]
    b_pref = ordered[-1][1] - a_total
    h = p - b_pref
    assert h == column.last[:p].count("a")
    w23 = b4_rec[0] - b1_rec[1]
    s4 = b4_rec[2]
    # Reader knows u_{r-1} from paid b_{r-1} and b_r whenever r >= 5!
    u_last = (ordered[-1][2] - (ordered[-2][2] + (ordered[-2][1] - ordered[-2][0]))) if r_pref >= 5 else None
    t = column.counts["a"] - (r_pref - 1)
    assert t >= 1

    regime = None
    if h in r.eligible:
        # h already offered (e.g. h < w_1): fill b_2, b_3 (2 calls) + t suffix a-runs = t + 2 = k_c+k_a+1!
        b2 = r.query(column.successor(b1_rec))
        b3 = r.query(column.successor(b2))
        assert b2[0] == b1_rec[1] and b3[1] == b4_rec[0]
        for i in range(p):
            if r.known[i] is None:
                r.known[i] = "a"
        regime = "h_elig"
    else:
        # Query 0 (a_1) first!
        a1 = r.query(0)
        s2 = a1[2] + (a1[1] - a1[0])
        if h < s2:
            # a_1 offered h! Fill b_2, b_3 (2 calls) + t suffix a's = t + 3 = k_c+k_a+2!
            b2 = r.query(column.successor(b1_rec))
            b3 = r.query(column.successor(b2))
            assert b2[0] == b1_rec[1] and b3[1] == b4_rec[0]
            for i in range(p):
                if r.known[i] is None:
                    r.known[i] = "a"
            regime = "h_in_a1"
        else:
            # Query a_2 = a_1.nxt! Certifies b_2 = [s_2, s_2 + w_2) by complement and reveals w_2, s_3, w_3!
            a2 = r.query(column.successor(a1))
            w2 = a2[2] - s2
            s3 = a2[2] + (a2[1] - a2[0])
            w3 = w23 - w2
            assert w2 >= 1 and w3 >= 1
            for i in range(s2, s2 + w2):
                r.known[i] = "b"
            b3_lo = b1_rec[1] + w2

            if s2 <= h < s2 + w2:
                # h in b_2: query b_2 (1 call, offers h!), certify [s_3, s_4) via public k_a -> t + 3 = k_c+k_a+2!
                b2 = r.query(column.successor(b1_rec))
                assert b2 == (b1_rec[1], b1_rec[1] + w2, s2)
                for i in range(s3, s3 + w3):
                    r.known[i] = "b"
                for i in range(p):
                    if r.known[i] is None:
                        r.known[i] = "a"
                regime = "h_in_b2"
            elif s2 + w2 <= h < s3:
                # h in a_2 (already offered!): query a_3 to certify b_3 by pure complement -> t + 3 = k_c+k_a+2!
                a3 = r.query(column.successor(a2))
                assert a3[2] == s3 + w3 and a3[2] + (a3[1] - a3[0]) == s4
                for i in range(s3, s3 + w3):
                    r.known[i] = "b"
                for i in range(p):
                    if r.known[i] is None:
                        r.known[i] = "a"
                regime = "h_in_a2"
            elif s3 + w3 <= h < s4:
                # h in a_3: query a_3 (certifies b_3 AND offers h!) -> t + 3 = k_c+k_a+2!
                a3 = r.query(column.successor(a2))
                assert a3[2] == s3 + w3 and a3[2] + (a3[1] - a3[0]) == s4
                for i in range(s3, s3 + w3):
                    r.known[i] = "b"
                for i in range(p):
                    if r.known[i] is None:
                        r.known[i] = "a"
                regime = "h_in_a3"
            else:
                # h in b_3 = [s_3, s_3 + w_3)!
                assert s3 <= h < s3 + w3
                if b3_lo in r.eligible:
                    # Free-b_3 regime (s_4 + w_4 > b_3.lo, automatic for r = 4): query b_3 directly -> t + 3 = k_c+k_a+2!
                    b3 = r.query(b3_lo)
                    assert b3 == (b3_lo, b4_rec[0], s3)
                    for i in range(p):
                        if r.known[i] is None:
                            r.known[i] = "a"
                    regime = "h_in_b3_free_b3"
                elif u_last is not None and s3 > h - u_last:
                    # Last-a shortcut (automatic for w_3 = 1!): s_3 - 1 lies in a_{r-1}, whose nxt is h!
                    # Query s_3 - 1 (1 call -> offers h!), certify [s_3, s_4) via public k_a -> t + 3 = k_c+k_a+2!
                    alast = r.query(s3 - 1)
                    assert column.successor(alast) == h
                    for i in range(s3, s3 + w3):
                        r.known[i] = "b"
                    for i in range(p):
                        if r.known[i] is None:
                            r.known[i] = "a"
                    regime = "h_in_b3_alast_jump"
                else:
                    # Armored hard regime (hidden b_3 AND s_3 <= h - u_{r-1}, forcing r >= 5 and w_3 >= 2):
                    # Must walk b_2 -> b_3 -> t + 4 = k_c + k_a + 3!
                    assert r_pref >= 5 and w3 >= 2
                    b2 = r.query(column.successor(b1_rec))
                    b3 = r.query(column.successor(b2))
                    assert b3 == (b3_lo, b4_rec[0], s3)
                    for i in range(p):
                        if r.known[i] is None:
                            r.known[i] = "a"
                    regime = "h_in_b3_armored"

    assert h in r.eligible and r.known[:p] == list(column.last[:p])
    rank = h
    while rank < column.a:
        lo, hi, st = r.query(rank)
        assert lo == rank and st > p
        rank = hi
    r.finish_by_complement("b")
    extra = len(r.paid) - after_descent
    total = len(r.paid)
    bound2 = column.counts["c"] + column.counts["a"] + 2
    if regime == "h_in_b3_armored":
        assert total == bound2 + 1 and extra == t + 4
    else:
        assert total <= bound2 and extra <= t + 3
    return r_pref, t, regime, extra, total


def offers_of(col, rec):
    lo, hi, st = rec
    return set(range(st, st + hi - lo)) | {col.successor(rec)}


def adversary_fails_in(cols, ids, elig, left, paid_recs):
    """Independent recursive adversary (does not call decide())."""
    if len(ids) <= 1:
        return False
    if left == 0:
        return True
    for q in sorted(elig):
        if cols[ids[0]].records[q] in paid_recs:
            continue
        groups = defaultdict(list)
        for i in ids:
            groups[cols[i].records[q]].append(i)
        if not any(
            adversary_fails_in(
                cols, sub, elig | offers_of(cols[sub[0]], rec), left - 1, paid_recs | {rec}
            )
            for rec, sub in groups.items()
            if len(sub) > 1
        ):
            return False
    return True


def verify_fork6_and_full_class():
    cols = [Column(w) for w in FORK6]
    c0 = cols[0]
    print(f"=== 1. Inclusion-Minimal Unfilled Double-Skip Fork FORK6 "
          f"(n={c0.n}, H=({c0.a},{c0.b},{c0.n - c0.c0}), K={tuple(c0.counts[ch] for ch in 'abc')}, t=1) ===")
    for c in cols:
        assert c.primitive() and c.first == c0.first and c.counts == c0.counts
        assert c.counts["b"] >= max(c.counts.values())
        assert c.records == UPSTREAM(c.last)[1]

    pool = [(c.last, c.records) for c in cols]
    paid0 = unpaid0 = elig0 = None
    for primary in range(c0.c0, c0.n):
        traces = []
        for c in cols:
            seen = observe_double_skip(c, primary)
            assert seen is not None
            r, ordered, p, r_pref, b1_rec, b4_rec = seen
            assert (p, r_pref) == (31, 6)
            unpaid = tuple(sorted(q for q in r.eligible if c.records[q] not in r.paid))
            traces.append((tuple(sorted(r.paid)), unpaid, set(r.eligible)))
        assert all(t[0] == traces[0][0] and t[1] == traces[0][1] for t in traces)
        if paid0 is None:
            paid0, unpaid0, elig0 = set(traces[0][0]), list(traces[0][1]), traces[0][2]
        else:
            assert set(traces[0][0]) == paid0 and list(traces[0][1]) == unpaid0
        assert not decide(c0.first, pool, primary, 4, starts=traces[0][2])
        assert decide(c0.first, pool, primary, 5, starts=traces[0][2])
    print(f"All {c0.n - c0.c0} c-primaries ({c0.c0}..{c0.n - 1}): identical 10-call unfilled post-descent transcript, "
          f"unpaid={unpaid0}, decide(4)=False, decide(5)=True")

    # Standalone adversary cross-check (independent of decide)
    assert adversary_fails_in(cols, list(range(6)), elig0, 4, paid0)
    assert not adversary_fails_in(cols, list(range(6)), elig0, 5, paid0)
    print("Independent recursive adversary cross-check: fails at budget 4, succeeds at budget 5.")

    # Pure +2 adaptive fork verification: each world alone solves in 3 calls (13 = k_c+k_a+1)!
    w1_pool = pool[:3]
    w2_pool = pool[3:]
    assert not decide(c0.first, w1_pool, c0.c0, 2, starts=elig0)
    assert decide(c0.first, w1_pool, c0.c0, 3, starts=elig0)
    assert not decide(c0.first, w2_pool, c0.c0, 2, starts=elig0)
    assert decide(c0.first, w2_pool, c0.c0, 3, starts=elig0)
    print("World-split check: W1-only (ABC) exact depth = 3; W2-only (DEF) exact depth = 3; "
          "W1 U W2 (FORK6) exact depth = 5 (+2 adaptive fork penalty!)")

    # Strict inclusion minimality
    for i in range(6):
        sub = [pool[j] for j in range(6) if j != i]
        assert decide(c0.first, sub, c0.c0, 4, starts=elig0)
    print("Inclusion minimality verified: deleting any single column A..F drops remaining depth to <= 4.")

    # Print root-move failure breakdown (independent of decide)
    print("\nRoot-move failure table on FORK6 (every unpaid eligible rank fails at remaining budget 3):")
    seen_sig = set()
    for q in unpaid0:
        sig = tuple(c.records[q] for c in cols)
        if sig in seen_sig:
            continue
        seen_sig.add(sig)
        qs = [x for x in unpaid0 if tuple(c.records[x] for c in cols) == sig]
        groups = defaultdict(list)
        for i, c in enumerate(cols):
            groups[c.records[q]].append(i)
        for rec, sub in groups.items():
            if len(sub) <= 1:
                continue
            elig1 = elig0 | offers_of(cols[sub[0]], rec)
            paid1 = paid0 | {rec}
            if adversary_fails_in(cols, sub, elig1, 3, paid1):
                surv = "".join("ABCDEF"[i] for i in sub)
                print(f"  ranks {qs} ({c0.first[q]}): reply {rec} -> survivors {surv} (fails at 3)")
                break

    # Check full {P1, P2} x all compatible t=1 suffixes + ALL double-skip prefix placements in [6, 20)!
    dots = [i for i, ch in enumerate(SUFFIX_PATTERN) if ch == "."]
    p1p2_pool = []
    for pref in (P1, P2):
        for i1 in dots:
            suf = list(SUFFIX_PATTERN.replace(".", "b"))
            suf[i1] = "a"
            c = Column(pref + "".join(suf))
            if c.primitive() and c.first == c0.first and c.counts == c0.counts:
                assert all(c.records[lo] == (lo, hi, st) for lo, hi, st in paid0)
                p1p2_pool.append((c.last, c.records))
    assert len(p1p2_pool) == 10
    assert not decide(c0.first, p1p2_pool, c0.c0, 4, starts=elig0)
    assert decide(c0.first, p1p2_pool, c0.c0, 5, starts=elig0)

    # Fresh-primary optimum across all 12 c-primaries
    fresh_core = []
    for p in range(c0.c0, c0.n):
        for k in range(1, 15):
            if decide(c0.first, pool, p, k):
                fresh_core.append(k)
                break
    print(f"Full {{P1,P2}} x suffix class: {len(p1p2_pool)} primitive columns, decide(4)=False, decide(5)=True")
    print(f"Fresh-primary optimum on FORK6 across primaries {c0.c0}..{c0.n - 1}: {fresh_core}")

    # Verify deterministic Double-Skip reader on FORK6
    for i, c in enumerate(cols):
        res = finish_double_skip(c, c.c0)
        expected = (6, 1, "h_in_b3_armored", 5, 15) if i < 3 else (6, 1, "h_in_a2", 4, 14)
        assert res == expected
    print("Deterministic double-skip reader on FORK6: 15 (=k_c+k_a+3) on W1 (A..C), 14 (=k_c+k_a+2) on W2 (D..F)")


def verify_small_bound_and_regime_census():
    print("\n=== 2. Small-n Minimum Length Check & All-8-Regime Primitive Census ===")
    # Prove exhaustively that NO consecutive double-skip primitive column exists for n <= 13:
    small_found = 0
    for n in range(8, 14):
        for tail in product("abc", repeat=n - 1):
            last = "b" + "".join(tail)
            if "a" not in last or "c" not in last or last.index("c") < last.count("a"):
                continue
            col = Column(last)
            if col.counts["b"] < max(col.counts.values()) or not col.primitive():
                continue
            if observe_double_skip(col, col.c0) is not None:
                small_found += 1
    assert small_found == 0
    print("Exhaustive n=8..13: 0 consecutive double-skip primitive columns (matches structural floor n >= 14).")

    # Generate diverse consecutive double-skip primitive columns covering all 8 regimes!
    rng = Random(20261212)
    regimes = Counter()
    total_tested = 0
    for step in range(12000):
        r_pref = rng.choice((4, 5, 6, 7))
        t = rng.randint(1, 5)
        w2 = rng.randint(1, 3)
        w3 = rng.randint(1, 3)
        u_after = [rng.randint(1, 4) for _ in range(r_pref - 4)]
        U_after = sum(u_after)
        if t + U_after <= w2 + w3:
            continue
        if step < 9000:
            w1 = max(1, t + U_after - w2 - w3) + rng.randint(0, 4)
            u1 = rng.randint(1, w1 + 3)
        else:
            w1 = max(1, t + U_after - w2 - w3) + rng.randint(8, 16)
            u1 = rng.randint(1, 3)
        u2 = rng.randint(1, 6)
        u3 = rng.randint(1, 7)
        ws = [w1, w2, w3]
        # choose w_4..w_r so descent steps b_r -> ... -> b_4 -> b_1!
        for idx in range(r_pref - 3):
            rem_u = sum(u_after[idx + 1 :])
            ws.append(t + rem_u + rng.randint(0, 3))
        us = [u1, u2, u3] + u_after
        pref_parts = []
        for i in range(r_pref):
            pref_parts.append("b" * ws[i])
            if i < r_pref - 1:
                pref_parts.append("a" * us[i])
        pref = "".join(pref_parts)
        parts = ["c"]
        for _ in range(t):
            parts.extend(("b" * rng.randint(1, 3), "a"))
            if rng.randrange(2):
                parts.append("c" * rng.randint(1, 2))
        parts.append("b" * rng.randint(1, 3))
        col = Column(pref + "".join(parts))
        if col.counts["b"] < max(col.counts.values()) or not col.primitive():
            continue
        res = finish_double_skip(col, col.c0)
        if res is not None:
            regimes[res[2]] += 1
            total_tested += 1
    expected_regimes = {
        "h_elig",
        "h_in_a1",
        "h_in_b2",
        "h_in_a2",
        "h_in_a3",
        "h_in_b3_free_b3",
        "h_in_b3_alast_jump",
        "h_in_b3_armored",
    }
    assert expected_regimes.issubset(regimes.keys()), f"Missing regimes: {expected_regimes - set(regimes.keys())}"
    print(f"Diverse double-skip census: {total_tested} primitive columns across ALL 8 regimes verified!")
    for reg, cnt in sorted(regimes.items()):
        tag = "k_c+k_a+3" if reg == "h_in_b3_armored" else "<= k_c+k_a+2"
        print(f"  {reg:20}: {cnt:4}  ({tag})")


def verify_all_regimes_large_t():
    print("\n=== 3. Large-t Stress Verification Across All Three h-in-b_3 Regimes (t=1,2,3,8,16,32) ===")
    rng = Random(9159)
    print("  t  regime               n   r  K             total  k_c+k_a+2")

    def make_suffix(t):
        parts = ["c" * rng.randint(1, 3)]
        for _ in range(t):
            parts.extend(("b" * rng.randint(1, 4), "a"))
            if rng.randrange(2):
                parts.append("c" * rng.randint(1, 3))
        parts.append("b" * rng.randint(1, 4))
        return "".join(parts)

    for t in (1, 2, 3, 8, 16, 32):
        # (A) Free-b_3 regime (r = 4 for t >= 3; r = 5 with s_4 + w_4 > b_3.lo for t = 1, 2) -> <= k_c + k_a + 2!
        c_free = None
        for _ in range(5000):
            w2, w3 = 1, 1
            if t >= 3:
                w1 = t + rng.randint(0, 2)
                u1 = rng.randint(1, w1 + 2)
                u3 = w1 + w2
                u2 = rng.randint(1, 3)
                w4 = t + rng.randint(1, 3)
                pref = "b"*w1 + "a"*u1 + "b"*w2 + "a"*u2 + "b"*w3 + "a"*u3 + "b"*w4
            else:
                u4 = rng.randint(2, 4)
                w1 = t + u4 + rng.randint(0, 2)
                u1 = rng.randint(1, w1 + 2)
                u3 = w1 + w2 - u4
                u2 = rng.randint(1, 4)
                w4 = rng.randint(t + u4, t + u4 + 3)
                w5 = rng.randint(t, t + 2)
                pref = "b"*w1+"a"*u1+"b"*w2+"a"*u2+"b"*w3+"a"*u3+"b"*w4+"a"*u4+"b"*w5
            cand = Column(pref + make_suffix(t))
            if cand.counts["b"] < max(cand.counts.values()) or not cand.primitive():
                continue
            res = finish_double_skip(cand, cand.c0)
            if res and res[2] == "h_in_b3_free_b3":
                c_free = (cand, res)
                break
        assert c_free is not None
        cand, (r_p, _, reg, _, tot) = c_free
        b2 = cand.counts["c"] + cand.counts["a"] + 2
        print(f"{t:3}  {reg:19} {cand.n:3} {r_p:2}  {str(tuple(cand.counts[ch] for ch in 'abc')):12}  {tot:5}  {b2:9}")

        # (B) Hidden b_3, w_3 = 1 (automatic a_{r-1} jump -> k_c + k_a + 2!)
        c_jump = None
        for _ in range(5000):
            w2, w3 = 1, 1
            u5 = 1
            u4 = rng.randint(2, 4)
            U45 = u4 + u5
            w4 = rng.randint(t + u5, t + U45 - w3)
            w1 = max(t + U45 - 1, u4 + 2) + rng.randint(0, 2)
            u3 = w1 + w2 - U45
            u2 = rng.randint(1, 5)
            u1 = w1 + rng.randint(0, 2)
            w5, w6 = t + 1, t + 1
            pref = "b"*w1+"a"*u1+"b"*w2+"a"*u2+"b"*w3+"a"*u3+"b"*w4+"a"*u4+"b"*w5+"a"*u5+"b"*w6
            cand = Column(pref + make_suffix(t))
            if cand.counts["b"] < max(cand.counts.values()) or not cand.primitive():
                continue
            res = finish_double_skip(cand, cand.c0)
            if res and res[2] == "h_in_b3_alast_jump":
                c_jump = (cand, res)
                break
        assert c_jump is not None
        cand, (r_p, _, reg, _, tot) = c_jump
        b2 = cand.counts["c"] + cand.counts["a"] + 2
        print(f"{t:3}  {reg:19} {cand.n:3} {r_p:2}  {str(tuple(cand.counts[ch] for ch in 'abc')):12}  {tot:5}  {b2:9}")

        # (C) Armored hard regime (hidden b_3 AND s_3 <= h - u_{r-1}, w_3 = 2 -> k_c + k_a + 3!)
        c_arm = None
        for _ in range(5000):
            w2, w3 = 1, 2
            u5 = 1
            u4 = rng.randint(2, 4)
            U45 = u4 + u5
            w4 = t + u5
            w1 = max(t + U45 - 2, u4 + 2) + rng.randint(0, 2)
            u3 = w1 + w2 - u4
            u2 = rng.randint(1, 3)
            u1 = w1 + rng.randint(0, 2)
            w5, w6 = t + 1, t + 1
            pref = "b"*w1+"a"*u1+"b"*w2+"a"*u2+"b"*w3+"a"*u3+"b"*w4+"a"*u4+"b"*w5+"a"*u5+"b"*w6
            cand = Column(pref + make_suffix(t))
            if cand.counts["b"] < max(cand.counts.values()) or not cand.primitive():
                continue
            res = finish_double_skip(cand, cand.c0)
            if res and res[2] == "h_in_b3_armored":
                c_arm = (cand, res)
                break
        assert c_arm is not None
        cand, (r_p, _, reg, _, tot) = c_arm
        b2 = cand.counts["c"] + cand.counts["a"] + 2
        print(f"{t:3}  {reg:19} {cand.n:3} {r_p:2}  {str(tuple(cand.counts[ch] for ch in 'abc')):12}  {tot:5}  {b2:9}")


if __name__ == "__main__":
    verify_fork6_and_full_class()
    verify_small_bound_and_regime_census()
    verify_all_regimes_large_t()
    print("\nALL CHECKS PASSED!")
