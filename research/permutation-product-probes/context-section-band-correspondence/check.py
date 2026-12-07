#!/usr/bin/env python3
"""Exhaustive check: last-column endpoint induction onto a first-column context
section has exactly the runs of the derived column as its surviving bands.

Oracle: the frozen v4 Stage 1 reference `endpoint_first_return`
(research/permutation-constructor-probes/top3gram-flat-c32/endpoint_ref.py).
The derived column is computed independently by walking each excursion.
See protocol.md for the frozen predictions P1-P3.
"""

import importlib.util
import itertools
import json
import random
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location(
    "endpoint_ref", ROOT / "permutation-constructor-probes/top3gram-flat-c32/endpoint_ref.py"
)
endpoint_ref = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(endpoint_ref)
sparse = endpoint_ref.sparse
Domain, Words = endpoint_ref.Domain, endpoint_ref.Words


def bwt(text):
    """Column of sorted cyclic rotations (ties by index) and the primary row."""
    n = len(text)
    order = sorted(range(n), key=lambda i: (text[i:] + text[:i], i))
    column = bytes(text[(i - 1) % n] for i in order)
    return column, order.index(0)


def forward(column):
    # Stable sort of L positions = FL; label of row x is F[x].
    fl = sorted(range(len(column)), key=lambda row: column[row])
    labels = [column[fl[x]] for x in range(len(column))]
    return fl, labels


def context_interval(fl, labels, w):
    n, rows = len(fl), []
    for x in range(n):
        y, ok = x, True
        for ch in w:
            if labels[y] != ch:
                ok = False
                break
            y = fl[y]
        if ok:
            rows.append(x)
    if rows:
        assert rows == list(range(rows[0], rows[-1] + 1)), "context set not an interval"
    return rows


def induced(fl, labels, anchors):
    """Forward first return to the anchor set: target and label bytes per anchor."""
    aset, out = set(anchors), {}
    for a in anchors:
        y, word = fl[a], bytearray([labels[a]])
        while y not in aset:
            word.append(labels[y])
            y = fl[y]
        out[a] = (y, bytes(word))
    return out


def coarsest(anchors, ret):
    """Maximal runs in anchor order with equal label and unit-slope coordinates."""
    coord = {a: i for i, a in enumerate(anchors)}
    bands, prev = [], None
    for a in anchors:
        t, word = ret[a]
        if prev is not None and prev[1] == word and coord[t] == coord[prev[0]] + 1:
            bands[-1].append(a)
        else:
            bands.append([a])
        prev = (t, word)
    return bands


def derived_runs(rows, ret):
    """Runs of L_D: at each w-row, the return word that arrives there."""
    arriving = {t: word for (t, word) in ret.values()}
    col = [arriving[x] for x in rows]
    return sum(1 for i in range(len(col)) if i == 0 or col[i] != col[i - 1]), col


def endpoint_bands(column, fl, labels, anchors, spirals):
    n = len(column)
    intervals = []
    for a in anchors:
        if intervals and intervals[-1][1] == a:
            intervals[-1] = (intervals[-1][0], a + 1)
        else:
            intervals.append((a, a + 1))
    words = Words()
    bands = sparse.from_rows(range(n), fl, [bytes([b]) for b in labels], words)
    result, counts = endpoint_ref.endpoint_first_return(
        bands, Domain(n, [(0, n)]), Domain(n, intervals), words, spirals=spirals
    )
    return counts.surviving_nodes, result, words


def cycles_of(fl):
    seen, cyc = [False] * len(fl), [0] * len(fl)
    c = 0
    for x in range(len(fl)):
        if not seen[x]:
            y = x
            while not seen[y]:
                seen[y], cyc[y] = True, c
                y = fl[y]
            c += 1
    return cyc, c


def check_case(column, p, w, tally, failures, tag):
    n = len(column)
    fl, labels = forward(column)
    rows = context_interval(fl, labels, w)
    if not rows:
        return
    cyc, ncyc = cycles_of(fl)
    meets = {cyc[x] for x in rows}
    inside = p in rows
    anchors = sorted(set(rows) | {p})

    ret_i = induced(fl, labels, rows)
    r_d, _ = derived_runs(rows, ret_i)
    coarse_i = coarsest(rows, ret_i)
    s_i, _, _ = endpoint_bands(column, fl, labels, rows, spirals=True)

    ret_a = induced(fl, labels, anchors)
    s_a, _, _ = endpoint_bands(column, fl, labels, anchors, spirals=True)
    s_a_ns, _, _ = endpoint_bands(column, fl, labels, anchors, spirals=False)
    coarse_a = coarsest(anchors, ret_a)

    if inside:
        pcase, nu, pred = "inside", 0, r_d
    elif cyc[p] not in meets:
        pcase, nu, pred = "outside_disjoint", 0, r_d + 1
    else:
        s = next(x for x in rows if ret_a[x][0] == p)
        band = next(b for b in coarse_i if s in b)
        nu = (s != band[0]) + (s != band[-1])
        pcase, pred = "outside_meeting", r_d + 1 + nu

    adjacent = (not inside) and (p == rows[0] - 1 or p == rows[-1] + 1)
    key = (tag, pcase, nu, "adjacent" if adjacent else "separate")
    tally[key] = tally.get(key, 0) + 1
    ok = {
        "P1": s_i == r_d,
        "P2_frozen": s_a == pred and s_a_ns == s_a,
        "P3": len(coarse_i) == r_d,
        "coarse_A_le_S": len(coarse_a) <= s_a,
        # Restated theorem (after the frozen P2 counterexample): exact unless p is
        # row-adjacent to I(w); then A is one interval, S equals the coarsest
        # partition, and at most one merge removes a band.
        "P2_restated": s_a_ns == s_a and (
            s_a == pred if not adjacent else (s_a == len(coarse_a) and s_a in (pred, pred - 1))
        ),
    }
    # Dictionary: distinct byte words on A versus on I(w).
    words_i = {wd for (_, wd) in ret_i.values()}
    words_a = {wd for (_, wd) in ret_a.values()}
    if pcase == "inside":
        wpred = len(words_i)
    elif pcase == "outside_disjoint":
        wpred = len(words_i) + 1
    else:
        r_full = ret_i[s][1]
        r1 = ret_a[s][1]
        freq1 = sum(1 for (_, wd) in ret_i.values() if wd == r_full) == 1
        wpred = len(words_i) + 1 + (r1 not in words_i) - freq1
    ok["W"] = len(words_a) == wpred
    if not ok["P2_frozen"]:
        k2 = (tag, "P2_frozen_miss", "adjacent" if adjacent else "separate", s_a - pred)
        tally[k2] = tally.get(k2, 0) + 1
    if len(coarse_a) < s_a:
        tally[(tag, "coarse_A_strictly_coarser")] = tally.get((tag, "coarse_A_strictly_coarser"), 0) + 1
    if not all(v for k, v in ok.items() if k != "P2_frozen"):
        failures.append(
            {
                "tag": tag, "column": column.decode("latin1"), "p": p, "w": w.decode("latin1"),
                "pcase": pcase, "nu": nu, "r_d": r_d, "S_I": s_i, "S_A": s_a,
                "S_A_nospiral": s_a_ns, "pred": pred, "coarse_I": len(coarse_i),
                "coarse_A": len(coarse_a), "cycles": ncyc, "ok": ok,
            }
        )


def surviving_and_counts(column, fl, labels, rows):
    n = len(column)
    words = Words()
    bands = sparse.from_rows(range(n), fl, [bytes([b]) for b in labels], words)
    _, counts = endpoint_ref.endpoint_first_return(
        bands, Domain(n, [(0, n)]), Domain(n, [(rows[0], rows[-1] + 1)]), words, spirals=False
    )
    return counts


def check_interval(column, lo, hi, tally, failures, tag, outer=None):
    """T1: on any row interval, surviving bands equal the coarsest partition.
    T2: steps >= initial - surviving (one node removed per step at most).
    T3: nested intervals: coarsest(J') <= coarsest(J) + 4; coarsest([0,n)) = r(L)."""
    fl, labels = forward(column)
    rows = list(range(lo, hi))
    s, _, _ = endpoint_bands(column, fl, labels, rows, spirals=True)
    c = len(coarsest(rows, induced(fl, labels, rows)))
    cnt = surviving_and_counts(column, fl, labels, rows)
    r_l = sum(1 for i in range(len(column)) if i == 0 or column[i] != column[i - 1])
    full = len(coarsest(list(range(len(column))), induced(fl, labels, list(range(len(column))))))
    ok = {
        "T1": s == c,
        "T2": cnt.steps >= cnt.initial_nodes - cnt.surviving_nodes,
        "T3_full": full == r_l,
        "T3_bound": c <= r_l + 4,
    }
    if outer is not None:
        olo, ohi = outer
        orows = list(range(olo, ohi))
        oc = len(coarsest(orows, induced(fl, labels, orows)))
        ok["T3_nested"] = c <= oc + 4
    for k, v in ok.items():
        key = (tag, k, v)
        tally[key] = tally.get(key, 0) + 1
    if not all(ok.values()):
        failures.append({"tag": tag, "pcase": "T", "column": column.decode("latin1"),
                         "lo": lo, "hi": hi, "S": s, "coarse": c, "ok": ok})


def factors(text, kmax=3):
    n, out = len(text), set()
    for k in range(1, kmax + 1):
        for i in range(n):
            out.add(bytes(text[(i + j) % n] for j in range(k)))
    return sorted(out)


def primitive_necklaces(alpha, n):
    for t in itertools.product(alpha, repeat=n):
        s = bytes(t)
        rots = [s[i:] + s[:i] for i in range(n)]
        if s == min(rots) and len(set(rots)) == n:
            yield s


def run():
    tally, failures = {}, []
    # Exhaustive: every primitive necklace, every rotation as primary, every w.
    for alpha, nmax in ((b"ab", 12), (b"abc", 7)):
        for n in range(2, nmax + 1):
            for neck in primitive_necklaces(alpha, n):
                ws = factors(neck)
                for r in range(n):
                    text = neck[r:] + neck[:r]
                    column, p = bwt(text)
                    for w in ws:
                        check_case(column, p, w, tally, failures, "exhaustive")
                    if r == 0 and n <= 9:
                        for lo in range(n):
                            for hi in range(lo + 1, n + 1):
                                check_interval(column, lo, hi, tally, failures, "exhaustive",
                                               outer=(max(0, lo - 1), min(n, hi + 1)))
    # Seeded random primitive texts, skewed alphabets, larger n.
    rng = random.Random(20261206)
    done = 0
    while done < 1500:
        n = rng.randint(20, 400)
        sigma = rng.choice([2, 3, 4, 6])
        weights = [rng.random() ** 2 + 0.02 for _ in range(sigma)]
        text = bytes(rng.choices(range(97, 97 + sigma), weights=weights, k=n))
        if len({text[i:] + text[:i] for i in range(n)}) != n:
            continue
        column, p = bwt(text)
        fl, labels = forward(column)
        keys = Counter(
            bytes([labels[x], labels[fl[x]], labels[fl[fl[x]]]]) for x in range(n)
        )
        top = max(keys.items(), key=lambda kv: (kv[1], kv[0]))[0]
        for w in {top, top[:1], top[:2]}:
            check_case(column, p, w, tally, failures, "random")
        lo = rng.randrange(n)
        hi = rng.randint(lo + 1, n)
        check_interval(column, lo, hi, tally, failures, "random",
                       outer=(rng.randint(0, lo), rng.randint(hi, n)))
        done += 1
    # Non-primitive and multi-cycle columns: recorded, not claimed.
    for alpha, nmax in ((b"ab", 10),):
        for n in range(2, nmax + 1):
            for t in itertools.product(alpha, repeat=n):
                column = bytes(t)
                fl, _ = forward(column)
                _, ncyc = cycles_of(fl)
                if ncyc == 1:
                    continue
                for p in range(n):
                    for w in (b"a", b"b", b"ab", b"ba", b"aab"):
                        check_case(column, p, w, tally, failures, "multicycle")
                for lo in range(n):
                    for hi in range(lo + 1, n + 1):
                        check_interval(column, lo, hi, tally, failures, "multicycle")
    return tally, failures


if __name__ == "__main__":
    tally, failures = run()
    out = {
        "tally": {"|".join(map(str, k)): v for k, v in sorted(tally.items(), key=str)},
        "failures": failures[:200],
        "failure_count": len(failures),
        "failures_by_tag_pcase": Counter(f"{f['tag']}|{f['pcase']}" for f in failures),
    }
    dest = Path(__file__).resolve().parent / "data" / "check.json"
    dest.parent.mkdir(exist_ok=True)
    dest.write_text(json.dumps(out, indent=1, default=str) + "\n")
    print(json.dumps({k: out[k] for k in ("tally", "failure_count", "failures_by_tag_pcase")}, indent=1, default=str))
    sys.exit(0)
