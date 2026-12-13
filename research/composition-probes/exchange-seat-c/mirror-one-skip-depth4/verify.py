"""Resolve the one-skipped-b mirror-prefix depth question and prove Deferred-Fill recovery.

Cross-checks against Seat B's Column, Reader, decide(), and upstream prepare().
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

# Seat B's exact 33-row one-skipped-b2 prefix (r = 5, s = 2, h = 9)
PREFIX_33 = "bbbaaabbaaabbbbbbaabbbbbbabbbbbbb"
SUFFIX_PATTERN = "ccccc...cc....ccc..cc..c..."

# Inclusion-minimal 6-column primitive core at n = 60, H = (11, 36, 13), K = (6, 10, 5)
CORE6_SUFFIXES = (
    "cccccabbccbbbbcccabccbbcbbb",  # A
    "cccccabbccbbbbcccbbccabcbbb",  # B
    "cccccabbccbbbbcccbbccbbcabb",  # C
    "cccccabbccbbbbcccbbccbbcbba",  # D
    "cccccbbaccbbbbcccbbccabcbbb",  # E
    "cccccbbaccbbbbcccbbccbbcabb",  # F
)
CORE6 = tuple(PREFIX_33 + suf for suf in CORE6_SUFFIXES)

SEAT_B_44 = "bbbaaabbaaabbbbbbaabbbbbbabbbbbbbcbbacbbbabb"


def observe_one_skip(column, primary):
    """Run c-enumeration + backward mirror b-descent; return pre-fill state if
    the descent reaches b_1, ends at P, and skips exactly one prefix b-run."""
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
    if len(gaps) != 1:
        return None
    gap_idx, gap_lo, gap_hi, left_rec, right_rec = gaps[0]
    rec_skip = column.records[column.successor(left_rec)]
    if rec_skip[0] != gap_lo or rec_skip[1] != gap_hi:
        return None
    s = gap_idx + 2          # 1-indexed position of skipped b-run (s=2 means b_2)
    r_pref = len(ordered) + 1
    return r, ordered, p, s, r_pref, left_rec, right_rec


def prefix_a_runs_from_known(known_prefix):
    """Extract (lo, hi, start) of every prefix a-run purely from the certified binary prefix."""
    runs = []
    rank = 0
    i = 0
    p = len(known_prefix)
    while i < p:
        if known_prefix[i] == "a":
            j = i
            while j < p and known_prefix[j] == "a":
                j += 1
            runs.append((rank, rank + (j - i), i))
            rank += j - i
            i = j
        else:
            i += 1
    return runs


def finish_fill_first(column, primary):
    """Pay one successor query to fill the skipped prefix b-run first, certify the
    prefix, then reach h in <= 1 call whenever s >= 3 or r <= 4 (and <= 2 always)."""
    seen = observe_one_skip(column, primary)
    if seen is None:
        return None
    r, ordered, p, s, r_pref, left_rec, right_rec = seen
    fill = r.query(column.successor(left_rec))
    assert fill[0] == left_rec[1] and fill[1] == right_rec[0]
    after_fill = len(r.paid)
    for i in range(p):
        if r.known[i] is None:
            r.known[i] = "a"
    assert r.known[:p] == list(column.last[:p])
    h = r.known[:p].count("a")
    t = column.counts["a"] - (r_pref - 1)
    assert t >= 1

    if h not in r.eligible:
        # Reader knows every prefix a-run's exact (lo, hi, start) from r.known[:p] alone!
        pref_a = prefix_a_runs_from_known(r.known[:p])
        one_step_q = None
        for lo, hi, st in pref_a:
            if any(q in r.eligible for q in range(lo, hi)):
                if st <= h < st + (hi - lo) or hi == h:
                    one_step_q = next(q for q in range(lo, hi) if q in r.eligible)
                    break
        if one_step_q is not None:
            r.query(one_step_q)
            assert h in r.eligible
        else:
            assert s == 2 and r_pref >= 5, f"2-step delay occurred at s={s}, r={r_pref}"
            a1 = r.query(0)
            r.query(column.successor(a1))
            assert h in r.eligible

    rank = h
    while rank < column.a:
        lo, hi, st = r.query(rank)
        assert lo == rank and st > p
        rank = hi
    r.finish_by_complement("b")
    extra = len(r.paid) - after_fill
    if s >= 3 or r_pref <= 4:
        assert extra <= t + 1
    else:
        assert extra <= t + 2
    assert len(r.paid) <= column.counts["c"] + column.counts["a"] + (2 if (s >= 3 or r_pref <= 4) else 3)
    return s, r_pref, t, extra, len(r.paid)


def finish_deferred_fill(column, primary):
    """Deferred-Fill reader: inspects a_1 BEFORE deciding whether to fill b_2,
    certifying the full column by complement in <= k_c + k_a + 2 calls universally
    (with zero prior promise that the gap is a single b-run)."""
    seen = observe_one_skip(column, primary)
    if seen is None:
        return None
    r, ordered, p, s, r_pref, left_rec, right_rec = seen
    a_total = ordered[0][0]
    b_pref = ordered[-1][1] - a_total
    h = p - b_pref
    assert h == column.last[:p].count("a")

    if s >= 3:
        fill = r.query(column.successor(left_rec))
        assert fill[0] == left_rec[1] and fill[1] == right_rec[0]
        for i in range(p):
            if r.known[i] is None:
                r.known[i] = "a"
        if h not in r.eligible:
            r.query(0)
            assert h in r.eligible
    else:
        w2 = right_rec[0] - left_rec[1]
        s3 = right_rec[2]
        if h in r.eligible:
            fill = r.query(column.successor(left_rec))
            assert fill[0] == left_rec[1] and fill[1] == right_rec[0]
            for i in range(p):
                if r.known[i] is None:
                    r.known[i] = "a"
        else:
            a1 = r.query(0)
            s2 = a1[2] + (a1[1] - a1[0])
            if h < s2 + w2:
                fill = r.query(column.successor(left_rec))
                assert fill[0] == left_rec[1] and fill[1] == right_rec[0]
                for i in range(p):
                    if r.known[i] is None:
                        r.known[i] = "a"
                assert h in r.eligible
            else:
                a2 = r.query(column.successor(a1))
                # Zero-promise complement certificate: a1 ends at s2, a2 starts at s2 + w2
                # and ends at s3, forcing [s2, s2+w2) to be w2 b's and accounting for all b_pref b's.
                assert a2[2] == s2 + w2 and a2[2] + (a2[1] - a2[0]) == s3
                for i in range(s2, s2 + w2):
                    r.known[i] = "b"
                for i in range(p):
                    if r.known[i] is None:
                        r.known[i] = "a"
                assert h in r.eligible

    rank = h
    while rank < column.a:
        lo, hi, st = r.query(rank)
        assert lo == rank and st > p
        rank = hi
    r.finish_by_complement("b")
    total = len(r.paid)
    assert total <= column.counts["c"] + column.counts["a"] + 2
    return total


def offers_of(col, rec):
    lo, hi, st = rec
    return set(range(st, st + hi - lo)) | {col.successor(rec)}


def adversary_fails_in(cols, ids, elig, left, paid_recs):
    """Standalone recursive adversary (independent of decide()): returns True iff
    NO legal adaptive strategy can identify every column in `ids` within `left` calls."""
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


def verify_core6_and_full_class():
    cols = [Column(w) for w in CORE6]
    c0 = cols[0]
    print(f"=== 1. Inclusion-Minimal Depth-4 Core (n={c0.n}, H=({c0.a},{c0.b},{c0.n - c0.c0}), "
          f"K={tuple(c0.counts[ch] for ch in 'abc')}) ===")
    for c in cols:
        assert c.primitive() and c.first == c0.first and c.counts == c0.counts
        assert c.counts["b"] >= max(c.counts.values())
        assert c.records == UPSTREAM(c.last)[1]

    pool = [(c.last, c.records) for c in cols]
    paid0 = None
    unpaid0 = None
    elig0 = None
    for primary in range(c0.c0, c0.n):
        traces = []
        for c in cols:
            seen = observe_one_skip(c, primary)
            assert seen is not None
            r, ordered, p, s, r_pref, left_rec, _ = seen
            assert (p, s, r_pref) == (33, 2, 5)
            r.query(c.successor(left_rec))
            unpaid = tuple(sorted(q for q in r.eligible if c.records[q] not in r.paid))
            traces.append((tuple(sorted(r.paid)), unpaid, set(r.eligible)))
        assert all(t[0] == traces[0][0] and t[1] == traces[0][1] for t in traces)
        if paid0 is None:
            paid0, unpaid0, elig0 = set(traces[0][0]), list(traces[0][1]), traces[0][2]
        else:
            assert set(traces[0][0]) == paid0 and list(traces[0][1]) == unpaid0
        assert not decide(c0.first, pool, primary, 3, starts=traces[0][2])
        assert decide(c0.first, pool, primary, 4, starts=traces[0][2])
    print(f"All {c0.n - c0.c0} c-primaries ({c0.c0}..{c0.n - 1}): identical 10-call Fill-First transcript, "
          f"unpaid eligible={unpaid0}, decide(3)=False, decide(4)=True")

    # Standalone adversary cross-check (independent of decide)
    assert adversary_fails_in(cols, list(range(6)), elig0, 3, paid0)
    assert not adversary_fails_in(cols, list(range(6)), elig0, 4, paid0)

    # Print explicit 2-level failure certificate for every distinct unpaid record at step 1
    seen_sig = set()
    print("\nIndependent 2-level failure certificate on CORE6 (A..F):")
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
            if adversary_fails_in(cols, sub, elig1, 2, paid1):
                surv = "".join("ABCDEF"[i] for i in sub)
                print(f"  step-1 ranks {qs} ({c0.first[q]}): reply {rec} -> survivors {surv}")
                unpaid1 = sorted(x for x in elig1 if cols[sub[0]].records[x] not in paid1)
                seen2 = set()
                for q2 in unpaid1:
                    sig2 = tuple(cols[i].records[q2] for i in sub)
                    if sig2 in seen2:
                        continue
                    seen2.add(sig2)
                    g2 = defaultdict(list)
                    for i in sub:
                        g2[cols[i].records[q2]].append(i)
                    for rec2, sub2 in g2.items():
                        if len(sub2) <= 1:
                            continue
                        elig2 = elig1 | offers_of(cols[sub2[0]], rec2)
                        paid2 = paid1 | {rec2}
                        if adversary_fails_in(cols, sub2, elig2, 1, paid2):
                            surv2 = "".join("ABCDEF"[i] for i in sub2)
                            print(f"    step-2 q={q2:2} ({c0.first[q2]}): reply {rec2} -> survivors {surv2} (fails at 1)")
                            break
                break

    # Verify inclusion minimality (every 5-column subset has depth <= 3)
    for i in range(6):
        sub = [pool[j] for j in range(6) if j != i]
        assert decide(c0.first, sub, c0.c0, 3, starts=elig0)
    print("\nInclusion minimality verified: deleting any single column A..F drops remaining depth to <= 3.")

    # Enumerate full compatible primitive class (same prefix, c-positions, H, K)
    dots = [i for i, ch in enumerate(SUFFIX_PATTERN) if ch == "."]
    full_cols = []
    for idx1, i1 in enumerate(dots):
        for i2 in dots[idx1 + 1 :]:
            if i2 == i1 + 1:
                continue
            suf = list(SUFFIX_PATTERN.replace(".", "b"))
            suf[i1] = "a"
            suf[i2] = "a"
            c = Column(PREFIX_33 + "".join(suf))
            if c.primitive() and c.first == c0.first and c.counts == c0.counts:
                assert all(c.records[lo] == (lo, hi, st) for lo, hi, st in paid0)
                full_cols.append(c)
    full_pool = [(c.last, c.records) for c in full_cols]
    assert len(full_pool) == 16
    assert not decide(c0.first, full_pool, c0.c0, 3, starts=elig0)
    assert decide(c0.first, full_pool, c0.c0, 4, starts=elig0)

    # Fresh-primary optimum on CORE6 and FULL16 across all 13 c-primaries
    fresh_core = []
    fresh_full = []
    for p in range(c0.c0, c0.n):
        for k in range(1, 12):
            if decide(c0.first, pool, p, k):
                fresh_core.append(k)
                break
        for k in range(1, 12):
            if decide(c0.first, full_pool, p, k):
                fresh_full.append(k)
                break
    print(f"Full compatible class: {len(full_pool)} primitive columns, decide(3)=False, decide(4)=True")
    print(f"Fresh-primary optimum across primaries {c0.c0}..{c0.n - 1}: "
          f"CORE6={fresh_core}, FULL16={fresh_full}")

    # Contrast Fill-First (14 = k_c+k_a+3) vs Deferred-Fill (13 = k_c+k_a+2) on ALL 16 columns and Seat B's 44-row word!
    for c in full_cols:
        s, r_pref, t, extra, tot_ff = finish_fill_first(c, c.c0)
        tot_df = finish_deferred_fill(c, c.c0)
        assert (s, r_pref, t, extra, tot_ff, tot_df) == (2, 5, 2, 4, 14, 13)
    c44 = Column(SEAT_B_44)
    assert finish_fill_first(c44, c44.c0) == (2, 5, 2, 4, 11)
    assert finish_deferred_fill(c44, c44.c0) == 10
    print("Fill-First vs Deferred-Fill on all 16 n=60 columns: 14 (=k_c+k_a+3) vs 13 (=k_c+k_a+2)")
    print("Fill-First vs Deferred-Fill on Seat B's n=44 witness: 11 (=k_c+k_a+3) vs 10 (=k_c+k_a+2)")


def verify_exhaustive_small_census():
    print("\n=== 2. Exhaustive One-Skip Census (n=7..13, all c-primaries) ===")
    print(" n  columns  primaries  r<=4  r>=5  s=2  s>=3  max(ff-t)  max(df-(kc+ka))")
    tot_cols = 0
    tot_prim = 0
    for n in range(7, 14):
        cnt = Counter()
        max_ff_gap = 0
        max_df_gap = -99
        for tail in product("abc", repeat=n - 1):
            last = "b" + "".join(tail)
            if "a" not in last or "c" not in last or last.index("c") < last.count("a"):
                continue
            col = Column(last)
            if col.counts["b"] < max(col.counts.values()) or not col.primitive():
                continue
            qualified = False
            for primary in range(col.c0, n):
                res = finish_fill_first(col, primary)
                if res is None:
                    break
                s, r_pref, t, extra, _ = res
                tot_df = finish_deferred_fill(col, primary)
                qualified = True
                cnt["primaries"] += 1
                cnt["r_le_4"] += r_pref <= 4
                cnt["r_ge_5"] += r_pref >= 5
                cnt["s_2"] += s == 2
                cnt["s_ge_3"] += s >= 3
                max_ff_gap = max(max_ff_gap, extra - t)
                max_df_gap = max(max_df_gap, tot_df - (col.counts["c"] + col.counts["a"]))
            cnt["columns"] += qualified
        tot_cols += cnt["columns"]
        tot_prim += cnt["primaries"]
        if cnt["columns"]:
            print(f"{n:2} {cnt['columns']:8} {cnt['primaries']:10} {cnt['r_le_4']:5} {cnt['r_ge_5']:5} "
                  f"{cnt['s_2']:4} {cnt['s_ge_3']:5} {max_ff_gap:10} {max_df_gap:16}")
    print(f"Total exhaustive n=7..13: {tot_cols} columns, {tot_prim} c-primary traces (100% Deferred-Fill <= k_c+k_a+2)")


def verify_large_t_and_s_ge_3():
    print("\n=== 3. Large-t Stress Verification (s >= 3 and s = 2, r = 5 with 2-step delay) ===")
    rng = Random(9158)
    print("  t  regime     n  s  r   K           Fill-First  Deferred-Fill  k_c+k_a+2")
    for t in (2, 3, 8, 16, 32):
        # (a) s = 3, r = 4 (proving Fill-First extra <= t + 1 and Deferred-Fill <= k_c + k_a + 2)
        w3, w2, w4 = max(1, t - 1), t, t + 1
        u2, u3, u1 = 1, 1, 2
        w1 = u2 + u3 + t + 1
        pref_s3 = "b" * w1 + "a" * u1 + "b" * w2 + "a" * u2 + "b" * w3 + "a" * u3 + "b" * w4
        c_s3 = None
        for _ in range(5000):
            parts = ["c"]
            for _ in range(t):
                parts.extend(("b" * rng.randint(1, 4), "a"))
                if rng.randrange(2):
                    parts.append("c" * rng.randint(1, 3))
            parts.append("b" * rng.randint(1, 4))
            cand = Column(pref_s3 + "".join(parts))
            if cand.counts["b"] >= max(cand.counts.values()) and cand.primitive():
                c_s3 = cand
                break
        assert c_s3 is not None
        s, r_pref, t_got, extra, tot_ff = finish_fill_first(c_s3, c_s3.c0)
        tot_df = finish_deferred_fill(c_s3, c_s3.c0)
        assert s == 3 and r_pref == 4 and t_got == t and extra <= t + 1
        bound = c_s3.counts["c"] + c_s3.counts["a"] + 2
        assert tot_ff <= bound and tot_df <= bound
        print(f"{t:3}  s=3,r=4  {c_s3.n:3} {s:2} {r_pref:2}  {str(tuple(c_s3.counts[ch] for ch in 'abc')):11} "
              f"{tot_ff:10}  {tot_df:13}  {bound:9}")

        # (b) s = 2, r = 5 with genuine 2-step a-delay (Fill-First hits k_c+k_a+3, Deferred-Fill recovers k_c+k_a+2!)
        c_s2 = None
        for _ in range(5000):
            u4 = rng.randint(1, 2)
            u3 = rng.randint(2, 4)
            w2 = rng.randint(1, u3)
            w1 = max(t + u3 + u4 - w2, 2) + rng.randint(0, 2)
            u2 = rng.randint(max(1, w1 + w2 - u3), w1)
            u1 = w1 + rng.randint(0, 2)
            w3 = t + u4 + rng.randint(1, 3)
            w4 = t + rng.randint(1, 3)
            w5 = t + rng.randint(1, 3)
            pref = "b"*w1 + "a"*u1 + "b"*w2 + "a"*u2 + "b"*w3 + "a"*u3 + "b"*w4 + "a"*u4 + "b"*w5
            parts = ["c"]
            for _ in range(t):
                parts.extend(("b" * rng.randint(1, 4), "a"))
                if rng.randrange(2):
                    parts.append("c" * rng.randint(1, 3))
            parts.append("b" * rng.randint(1, 4))
            cand = Column(pref + "".join(parts))
            if cand.counts["b"] < max(cand.counts.values()) or not cand.primitive():
                continue
            seen = observe_one_skip(cand, cand.c0)
            if seen is None or seen[3] != 2 or seen[4] != 5:
                continue
            res = finish_fill_first(cand, cand.c0)
            if res is not None and res[3] == t + 2:
                c_s2 = cand
                break
        assert c_s2 is not None
        s, r_pref, t_got, extra, tot_ff = finish_fill_first(c_s2, c_s2.c0)
        tot_df = finish_deferred_fill(c_s2, c_s2.c0)
        bound = c_s2.counts["c"] + c_s2.counts["a"] + 2
        assert s == 2 and r_pref == 5 and t_got == t and extra == t + 2
        assert tot_ff == bound + 1 and tot_df == bound
        print(f"{t:3}  s=2,r=5  {c_s2.n:3} {s:2} {r_pref:2}  {str(tuple(c_s2.counts[ch] for ch in 'abc')):11} "
              f"{tot_ff:10}  {tot_df:13}  {bound:9}")


if __name__ == "__main__":
    verify_core6_and_full_class()
    verify_exhaustive_small_census()
    verify_large_t_and_s_ge_3()
    print("\nALL CHECKS PASSED!")
