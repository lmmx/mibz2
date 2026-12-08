"""Checks for in-block cut and glue as the species identity C(X+T) = C(X) + C(T.L(X)).

Standard library only. `python3 check.py > report.txt` reproduces report.txt byte for byte.
The protocol is README.md section 3; nothing here was changed after the freeze except to make
it run.
"""

import itertools
import random
from fractions import Fraction
from math import comb, factorial

# ---------------------------------------------------------------------------------------------
# Check 1: series. Polynomials in x, t, u, v as dicts {(i, j, p, q): Fraction}.
# u marks cycles with no marked atom, v marks cycles of the induced permutation on marks.

def pmul(a, b, cap):
    out = {}
    for (i1, j1, p1, q1), c1 in a.items():
        for (i2, j2, p2, q2), c2 in b.items():
            i, j = i1 + i2, j1 + j2
            if i + j > cap:
                continue
            key = (i, j, p1 + p2, q1 + q2)
            out[key] = out.get(key, 0) + c1 * c2
    return {k: c for k, c in out.items() if c}


def padd(a, b):
    out = dict(a)
    for k, c in b.items():
        out[k] = out.get(k, 0) + c
    return {k: c for k, c in out.items() if c}


def series_exp(cap):
    # u*C(x) = u * sum x^n / n
    a = {(n, 0, 1, 0): Fraction(1, n) for n in range(1, cap + 1)}
    # v*C(t L(x)) = v * sum_m t^m L(x)^m / m, L(x)^m = sum_i binom(m+i-1, i) x^i
    for m in range(1, cap + 1):
        for i in range(0, cap - m + 1):
            a[(i, m, 0, 1)] = a.get((i, m, 0, 1), 0) + Fraction(comb(m + i - 1, i), m)
    # exp(a) = sum a^r / r!; a has no constant term so r <= cap suffices.
    total = {(0, 0, 0, 0): Fraction(1)}
    power = {(0, 0, 0, 0): Fraction(1)}
    for r in range(1, cap + 1):
        power = pmul(power, a, cap)
        total = padd(total, {k: c / factorial(r) for k, c in power.items()})
    return total


# ---------------------------------------------------------------------------------------------
# Check 2: the bijection on (permutation, marked set).

def cycles(perm):
    seen, out = set(), []
    for s in range(len(perm)):
        if s in seen:
            continue
        cyc, x = [], s
        while x not in seen:
            seen.add(x)
            cyc.append(x)
            x = perm[x]
        out.append(tuple(cyc))
    return out


def decompose(perm, marks):
    """(unmarked cycles, induced permutation on marks, list per mark)."""
    unmarked = []
    for cyc in cycles(perm):
        if not any(x in marks for x in cyc):
            m = cyc.index(min(cyc))
            unmarked.append(cyc[m:] + cyc[:m])
    lists, induced = {}, {}
    for k in sorted(marks):
        lst, x = [k], perm[k]
        while x not in marks:
            lst.append(x)
            x = perm[x]
        lists[k] = tuple(lst)
        induced[k] = x
    return (tuple(sorted(unmarked)), tuple(sorted(induced.items())), tuple(sorted(lists.items())))


def recompose(n, dec):
    unmarked, induced, lists = dec
    perm = [None] * n
    for cyc in unmarked:
        for i, x in enumerate(cyc):
            perm[x] = cyc[(i + 1) % len(cyc)]
    induced = dict(induced)
    for k, lst in lists:
        for i in range(len(lst) - 1):
            perm[lst[i]] = lst[i + 1]
        perm[lst[-1]] = induced[k]
    return perm


# ---------------------------------------------------------------------------------------------
# Check 3 and 4: the walk, the pieces and the rejoin.
# bzip2 semantics (decompress.c, BZ_GET_FAST): tPos = Psi(origPtr); each step emits L[tPos] and
# moves tPos = Psi(tPos). So output_i = L[Psi^(i+1)(origPtr)], i = 0..n-1.

def serial_walk(psi, lab, orig):
    out, pos = [], orig
    for _ in range(len(psi)):
        pos = psi[pos]
        out.append(lab[pos])
    return out


def pieces(psi, lab, kept):
    """Each lane: from kept row k, emit until (and including) the first return to the kept set.

    Independent of every other lane; this is the parallel part."""
    out = {}
    for k in kept:
        word, pos = [], psi[k]
        word.append(lab[pos])
        while pos not in kept:
            pos = psi[pos]
            word.append(lab[pos])
        out[k] = (word, pos)  # piece bytes, next kept row (the induced permutation)
    return out


def glue(n, orig, pcs):
    """Serial O(k) skeleton: read pieces in induced order from orig's piece, then repeat."""
    order, k = [], orig
    while True:
        order.append(k)
        k = pcs[k][1]
        if k == orig:
            break
    lengths = [len(pcs[k][0]) for k in order]
    m = sum(lengths)
    offsets = [0]
    for ln in lengths:
        offsets.append(offsets[-1] + ln)
    return order, lengths, offsets, m


def place(n, orig, pcs):
    """Each lane writes in place at its prefix-sum offset; the cycle word is repeated to n."""
    order, lengths, offsets, m = glue(n, orig, pcs)
    buf = [None] * n
    for k, off in zip(order, offsets):
        for i, b in enumerate(pcs[k][0]):
            if off + i < n:
                buf[off + i] = b
    for i in range(m, n):  # repetition of the cycle word (src/bwt.rs repeat_cycle)
        buf[i] = buf[i - m]
    return buf, order, m


# CRC-32/BZIP2: MSB-first, poly 0x04C11DB7, init and final xor 0xFFFFFFFF.
POLY = 0x04C11DB7
TABLE = []
for _i in range(256):
    _c = _i << 24
    for _ in range(8):
        _c = ((_c << 1) ^ POLY) & 0xFFFFFFFF if _c & 0x80000000 else (_c << 1) & 0xFFFFFFFF
    TABLE.append(_c)


def crc_raw(reg, data):
    for b in data:
        reg = ((reg << 8) & 0xFFFFFFFF) ^ TABLE[(reg >> 24) ^ b]
    return reg


def gf2_mulmod(a, b):
    """a*b mod (x^32 + POLY) on 32-bit residues."""
    r = 0
    for i in range(31, -1, -1):
        r = ((r << 1) ^ POLY) & 0xFFFFFFFF if r & 0x80000000 else (r << 1) & 0xFFFFFFFF
        if (b >> i) & 1:
            r ^= a
    return r


def xpow8(nbytes):
    """x^(8*nbytes) mod P by square and multiply: O(log n) work per shift."""
    result, base, e = 1, 1 << 8, nbytes  # x^0, x^8
    while e:
        if e & 1:
            result = gf2_mulmod(result, base)
        base = gf2_mulmod(base, base)
        e >>= 1
    return result


def shift(reg, nbytes):
    return gf2_mulmod(reg, xpow8(nbytes))


def crc_glued(n, orig, pcs):
    """Block CRC from zero-seeded piece CRCs, one shift per piece, repetition by doubling."""
    order, lengths, offsets, m = glue(n, orig, pcs)
    wreg = 0
    for k, ln in zip(order, lengths):
        wreg = shift(wreg, ln) ^ crc_raw(0, pcs[k][0])  # zero-seeded, computed in the lane
    # Whole word w (zero-seeded) has register wreg, length m. Output is w^q followed by a
    # prefix of length r of w; the prefix's register comes from the pieces it covers.
    q, r = divmod(n, m)
    reg = shift(0xFFFFFFFF, n) if n else 0xFFFFFFFF  # the init's contribution
    # w^q by doubling: (reg_a, len_a) . (reg_b, len_b) = (shift(reg_a, len_b) ^ reg_b, ...)
    acc, acc_len, sq, sq_len, e = 0, 0, wreg, m, q
    while e:
        if e & 1:
            acc, acc_len = shift(acc, sq_len) ^ sq, acc_len + sq_len
        sq, sq_len = shift(sq, sq_len) ^ sq, 2 * sq_len
        e >>= 1
    preg, left = 0, r
    for k, ln in zip(order, lengths):
        if left == 0:
            break
        take = min(ln, left)
        preg = shift(preg, take) ^ crc_raw(0, pcs[k][0][:take])
        left -= take
    body = shift(acc, r) ^ preg
    return (reg ^ body) ^ 0xFFFFFFFF


def crc_serial(data):
    return crc_raw(0xFFFFFFFF, data) ^ 0xFFFFFFFF


def bwt_psi(text):
    """Stable sort of rotations; Psi built as bzip2 builds tt from L (cftab counting)."""
    n = len(text)
    rots = sorted(range(n), key=lambda i: (text[i:] + text[:i], i))
    L = [text[(i - 1) % n] for i in rots]
    orig = rots.index(0)
    cftab = [0] * 257
    for c in L:
        cftab[c + 1] += 1
    for c in range(256):
        cftab[c + 1] += cftab[c]
    psi = [0] * n
    for i, c in enumerate(L):
        psi[cftab[c]] = i
        cftab[c] += 1
    return psi, L, orig


def main():
    print("in-block-cut-glue-species check report")
    print()

    # Check 1 -------------------------------------------------------------------------------
    cap = 7
    s = series_exp(cap)
    ok1 = True
    for a in range(cap + 1):
        for b in range(cap + 1 - a):
            tot = sum(c for (i, j, p, q), c in s.items() if i == a and j == b)
            if tot * factorial(a) * factorial(b) != factorial(a + b):
                ok1 = False
    print(f"check 1 (series): exp(C(x)+C(tL(x))) has (a+b)! structures at x^a t^b for a+b<={cap}: "
          f"{'PASS' if ok1 else 'FAIL'}")

    # Check 2 -------------------------------------------------------------------------------
    ok2 = True
    refined_mismatch = 0
    cells = 0
    for n in range(0, 7):
        for b in range(0, n + 1):
            a = n - b
            counts, seen = {}, set()
            for perm in itertools.permutations(range(n)):
                for marks in itertools.combinations(range(n), b):
                    mk = set(marks)
                    dec = decompose(list(perm), mk)
                    if recompose(n, dec) != list(perm):
                        ok2 = False
                    key = (dec, marks)
                    if key in seen:
                        ok2 = False
                    seen.add(key)
                    stat = (len(dec[0]), len(cycles(_relabel(dict(dec[1])))))
                    counts[stat] = counts.get(stat, 0) + 1
            # The labelled 2-sort count fixes which atoms are marks: divide by binom(n, b).
            for (p, q), cnt in counts.items():
                coef = s.get((a, b, p, q), 0) * factorial(a) * factorial(b)
                cells += 1
                if coef * comb(n, b) != cnt:
                    refined_mismatch += 1
            for (i, j, p, q), c in s.items():
                if i == a and j == b and (p, q) not in counts and c:
                    refined_mismatch += 1
    print(f"check 2 (bijection): decompose/recompose round trip and injectivity for n<=6, every "
          f"marked set: {'PASS' if ok2 else 'FAIL'}")
    print(f"  refined by (#cycles without marks, #cycles of the induced permutation): {cells} "
          f"cells against u^p v^q coefficients, {refined_mismatch} mismatches: "
          f"{'PASS' if refined_mismatch == 0 else 'FAIL'}")

    # Check 3, exhaustive -------------------------------------------------------------------
    cases, bad, multicycle = 0, 0, 0
    for n in range(1, 8):
        lab = [(7 * i + 3) % 5 for i in range(n)]
        for perm in itertools.permutations(range(n)):
            perm = list(perm)
            ncyc = len(cycles(perm))
            for orig in range(n):
                others = [x for x in range(n) if x != orig]
                for r in range(0, n):
                    for extra in itertools.combinations(others, r):
                        kept = set(extra) | {orig}
                        pcs = pieces(perm, lab, kept)
                        buf, _, _ = place(n, orig, pcs)
                        cases += 1
                        if ncyc > 1:
                            multicycle += 1
                        if buf != serial_walk(perm, lab, orig):
                            bad += 1
    print(f"check 3 (rejoin = walk, exhaustive n<=7): {cases} (permutation, origPtr, kept set) "
          f"cases, {multicycle} on multi-cycle permutations, {bad} mismatches: "
          f"{'PASS' if bad == 0 else 'FAIL'}")

    # Checks 3 and 4, seeded real BWTs ------------------------------------------------------
    rng = random.Random(20261208)
    kinds = {"random": 0, "periodic": 0, "text-like": 0}
    bad3 = bad4 = bad_inv = 0
    short_cycle = 0
    for trial in range(240):
        kind = ("random", "periodic", "text-like")[trial % 3]
        if kind == "random":
            n = rng.randint(1, 2048)
            text = [rng.randrange(256) for _ in range(n)]
        elif kind == "periodic":
            w = [rng.randrange(4) for _ in range(rng.randint(1, 12))]
            text = (w * (2048 // len(w) + 1))[: len(w) * rng.randint(2, 2048 // len(w) or 2)]
        else:
            alphabet = [97, 98, 99, 32, 101]
            n = rng.randint(64, 4096)
            text = [rng.choice(alphabet) if rng.random() < 0.7 else 97 for _ in range(n)]
        kinds[kind] += 1
        psi, L, orig = bwt_psi(text)
        n = len(text)
        if serial_walk(psi, L, orig) != text:
            bad_inv += 1
        k = rng.randint(1, min(64, n))
        kept = set(rng.sample(range(n), k)) | {orig}
        pcs = pieces(psi, L, kept)
        buf, order, m = place(n, orig, pcs)
        if m < n:
            short_cycle += 1
        if buf != text:
            bad3 += 1
        if crc_glued(n, orig, pcs) != crc_serial(text):
            bad4 += 1
    print(f"check 3 (seeded BWTs): {sum(kinds.values())} blocks "
          f"({kinds['random']} random, {kinds['periodic']} periodic, {kinds['text-like']} "
          f"text-like), {short_cycle} with origPtr's cycle shorter than n; serial walk inverts "
          f"BWT: {'PASS' if bad_inv == 0 else 'FAIL'}; glued output = text: "
          f"{'PASS' if bad3 == 0 else 'FAIL'} ({bad3} mismatches)")
    print(f"check 4 (placement and CRC): offsets are prefix sums of piece lengths; block CRC from "
          f"zero-seeded piece CRCs, one shift per piece, repetition by doubling: "
          f"{'PASS' if bad4 == 0 else 'FAIL'} ({bad4} mismatches)")

    # Census of the glue on the seeded text-like blocks: what is serial ---------------------
    print()
    print("glue census (seeded text-like blocks, n=4096, k lanes = kept rows, origPtr kept):")
    rng = random.Random(7)
    alphabet = [97, 98, 99, 32, 101]
    text = [rng.choice(alphabet) if rng.random() < 0.7 else 97 for _ in range(4096)]
    psi, L, orig = bwt_psi(text)
    for k in (2, 4, 8, 16, 64):
        kept = set(rng.sample(range(4096), k - 1)) | {orig}
        pcs = pieces(psi, L, kept)
        lens = sorted(len(w) for w, _ in pcs.values())
        print(f"  k={k:>2}: longest piece {lens[-1]:>4} of 4096 bytes "
              f"(span {lens[-1] / 4096:.3f} of serial; ideal {1 / k:.3f}); glue {k} lengths, "
              f"{k} shifts")


def _relabel(induced):
    keys = sorted(induced)
    idx = {k: i for i, k in enumerate(keys)}
    return [idx[induced[k]] for k in keys]


if __name__ == "__main__":
    main()
