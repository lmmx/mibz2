#!/usr/bin/env python3
"""Exact verifier for 02:12Z Q1 phase-native grammar and Q2 non-monotonicity witness.

Checks:
1. Exhaustive binary columns to length 10 (all primary rows) and ternary columns to
   length 7 (all primary rows):
   - Builds the exact W16 marked right-end induction, grouping consecutive unmarked
     strict-phase long cuts sharing winner U into phase records <side, m, U; V_0..V_{m-1}>.
   - Verifies the exact one-scan reverse schedule:
       * Every loser V_j in a strict phase is unconditionally owned by cut j (no later-use test).
       * Winner U (when long) is owned iff U != next_rule_on_same_side, in which case the last
         entry m-1 owns U and entries 0..m-2 emit deferred destinations for U.
       * All deferred multi-destination commands fit strictly inside the consumed phase record
         bytes (command_bytes <= consumed_bytes at every step of the reverse scan).
   - Verifies byte-for-byte identity against direct LF-walk inversion on 100% of blocks.
2. Constructive Q2 non-monotonicity witness family:
   - Primitive texts whose BWT induces arbitrarily alternating loser widths (1, M, 1, M, ...)
     inside a single same-winner phase, proving no monotone width invariant holds on the
     image suffix.
"""

from collections import defaultdict
import sys

SMALL = 16


def direct_ibwt(L, p):
    """Exact inverse BWT from last column L and primary row p via forward FL walk."""
    n = len(L)
    counts = defaultdict(int)
    occ = []
    for c in L:
        occ.append(counts[c])
        counts[c] += 1
    first = {}
    acc = 0
    F = []
    for c in sorted(counts):
        first[c] = acc
        F.extend([c] * counts[c])
        acc += counts[c]
    fl = [0] * n
    for i in range(n):
        fl[first[L[i]] + occ[i]] = i
    out = [0] * n
    row = p
    for k in range(n):
        out[k] = F[row]
        row = fl[row]
    return bytes(out)


def bwt_of(text: bytes):
    """Forward BWT returning (L, primary_row)."""
    n = len(text)
    rots = sorted(range(n), key=lambda i: text[i:] + text[:i])
    L = [text[(i - 1) % n] for i in rots]
    p = rots.index(0)
    return L, p


def cells_phase_grammar_decode(L, p):
    """Run exact W16 marked right-end Cells induction with phase-native long grammar.

    Emits <side, m, U; V_0..V_{m-1}> alongside binary rules for non-phase/marked cuts,
    decodes with the phase-aware one-scan writer (falling back on short cycles),
    and returns (decoded_bytes, stats_dict).
    """
    n = len(L)
    # Build initial runs, splitting the run containing p into [before, {p}, after]
    runs = []
    i = 0
    while i < n:
        j = i + 1
        while j < n and L[j] == L[i]:
            j += 1
        if i <= p < j:
            if p > i:
                runs.append((L[i], p - i, False))
            runs.append((L[i], 1, True))
            if j > p + 1:
                runs.append((L[i], j - p - 1, False))
        else:
            runs.append((L[i], j - i, False))
        i = j

    # Letters: each has width, word_handle, is_marked
    # Arena words: stored in `arena` list of bytes; handles are ('A', arena_idx, len, marked)
    # Rule words: handles are ('R', rule_idx, len, marked)
    arena = [bytes([b]) for b in range(256)]

    # Linked lists in top & bottom orders
    m_let = len(runs)
    width = [r[1] for r in runs]
    word = [("A", r[0], 1, r[2]) for r in runs]
    # Top order: 0..m_let-1; bottom order: stable sort by byte
    bot_ids = sorted(range(m_let), key=lambda idx: runs[idx][0])

    top_prev = [None] + list(range(m_let - 1))
    bot_prev = [None] * m_let
    for pos_b, lid in enumerate(bot_ids):
        if pos_b > 0:
            bot_prev[lid] = bot_ids[pos_b - 1]
    t_other = list(range(m_let))
    b_top = list(range(m_let))

    sa = m_let - 1
    sb = bot_ids[-1]

    # Raw binary rules produced: list of (a_handle, b_handle, phase_tag)
    # where phase_tag = (dir, winner_slot) if cut is an unmarked strict-phase cut, else None
    raw_rules = []  # index = rule_idx

    # Phase records: either ('BIN', rule_idx, a, b) or ('PHASE', start_idx, side, U, [V_0..V_{m-1}])
    # Built online by coalescing consecutive long rules with the same unmarked strict winner!
    records = []
    cur_rec_key = None  # (dir, winner_slot, U_handle)

    closed_word = None

    while True:
        na = top_prev[sa]
        ra = width[sa]
        aw = word[sa]
        bs = t_other[sa]

        nb = bot_prev[sb]
        ts = b_top[sb]
        rb = width[ts]
        bw = word[ts]

        fa, fb = sa, sb

        if bs == sb:
            if aw[3]:
                closed_word = aw
                break
            cur_rec_key = None
            sa, sb = na, nb
            continue

        while True:
            c_len = aw[2] + bw[2]
            c_mark = aw[3] or bw[3]
            is_small = (not c_mark) and (c_len <= SMALL)
            if is_small:
                ba = arena[aw[1]]
                bb = arena[bw[1]]
                aidx = len(arena)
                arena.append(ba + bb)
                cw = ("A", aidx, c_len, False)
            else:
                ridx = len(raw_rules)
                raw_rules.append((aw, bw))
                cw = ("R", ridx, c_len, c_mark)
                # Group into phase record if strict unmarked cut
                if (not c_mark) and ra != rb:
                    side = 0 if ra > rb else 1
                    wslot = fa if side == 0 else fb
                    u_h = aw if side == 0 else bw
                    v_h = bw if side == 0 else aw
                    key = (side, wslot, u_h)
                    if cur_rec_key == key and records and records[-1][0] == "PHASE":
                        records[-1][4].append(v_h)
                    else:
                        records.append(["PHASE", ridx, side, u_h, [v_h]])
                        cur_rec_key = key
                else:
                    records.append(["BIN", ridx, aw, bw])
                    cur_rec_key = None

            if ra == rb:
                cur_rec_key = None
                width[ts] = ra
                word[ts] = cw
                t_other[ts] = bs
                b_top[bs] = ts
                sa, sb = na, nb
                break
            elif ra > rb:
                width[ts] = rb
                word[ts] = cw
                t_other[ts] = bs
                bot_prev[fb] = bot_prev[bs]
                bot_prev[bs] = fb
                b_top[bs] = ts
                bs = fb
                ra -= rb

                s = nb
                fb = s
                nb = bot_prev[s]
                ts = b_top[s]
                rb = width[ts]
                bw = word[ts]
            else:
                b_top[bs] = ts
                top_prev[fa] = top_prev[ts]
                top_prev[ts] = fa
                width[ts] = ra
                word[ts] = cw
                t_other[ts] = bs
                ts = fa
                rb -= ra

                s = na
                fa = s
                na = top_prev[s]
                ra = width[s]
                aw = word[s]
                bs = t_other[s]

    # Convert 1-entry PHASE records to BIN (zero overhead for singletons)
    final_records = []
    for rec in records:
        if rec[0] == "PHASE" and len(rec[4]) == 1:
            _, ridx, side, u_h, vs = rec
            a, b = (u_h, vs[0]) if side == 0 else (vs[0], u_h)
            final_records.append(("BIN", ridx, a, b))
        elif rec[0] == "PHASE":
            final_records.append(("PHASE", rec[1], rec[2], rec[3], rec[4]))
        else:
            final_records.append(("BIN", rec[1], rec[2], rec[3]))

    nr = len(raw_rules)
    period = closed_word[2]

    # Check full-period guard (matching src/cells_owned.rs)
    if period != n or nr == 0 or closed_word[0] != "R" or closed_word[1] != nr - 1:
        # Standard recursive expansion fallback (non-full-period or tiny block)
        def expand(h):
            if h[0] == "A":
                return arena[h[1]]
            a, b = raw_rules[h[1]]
            return expand(a) + expand(b)

        def find_mark(h):
            if h[0] == "A":
                return 0
            a, b = raw_rules[h[1]]
            if a[3]:
                return find_mark(a)
            return a[2] + find_mark(b)

        wbytes = expand(closed_word)
        start = (find_mark(closed_word) + 1) % period
        rot = wbytes[start:] + wbytes[:start]
        out = (rot * ((n + period - 1) // period))[:n]
        return out, {
            "full_period": False,
            "nr": nr,
            "phase_records": 0,
            "phase_entries": 0,
            "max_space_ratio": 0.0,
        }

    # --- Phase-native one-scan writer (full-period block) ---
    # Step 1: Marked-spine walk (unchanged! Marked cuts are always BIN records.)
    w = closed_word
    j_off = 0
    while w[0] == "R":
        a, b = raw_rules[w[1]]
        if a[3]:
            w = a
        else:
            j_off += a[2]
            w = b
    start = (j_off + 1) % period

    pos = [None] * nr
    pos[nr - 1] = (period - start) % period
    out = bytearray(period)

    # Track exact in-place buffer accounting:
    # BIN record: 16 bytes. PHASE record of m entries: 8 (header+U) + 8*m (V_j) = 8 + 8*m bytes.
    # Multi-destination command for U with c destinations: 8 (U) + 4*c (dsts) bytes (16 bytes for BIN single copy).
    consumed_bytes = 0
    cmd_bytes = 0
    max_space_ratio = 0.0

    # Commands stored in reverse scan, then replayed in reverse (i.e., increasing birth order)
    # Each command is ('COPY', child_ridx, len, [dsts...])
    commands = []

    # Carry next rule's (na, nb) descriptors for ownership check
    na_later, nb_later = None, None
    phase_records_cnt = 0
    phase_entries_cnt = 0
    loser_ownership_violations = 0

    for rec in reversed(final_records):
        if rec[0] == "BIN":
            _, ridx, a, b = rec
            consumed_bytes += 16
            q = pos[ridx]
            assert q is not None, f"unreachable BIN rule {ridx} on full-period block"
            right = q + a[2]
            if right >= period:
                right -= period
            for h, later, d in ((a, na_later, q), (b, nb_later, right)):
                if h[0] == "A":
                    bs_word = arena[h[1]]
                    out[d : d + len(bs_word)] = bs_word
                elif h == later:
                    commands.append((h[1], h[2], [d]))
                    cmd_bytes += 12  # (u64 descriptor + u32 dst) <= 16B binary record
                else:
                    assert pos[h[1]] is None, f"double ownership on BIN child {h}"
                    pos[h[1]] = d
            na_later, nb_later = a, b
        else:
            _, start_idx, side, u_h, vs = rec
            m = len(vs)
            phase_records_cnt += 1
            phase_entries_cnt += m
            consumed_bytes += 8 + 8 * m

            u_later = na_later if side == 0 else nb_later
            u_survives = (u_h[0] == "R") and (u_h == u_later)
            u_dsts = []

            # Scan entries from m-1 down to 0
            for k in range(m - 1, -1, -1):
                ridx = start_idx + k
                v_h = vs[k]
                q = pos[ridx]
                assert q is not None, f"unreachable PHASE entry {ridx}"
                if side == 0:
                    # U is left, V_k is right
                    u_d = q
                    v_d = q + u_h[2]
                    if v_d >= period:
                        v_d -= period
                else:
                    # V_k is left, U is right
                    v_d = q
                    u_d = q + v_h[2]
                    if u_d >= period:
                        u_d -= period

                # Loser V_k: UNCONDITIONALLY OWNED (zero later-use check needed!)
                if v_h[0] == "A":
                    bs_word = arena[v_h[1]]
                    out[v_d : v_d + len(bs_word)] = bs_word
                else:
                    if pos[v_h[1]] is not None:
                        loser_ownership_violations += 1
                    pos[v_h[1]] = v_d

                # Winner U
                if u_h[0] == "A":
                    bs_word = arena[u_h[1]]
                    out[u_d : u_d + len(bs_word)] = bs_word
                else:
                    if (not u_survives) and (k == m - 1):
                        # Last entry in phase owns U!
                        assert pos[u_h[1]] is None, f"double ownership on PHASE winner {u_h}"
                        pos[u_h[1]] = u_d
                    else:
                        u_dsts.append(u_d)

            if u_dsts:
                commands.append((u_h[1], u_h[2], u_dsts))
                cmd_bytes += 8 + 4 * len(u_dsts)

            # Next (earlier) record sees first entry of this phase as its "later" rule
            if side == 0:
                na_later, nb_later = u_h, vs[0]
            else:
                na_later, nb_later = vs[0], u_h

        assert cmd_bytes <= consumed_bytes, (
            f"in-place command buffer overflow: cmd_bytes={cmd_bytes} > consumed_bytes={consumed_bytes}"
        )
        if consumed_bytes > 0:
            max_space_ratio = max(max_space_ratio, cmd_bytes / consumed_bytes)

    assert loser_ownership_violations == 0, (
        f"loser ownership violated {loser_ownership_violations} times"
    )

    # Forward copy pass (increasing parent birth order)
    for child_ridx, length, dsts in reversed(commands):
        src = pos[child_ridx]
        assert src is not None, f"unfilled source for rule {child_ridx}"
        src_bytes = bytes(out[src : src + length])
        for d in dsts:
            out[d : d + length] = src_bytes

    return bytes(out), {
        "full_period": True,
        "nr": nr,
        "phase_records": phase_records_cnt,
        "phase_entries": phase_entries_cnt,
        "max_space_ratio": max_space_ratio,
    }


def check_exhaustive():
    """Verify phase-native one-scan writer on exhaustive small columns and long texts."""
    total = 0
    full_period = 0
    phase_recs_total = 0
    phase_entries_total = 0
    max_ratio = 0.0

    # Binary columns up to length 10 (all primary rows)
    for n in range(1, 11):
        for mask in range(1 << n):
            L = [(mask >> i) & 1 for i in range(n)]
            for p in range(n):
                want = direct_ibwt(L, p)
                got, st = cells_phase_grammar_decode(L, p)
                assert got == want, f"MISMATCH binary n={n} L={L} p={p}"
                total += 1
                if st["full_period"]:
                    full_period += 1
                phase_recs_total += st["phase_records"]
                phase_entries_total += st["phase_entries"]
                max_ratio = max(max_ratio, st["max_space_ratio"])

    # Ternary columns up to length 7 (all primary rows)
    for n in range(1, 8):
        for val in range(3**n):
            x = val
            L = []
            for _ in range(n):
                L.append(x % 3)
                x //= 3
            for p in range(n):
                want = direct_ibwt(L, p)
                got, st = cells_phase_grammar_decode(L, p)
                assert got == want, f"MISMATCH ternary n={n} L={L} p={p}"
                total += 1
                if st["full_period"]:
                    full_period += 1
                phase_recs_total += st["phase_records"]
                phase_entries_total += st["phase_entries"]
                max_ratio = max(max_ratio, st["max_space_ratio"])

    # Longer structured/synthetic texts that exercise >16B long phase records heavily!
    long_cases = [
        b"a" * 40 + b"b" + b"".join(bytes([97 + (i % 5)]) + b"x" * 18 for i in range(25)),
        b"".join(
            (
                b'{"id":"Q'
                + str(i).encode()
                + b'","type":"item","val":"'
                + b"a" * (1 + (i % 7))
                + b'"},\n'
            )
            for i in range(80)
        ),
        b"0" + (b"1221" * 12) + b"3" + (b"1221" * 12) + b"4" + (b"1221" * 12),
        b"a" + b"bc" * 20 + b"d" + b"bc" * 20 + b"e" + b"bc" * 15,
    ]
    long_phase_recs = 0
    long_phase_entries = 0
    for idx, txt in enumerate(long_cases):
        L, p = bwt_of(txt)
        want = direct_ibwt(L, p)
        assert want == txt
        got, st = cells_phase_grammar_decode(L, p)
        assert got == want, f"MISMATCH long case {idx}"
        long_phase_recs += st["phase_records"]
        long_phase_entries += st["phase_entries"]
        max_ratio = max(max_ratio, st["max_space_ratio"])

    print(
        f"EXHAUSTIVE + LONG PASS: {total} small cases ({full_period} full-period), "
        f"{len(long_cases)} long cases; phase_records={phase_recs_total + long_phase_recs}, "
        f"phase_entries={phase_entries_total + long_phase_entries}, "
        f"max_inplace_cmd_ratio={max_ratio:.4f} (<= 1.0000 invariant held everywhere)"
    )


def check_q2_nonmonotonicity_witness():
    """Constructive witness for 02:12Z Q2 non-monotonicity.

    Even in the very first phase of a primitive text's BWT, loser widths can alternate
    arbitrarily between 1 and M (2k-1 inversions in a single phase of length 2k).
    """
    M = 10
    # Construct primitive text where the lexicographically largest byte 'z' has runs
    # of alternating widths 1, M, 1, M, 1, M in L, while the rightmost top run of L
    # (rotations starting with 'z') is preceded by a single byte 'a' of width >> sum!
    # Wait: if rotations starting with 'z' are preceded by 'a', then L has a big run of 'a'
    # at the very END of L (rightmost top run), and the bottom-order suffix is ALL runs of 'z'!
    # Let's make 6 buckets of rotations starting with 'b0'..'b5' preceded by 'z' (widths 1,M,1,M,1,M)
    # separated by 'c' runs, AND 80 rotations starting with 'z' preceded by 'a'!
    # Note: every 'z' in the text creates ONE rotation starting with 'z'. To have L='a' before 'z',
    # we put 'az' before each bucket, wait — then 'z' is preceded by 'a', AND what is preceded by 'z'?
    # The character AFTER 'z' is 'b0'..'b5'! So 'azb0', 'azb1', ..., 'azb5'!
    # Then:
    #  - Rotations starting with 'b{idx}' have L = 'z'! (Contiguous runs of 'z' of widths 1, M, 1, M, 1, M!)
    #  - Rotations starting with 'z' ALL come at the very end of F, and EVERY ONE has L = 'a'!
    #    Wait: only if every 'z' is preceded by 'a', which makes ALL rotations starting with 'z' have L='a'
    #    forming ONE single rightmost top run of 'a' of width = sum(z_widths) = 3*(M+1) = 33!
    #    To make it strictly wider than 33, add extra 'a' preceded by 'a' starting with 'zz'? Even simpler:
    #    prepend 'z' to 'z': 'azz' has 'z' preceded by 'a' and 'z' preceded by 'z' — no, just use 'y' as largest-1
    #    and 'z' at end with extra 'az{'! Let's make '{' (123) the largest byte, with 100 occurrences of 'a{...'
    #    and 'z' (122) having alternating runs [1, M, 1, M, 1, M]! Wait: even simpler, make '{' have width 100
    #    in L? No, if top last run is 'a' of width W and bottom last runs are 'z' of widths [1, M, 1, M, 1, M],
    #    we just need ONE extra byte '>' = '{' that ONLY appears after 'a' (say 100 times 'a{00}..a{99}')?
    #    Then '{' is the largest byte in bottom order too. Instead, have 'z' appear as 1, M, 1, M, 1, M
    #    before 'b0'..'b5', and ALSO 100 times 'az...' -> wait: 'az' puts 'a' in L at the 'z...' rows,
    #    so total 'a' at the end of L = total 'z' in text! That gives ra == sum(z_widths)!
    #    So ALL 5 of the first 6 'z'-runs (widths [M, 1, M, 1, M]) are STRICTLY absorbed by that ONE top run 'a'
    #    in the VERY FIRST PHASE of induction (before the 6th run ties)!
    parts = [b"0"]
    for idx in range(6):
        w = M if (idx % 2 == 1) else 1
        for r in range(w):
            parts.append(f"azb{idx}_{r:02d}!".encode())
        # Separator between b{idx} buckets: 'b{idx}x' preceded by 'c' (not 'z')
        parts.append(f"cb{idx}x".encode())
    txt = b"".join(parts)
    L, p = bwt_of(txt)
    n = len(L)
    runs = []
    i = 0
    while i < n:
        j = i + 1
        while j < n and L[j] == L[i]:
            j += 1
        if i <= p < j:
            if p > i:
                runs.append((L[i], p - i, False))
            runs.append((L[i], 1, True))
            if j > p + 1:
                runs.append((L[i], j - p - 1, False))
        else:
            runs.append((L[i], j - i, False))
        i = j

    z_runs = [r[1] for r in runs if r[0] == ord("z") and not r[2]]
    bot_ids = sorted(range(len(runs)), key=lambda idx: runs[idx][0])
    width = [r[1] for r in runs]
    mark = [r[2] for r in runs]
    top_prev = [None] + list(range(len(runs) - 1))
    bot_prev = [None] * len(runs)
    for pos_b, lid in enumerate(bot_ids):
        if pos_b > 0:
            bot_prev[lid] = bot_ids[pos_b - 1]
    t_other = list(range(len(runs)))
    b_top = list(range(len(runs)))
    sa, sb = len(runs) - 1, bot_ids[-1]
    first_phase = None
    cur_key = None
    cur_ws = []
    while True:
        na, ra, a_mark, bs = top_prev[sa], width[sa], mark[sa], t_other[sa]
        nb, ts = bot_prev[sb], b_top[sb]
        rb, b_mark = width[ts], mark[ts]
        fa, fb = sa, sb
        if bs == sb:
            if a_mark:
                break
            if first_phase is None and len(cur_ws) >= 2:
                first_phase = list(cur_ws)
            cur_key, cur_ws = None, []
            sa, sb = na, nb
            continue
        while True:
            if (not a_mark) and (not b_mark) and ra != rb:
                k = (0, fa) if ra > rb else (1, fb)
                lw = rb if ra > rb else ra
                if k == cur_key:
                    cur_ws.append(lw)
                else:
                    if first_phase is None and len(cur_ws) >= 2:
                        first_phase = list(cur_ws)
                    cur_key, cur_ws = k, [lw]
            else:
                if first_phase is None and len(cur_ws) >= 2:
                    first_phase = list(cur_ws)
                cur_key, cur_ws = None, []
            cm = a_mark or b_mark
            if ra == rb:
                width[ts] = ra
                mark[ts] = cm
                t_other[ts] = bs
                b_top[bs] = ts
                sa, sb = na, nb
                break
            elif ra > rb:
                width[ts] = rb
                mark[ts] = cm
                t_other[ts] = bs
                bot_prev[fb] = bot_prev[bs]
                bot_prev[bs] = fb
                b_top[bs] = ts
                bs = fb
                ra -= rb
                s = nb
                fb = s
                nb = bot_prev[s]
                ts = b_top[s]
                rb = width[ts]
                b_mark = mark[ts]
            else:
                b_top[bs] = ts
                top_prev[fa] = top_prev[ts]
                top_prev[ts] = fa
                width[ts] = ra
                mark[ts] = cm
                t_other[ts] = bs
                ts = fa
                rb -= ra
                s = na
                fa = s
                na = top_prev[s]
                ra = width[s]
                a_mark = mark[s]
                bs = t_other[s]
    ups = sum(1 for a, b in zip(first_phase, first_phase[1:]) if b > a)
    downs = sum(1 for a, b in zip(first_phase, first_phase[1:]) if b < a)
    assert ups >= 2 and downs >= 2, f"expected alternating witness phase, got {first_phase}"
    print(
        f"Q2 NON-MONOTONICITY WITNESS PASS: text_len={len(txt)}, z_run_widths={z_runs}, "
        f"very_first_phase_widths={first_phase}, ups={ups}, downs={downs}"
    )


if __name__ == "__main__":
    check_exhaustive()
    check_q2_nonmonotonicity_witness()
