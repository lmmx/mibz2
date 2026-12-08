"""Independent row-level reference for rounds.cpp (T1), and an exhaustive/random comparison.

The exchange is held as a permutation pi on rows 0..m-1 with an explicit letter label per row
(each cell a letter). Tops are maximal runs of equal label in row order; bottoms are their
images. Segments cut [0, m) where a top boundary and a bottom boundary coincide. A round takes
segments largest first (rows), skipping any that hold a letter's top and image, and any linked
to an already taken segment by a letter (top in one, image in the other). The "chains" variant
first takes every eligible exact segment (one top band equal to one bottom band) without
conflicts among them. Removal is the first return of pi to the complement, labels becoming the
tuple of labels met. No eligible segment: one right-end Rauzy step.

Usage: python3 -I ref_check.py ROUNDS_EXE [N_RANDOM]
Compares every round's (m, d, segments, eligible, taken, exact_taken, removed, rho, fallback)
for both variants on all binary columns to length 10, ternary to length 7 that are single-cycle
BWTs of some primitive word, plus N_RANDOM random texts.
"""

import itertools
import os
import random
import subprocess
import sys
import tempfile


def bwt(t):
    n = len(t)
    rots = sorted(range(n), key=lambda i: t[i:] + t[:i])
    return [t[(i - 1) % n] for i in rots]


def lf(L):
    n = len(L)
    order = sorted(range(n), key=lambda i: (L[i], i))
    pi = [0] * n
    for pos, i in enumerate(order):
        pi[i] = pos
    return pi


def single_cycle(pi):
    x, k = 0, 0
    while True:
        x = pi[x]
        k += 1
        if x == 0:
            return k == len(pi)


def bands_of(label):
    # maximal runs of equal label in row order: list of (start, width)
    out = []
    for x, lab in enumerate(label):
        if out and label[out[-1][0]] == lab:
            out[-1][1] += 1
        else:
            out.append([x, 1])
    return out


def round_once(pi, label, chains, only_exact=False, none_if_empty=False):
    m = len(pi)
    tops = bands_of(label)
    # letters are labels; with unmerged cells every label is one maximal run
    top_cuts = {s for s, _ in tops if s > 0}
    imgs = {}
    for s, w in tops:
        imgs[label[s]] = (pi[s], w)
    bot_cuts = {s for s, _ in imgs.values() if s > 0}
    cuts = [0] + sorted(top_cuts & bot_cuts) + [m]
    segs = list(zip(cuts, cuts[1:]))

    def seg_of(x):
        for g, (a, b) in enumerate(segs):
            if a <= x < b:
                return g
        raise AssertionError

    seg_t = {label[s]: seg_of(s) for s, _ in tops}
    seg_b = {lab: seg_of(s) for lab, (s, _) in imgs.items()}
    elig = [all(not (seg_t[l] == g and seg_b[l] == g) for l in seg_t) for g in range(len(segs))]
    ntop = [sum(1 for l in seg_t if seg_t[l] == g) for g in range(len(segs))]
    nbot = [sum(1 for l in seg_b if seg_b[l] == g) for g in range(len(segs))]
    taken = set()
    exact = 0
    if chains:
        for g in range(len(segs)):
            if elig[g] and ntop[g] == 1 and nbot[g] == 1:
                taken.add(g)
                exact += 1
        if exact == len(segs):
            taken.discard(len(segs) - 1)
            exact -= 1

    def conflicts(g):
        for l in seg_t:
            if seg_t[l] == g and seg_b[l] in taken:
                return True
            if seg_b[l] == g and seg_t[l] in taken:
                return True
        return False

    order = sorted((g for g in range(len(segs)) if elig[g] and g not in taken),
                   key=lambda g: (-(segs[g][1] - segs[g][0]), g))
    for g in order:
        if only_exact:
            break
        if not conflicts(g):
            taken.add(g)
    # routing alphabet: top indices in bottom order
    top_index = {label[s]: i for i, (s, _) in enumerate(tops)}
    beta = [top_index[l] for l in sorted(imgs, key=lambda l: imgs[l][0])]
    rho = 1 + sum(1 for a, b in zip(beta, beta[1:]) if a > b)
    stat = dict(m=m, d=len(tops), segments=len(segs), eligible=sum(elig), taken=len(taken),
                exact_taken=exact, rho=rho, fallback=0)
    U = set()
    for g in taken:
        U.update(range(*segs[g]))
    if not U and none_if_empty:
        return None
    if not U:
        stat["fallback"] = 1
        a_w = tops[-1][1]
        b_w = next(w for (s, w) in imgs.values() if s + w == m)
        U = set(range(m - min(a_w, b_w), m))
    keep = [x for x in range(m) if x not in U]
    new_index = {x: i for i, x in enumerate(keep)}
    npi, nlab = [], []
    for x in keep:
        y, lab = pi[x], (label[x],)
        while y in U:
            lab = lab + (label[y],)
            y = pi[y]
        npi.append(new_index[y])
        nlab.append(lab)
    # each cell a letter: a new letter is the label tuple; equal tuples are one letter only if
    # contiguous (they are: a cell is an interval)
    stat["removed"] = len(U)
    return npi, nlab, stat


def reference(L, variant):
    pi = lf(L)
    label = []
    for i, (s, w) in enumerate(bands_of(L)):
        label += [("r", i)] * w
    trace = []
    rnd = 0
    while len(pi) > 1:
        if variant == "chainfree":
            got = round_once(pi, label, True, only_exact=True, none_if_empty=True)
            if got is not None:
                pi, label, st = got
                st["fallback"] = 2
                trace.append(st)
                if len(pi) == 1:
                    break
        chains = variant == "chains" or (variant in ("chains0", "chainsonly0") and rnd == 0)
        only = variant == "chainsonly0" and rnd == 0
        pi, label, st = round_once(pi, label, chains, only)
        trace.append(st)
        rnd = len(trace)
    return trace


VARIANTS = ["plain", "chains", "chains0", "chainsonly0", "chainfree"]
KEYS = ["m", "d", "segments", "eligible", "taken", "exact_taken", "removed", "rho", "fallback"]


def run_exe(exe, L):
    with tempfile.TemporaryDirectory() as tmp:
        col = os.path.join(tmp, "L")
        tr = os.path.join(tmp, "trace")
        with open(col, "wb") as f:
            f.write(bytes(L))
        subprocess.run([exe, "column", col, tr], check=True, stdout=subprocess.DEVNULL)
        rows = open(tr).read().splitlines()[1:]
    out = {v: [] for v in VARIANTS}
    for row in rows:
        f = row.split(",")
        vals = dict(zip(["m", "d", "segments", "eligible", "taken", "exact_taken", "removed", "rho", "fallback"],
                        map(int, f[4:13])))
        out[f[2]].append(vals)
    return out


def main():
    exe = sys.argv[1]
    nrand = int(sys.argv[2]) if len(sys.argv) > 2 else 300
    texts = set()
    for k, maxlen in ((2, 10), (3, 7)):
        for n in range(2, maxlen + 1):
            for t in itertools.product(range(k), repeat=n):
                texts.add(tuple(bwt(list(t))))
    rng = random.Random(20261208)
    for _ in range(nrand):
        k = rng.choice([2, 3, 4, 6])
        n = rng.randint(20, 400)
        base = [rng.randrange(k) for _ in range(rng.randint(1, 12))]
        t = [c if rng.random() > 0.1 else rng.randrange(k) for c in (base * (n // len(base) + 1))[:n]]
        if rng.random() < 0.5:
            t = [rng.randrange(k) for _ in range(n)]
        texts.add(tuple(bwt(t)))
    checked = rounds = 0
    for L in sorted(texts, key=lambda L: (len(L), L)):
        if not single_cycle(lf(list(L))):
            continue
        got = run_exe(exe, list(L))
        for variant in VARIANTS:
            ref = reference(list(L), variant)
            exp = [{k: st[k] for k in KEYS} for st in ref]
            if got[variant] != exp:
                print("MISMATCH", variant, L)
                print(" ref", exp)
                print(" exe", got[variant])
                sys.exit(1)
            rounds += len(ref)
        checked += 1
    print(f"{checked} single-cycle columns, {rounds} rounds compared, 0 mismatches")


if __name__ == "__main__":
    main()
