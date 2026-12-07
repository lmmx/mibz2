#!/usr/bin/env python3
"""Exhaustive check of the induction-band / derived-run correspondence.

Endpoint induction is the Stage 1 reference `endpoint_first_return`
(research/permutation-constructor-probes/top3gram-flat-c32/endpoint_ref.py), fed the maximal
labelled bands of FL exactly as v4d is (one band per run of L). Everything it is compared with
is computed independently here by spelling excursions over FL.

Usage: python3 -I check.py [--quick] [--seed N] > data/check.json
"""

import argparse
import itertools
import json
import random
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
REF = ROOT / "research/permutation-constructor-probes/top3gram-flat-c32"
sys.path.insert(0, str(REF))
sys.path.insert(0, str(ROOT / "research/labelled-interval-contracts"))

import endpoint_ref  # noqa: E402
from first_return import Domain, Words, sparse  # noqa: E402
from top3gram import column_map  # noqa: E402


# ---------------------------------------------------------------- texts and BWT

def lyndon_words(alpha, n):
    """Duval's generator: all Lyndon words of length exactly n over range(alpha)."""
    w = [-1]
    while w:
        w[-1] += 1
        m = len(w)
        if m == n:
            yield tuple(w)
        while len(w) < n:
            w.append(w[len(w) - m])
        while w and w[-1] == alpha - 1:
            w.pop()


def bwt(text):
    n = len(text)
    rots = sorted(range(n), key=lambda r: text[r:] + text[:r])
    col = [text[(r - 1) % n] for r in rots]
    return col, rots.index(0)


class Block:
    def __init__(self, column):
        self.n = len(column)
        self.L = list(column)
        self.fl, labels = column_map(self.L)
        self.F = [lab[0] for lab in labels]
        self.lf = [0] * self.n
        for i, j in enumerate(self.fl):
            self.lf[j] = i
        # cycle id of every row
        self.cyc = [-1] * self.n
        c = 0
        for s in range(self.n):
            if self.cyc[s] < 0:
                x = s
                while self.cyc[x] < 0:
                    self.cyc[x] = c
                    x = self.fl[x]
                c += 1
        self.ncycles = c

    def prefix(self, row, k):
        out, x = [], row
        for _ in range(k):
            out.append(self.F[x])
            x = self.fl[x]
        return tuple(out)

    def context_interval(self, w):
        rows = [i for i in range(self.n) if self.prefix(i, len(w)) == w]
        if not rows:
            return None
        assert rows == list(range(rows[0], rows[-1] + 1))
        return rows[0], rows[-1] + 1

    def runs_L(self):
        return 1 + sum(self.L[i] != self.L[i - 1] for i in range(1, self.n))


# ---------------------------------------------------------------- first return, spelled

def spelled_return(blk, anchors):
    """Per anchor: (next anchor, word bytes) by walking FL. anchors is a set."""
    out = {}
    for x in anchors:
        y, word = x, []
        while True:
            word.append(blk.F[y])
            y = blk.fl[y]
            if y in anchors:
                break
        out[x] = (y, bytes(word))
    return out


def maximal_band_count(ret, order):
    """Maximal labelled slope-1 bands in the compact coordinates given by `order`."""
    pos = {x: i for i, x in enumerate(order)}
    count, prev = 0, None
    for x in order:
        nxt, word = ret[x]
        cur = (pos[nxt], word)
        if prev is None or not (prev[1] == word and prev[0] + 1 == cur[0]):
            count += 1
        prev = cur
    return count


def maximal_bands(ret, order):
    pos = {x: i for i, x in enumerate(order)}
    bands, prev = [], None
    for x in order:
        nxt, word = ret[x]
        if prev is not None and prev[1] == word and pos[prev[0]] + 1 == pos[nxt]:
            bands[-1].append(x)
        else:
            bands.append([x])
        prev = (nxt, word)
    return bands


def derived_column(blk, lo, hi):
    """L_D on I = [lo, hi): word of the excursion arriving at each row, in row order.

    Codes are ranks of complete return words r·w in lexicographic order, computed by sorting
    the distinct spelled words (independently of the induction)."""
    anchors = set(range(lo, hi))
    ret = spelled_return(blk, anchors)
    arriving = {}
    for x, (y, word) in ret.items():
        arriving[y] = word
    col = [arriving.get(j) for j in range(lo, hi)]
    return col, ret


def runs(seq):
    return sum(1 for i in range(len(seq)) if i == 0 or seq[i] != seq[i - 1])


# ---------------------------------------------------------------- endpoint induction

def endpoint_bands(blk, anchor_rows):
    """Run the reference endpoint induction; return (surviving compact bands, per-anchor map)."""
    words = Words()
    labels = [bytes([blk.F[i]]) for i in range(blk.n)]
    bands_in = sparse.from_rows(list(range(blk.n)), blk.fl, labels, words)
    domain = Domain(blk.n, [(0, blk.n)])
    anchors = Domain(blk.n, sparse.cover((x, x + 1) for x in sorted(anchor_rows)))
    res, counts = endpoint_ref.endpoint_first_return(bands_in, domain, anchors, words, spirals=True)
    per = {x: (x + b.delta, words.expand(b.word)) for b in res for x in range(b.lo, b.hi)}
    return counts.surviving_nodes, per, len(bands_in)


# ---------------------------------------------------------------- predictions

def projection_cut_count(blk, lo, hi):
    """Claim (c): |{pi_A(y) : y in Cut} ∪ {lo}| with Cut = FL band starts + boundary preimages."""
    anchors = range(lo, hi)
    starts = [0] + [i for i in range(1, blk.n)
                    if blk.F[i] != blk.F[i - 1] or blk.fl[i] != blk.fl[i - 1] + 1]
    cut = set(starts)
    if lo > 0:
        cut.add(blk.lf[lo])
    if hi < blk.n:
        cut.add(blk.lf[hi])
    proj = {lo}
    for y in cut:
        x, steps = y, 0
        while not (lo <= x < hi):
            x = blk.lf[x]
            steps += 1
            if steps > blk.n:
                x = None  # cycle misses A
                break
        if x is not None:
            proj.add(x)
    return len(proj), len(starts)


# ---------------------------------------------------------------- one block

def contexts(blk, maxlen):
    seen = set()
    for k in range(1, maxlen + 1):
        for i in range(blk.n):
            w = blk.prefix(i, k)
            if w not in seen:
                seen.add(w)
                yield w


def check_block(blk, maxlen, tally, examples, marks, label):
    r = blk.runs_L()
    for w in contexts(blk, maxlen):
        lo, hi = blk.context_interval(w)
        I = set(range(lo, hi))
        covered = {blk.cyc[x] for x in I}
        all_cycles = len(covered) == blk.ncycles
        LD, ret_I = derived_column(blk, lo, hi)
        rD = runs(LD)
        E_I, per_I, nb = endpoint_bands(blk, I)
        assert per_I == ret_I, (label, w)
        M_I = maximal_band_count(ret_I, sorted(I))
        P_I, nstarts = projection_cut_count(blk, lo, hi)
        assert nb == nstarts == r
        key = "interval_all_cycles" if all_cycles else "interval_missing_cycles"
        tally[key + "_cases"] += 1
        ok_a = E_I == M_I
        ok_b = M_I == rD
        ok_c = P_I == E_I
        bound = rD <= r + 2
        for name, ok in (("a", ok_a), ("b", ok_b), ("c", ok_c), ("bound", bound)):
            if not ok:
                tally[f"{key}_fail_{name}"] += 1
                if len(examples[f"{key}_fail_{name}"]) < 5:
                    examples[f"{key}_fail_{name}"].append(
                        {"case": label, "w": list(w), "I": [lo, hi], "E": E_I, "M": M_I,
                         "rD": rD, "P": P_I, "r": r})
        tally["max_rD_minus_r"] = max(tally["max_rD_minus_r"], rD - r)
        if rD - r >= 1 and len(examples["rD_exceeds_r"]) < 5:
            examples["rD_exceeds_r"].append({"case": label, "w": list(w), "I": [lo, hi],
                                             "rD": rD, "r": r})

        if not marks:
            continue
        bands_I = maximal_bands(ret_I, sorted(I))
        band_of = {x: b for b in bands_I for x in b}
        for p in range(blk.n):
            if p in I:
                continue
            A = I | {p}
            order = sorted(A)
            E, per, _ = endpoint_bands(blk, A)
            ret = spelled_return(blk, A)
            assert per == ret
            M = maximal_band_count(ret, order)
            adjacent = p == lo - 1 or p == hi
            mu = 0
            if blk.cyc[p] in covered:
                # split anchor: the I-row whose excursion passes p
                x = p
                while x not in I:
                    x = blk.lf[x]
                b = band_of[x]
                delta = (x != b[0]) + (x != b[-1])
                # mu: the split anchor's shortened word s1 joins the I-neighbour on p's side
                s1 = ret[x][1]
                pos = {y: i for i, y in enumerate(order)}
                nb = x - 1 if p > hi - 1 else x + 1
                if nb in I and ret[nb][1] == s1:
                    gap = pos[p] - pos[ret[nb][0]]
                    mu = int(gap == (1 if nb < x else -1))
                predM = rD + 1 + delta - mu
                pred = predM + (0 if adjacent else mu)
                kind = "meeting"
            else:
                pred, predM, delta, kind = rD + 1, rD + 1, 0, "disjoint"
            k2 = f"{key}_mark_{kind}"
            tally[k2 + "_cases"] += 1
            tally[f"{k2}_delta{delta}"] += 1
            tally[f"{k2}_mu{mu}_{'rowadjacent' if adjacent else 'separated'}"] += 1
            if M != predM:
                tally[k2 + "_fail_maximal_count"] += 1
                if len(examples[k2 + "_fail_maximal_count"]) < 5:
                    examples[k2 + "_fail_maximal_count"].append(
                        {"case": label, "w": list(w), "I": [lo, hi], "p": p, "M": M,
                         "predM": predM, "rD": rD, "delta": delta, "mu": mu})
            if E != pred:
                tally[k2 + "_fail_count"] += 1
                if len(examples[k2 + "_fail_count"]) < 5:
                    examples[k2 + "_fail_count"].append(
                        {"case": label, "w": list(w), "I": [lo, hi], "p": p, "E": E,
                         "pred": pred, "rD": rD, "delta": delta})
            if M != E:
                assert not adjacent, "an interval A' must give maximal bands"
                tally[k2 + "_nonmaximal"] += 1
                tally[k2 + "_nonmaximal_by"] = max(tally[k2 + "_nonmaximal_by"], E - M)
                if len(examples[k2 + "_nonmaximal"]) < 5:
                    examples[k2 + "_nonmaximal"].append(
                        {"case": label, "L": list(blk.L), "w": list(w), "I": [lo, hi], "p": p,
                         "E": E, "M": M, "rD": rD, "delta": delta})


def check_nonintervals(blk, rng, tally, examples, label, trials):
    """Hypothesis check: drop 'A is an interval'. Random row subsets."""
    for _ in range(trials):
        size = rng.randrange(1, blk.n + 1)
        A = set(rng.sample(range(blk.n), size))
        E, per, _ = endpoint_bands(blk, A)
        ret = spelled_return(blk, A)
        assert per == ret
        M = maximal_band_count(ret, sorted(A))
        tally["subset_cases"] += 1
        if E != M:
            tally["subset_nonmaximal"] += 1
            if len(examples["subset_nonmaximal"]) < 5:
                examples["subset_nonmaximal"].append(
                    {"case": label, "L": list(blk.L), "A": sorted(A), "E": E, "M": M})


def check_all_intervals(blk, tally, examples, label):
    """Claims (a) and (c) on every row interval, not only context sections; bound tightness."""
    r = blk.runs_L()
    for a in range(blk.n):
        for b in range(a + 1, blk.n + 1):
            A = set(range(a, b))
            E, per, _ = endpoint_bands(blk, A)
            ret = spelled_return(blk, A)
            assert per == ret
            M = maximal_band_count(ret, list(range(a, b)))
            P, _ = projection_cut_count(blk, a, b)
            tally["any_interval_cases"] += 1
            if not (E == M == P):
                tally["any_interval_fail"] += 1
                if len(examples["any_interval_fail"]) < 5:
                    examples["any_interval_fail"].append(
                        {"case": label, "I": [a, b], "E": E, "M": M, "P": P})
            tally["any_interval_max_bands_minus_r"] = max(
                tally["any_interval_max_bands_minus_r"], M - r)
            if M - r == 2 and len(examples["any_interval_bands_eq_r_plus_2"]) < 3:
                examples["any_interval_bands_eq_r_plus_2"].append(
                    {"case": label, "L": list(blk.L), "I": [a, b], "bands": M, "r": r})


class Generic(Block):
    """An arbitrary labelled permutation: drops 'FL is the standard permutation of a column'."""

    def __init__(self, fl, F):
        self.n, self.fl, self.F = len(fl), list(fl), list(F)
        self.lf = [0] * self.n
        for i, j in enumerate(fl):
            self.lf[j] = i


def check_generic(nmax, tally, examples):
    for n in range(2, nmax + 1):
        for perm in itertools.permutations(range(n)):
            for F in itertools.product((0, 1), repeat=n):
                g = Generic(perm, F)
                standard = list(perm) == sorted(range(n), key=lambda i: (F[i], perm[i])) and \
                    list(F) == sorted(F) and all(
                        perm[i] < perm[i + 1] for i in range(n - 1) if F[i] == F[i + 1])
                for a in range(n):
                    for b in range(a + 1, n + 1):
                        A = set(range(a, b))
                        E, per, _ = endpoint_bands(g, A)
                        ret = spelled_return(g, A)
                        assert per == ret
                        M = maximal_band_count(ret, list(range(a, b)))
                        key = "generic_standard" if standard else "generic_nonstandard"
                        tally[key + "_cases"] += 1
                        if E != M:
                            tally[key + "_nonmaximal"] += 1
                            if len(examples[key + "_nonmaximal"]) < 3:
                                examples[key + "_nonmaximal"].append(
                                    {"fl": list(perm), "F": list(F), "I": [a, b], "E": E,
                                     "M": M})


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--quick", action="store_true")
    ap.add_argument("--seed", type=int, default=20261206)
    args = ap.parse_args()
    tally, examples = Counter(), {}
    tally["max_rD_minus_r"] = -10**9
    tally["any_interval_max_bands_minus_r"] = -10**9
    examples = type("E", (dict,), {"__missing__": lambda s, k: s.setdefault(k, [])})()
    rng = random.Random(args.seed)
    suites = []

    bin_max, ter_max = (9, 6) if args.quick else (14, 9)
    for alpha, nmax in ((2, bin_max), (3, ter_max)):
        cases = 0
        for n in range(2, nmax + 1):
            for lw in lyndon_words(alpha, n):
                col, _ = bwt(list(lw))
                blk = Block(col)
                label = f"lyndon{alpha}:{''.join(map(str, lw))}"
                check_block(blk, 3, tally, examples, marks=True, label=label)
                if n <= 8:
                    check_nonintervals(blk, rng, tally, examples, label, 4)
                if n <= (8 if args.quick else 11):
                    check_all_intervals(blk, tally, examples, label)
                cases += 1
        suites.append({"suite": f"primitive alpha={alpha} n=2..{nmax} (Lyndon, all marks)",
                       "texts": cases})

    # Non-primitive and multi-cycle: every binary L column of length 2..10 (extended BWT).
    ncols = 0
    for n in range(2, (8 if args.quick else 10) + 1):
        for col in itertools.product((0, 1), repeat=n):
            blk = Block(col)
            if blk.ncycles == 1:
                continue
            check_block(blk, 3, tally, examples, marks=n <= 8, label=f"col:{''.join(map(str, col))}")
            ncols += 1
    suites.append({"suite": "multi-cycle binary L columns (extended BWT)", "columns": ncols})

    check_generic(4 if args.quick else 6, tally, examples)
    suites.append({"suite": "arbitrary labelled permutations n=2..%d, binary F, all intervals"
                   % (4 if args.quick else 6)})

    seeded = 0
    for _ in range(200 if args.quick else 2000):
        n = rng.randrange(15, 201)
        alpha = rng.randrange(2, 7)
        text = [rng.randrange(alpha) for _ in range(n)]
        if rng.random() < 0.5:  # low-entropy, repetitive inputs as well
            base = [rng.randrange(alpha) for _ in range(rng.randrange(2, 9))]
            text = [(base[i % len(base)] if rng.random() < 0.9 else rng.randrange(alpha))
                    for i in range(n)]
        col, _ = bwt(text)
        blk = Block(col)
        check_block(blk, 3, tally, examples, marks=False, label=f"seeded:{seeded}")
        seeded += 1
    suites.append({"suite": "seeded n=15..200 alpha=2..6, contexts |w|<=3", "texts": seeded})

    print(json.dumps({"suites": suites, "tally": dict(sorted(tally.items())),
                      "examples": dict(sorted(examples.items()))}, indent=1))


if __name__ == "__main__":
    main()
