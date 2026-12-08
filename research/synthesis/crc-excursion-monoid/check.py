#!/usr/bin/env python3
"""Frozen checks for the CRC-carrying excursion monoid. `python3 check.py > report.txt`."""
from __future__ import annotations

import itertools
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import crcmonoid as cm  # noqa: E402
from crcmonoid import cg  # noqa: E402

IDLE = cm.IDLE
EXHAUSTIVE = ((2, 12, (0, 255)), (2, 12, (1, 4)), (3, 8, (0, 1, 4)), (3, 8, (1, 4, 255)))
CUTS = ((2, 10, (0, 255)), (3, 7, (1, 4, 255)))
ALL_STATES = [IDLE] + [(c, k) for c in range(256) for k in range(1, 5)]


def words(letters, n):
    for length in range(1, n + 1):
        yield from itertools.product(letters, repeat=length)


def seeded_bytes(rng, count, maxlen):
    """As in cut-cocycle-decoder/check.py: biased to runs and small counts, plus uniform."""
    out = []
    for _ in range(count):
        w, length = [], rng.randint(1, maxlen)
        while len(w) < length:
            mode = rng.random()
            if mode < 0.4:
                w.extend([rng.choice((0, 1, 2, 65, 255))] * rng.randint(1, 9))
            elif mode < 0.7:
                w.append(rng.randrange(256))
            else:
                w.append(rng.choice((0, 1, 2, 3, 4, 5, 65, 254, 255)))
        out.append(tuple(w[:length]))
    return out


def report(*a):
    print(*a, flush=True)


_NF = {}


def nf(word):
    f = _NF.get(word)
    if f is None:
        f = _NF[word] = cm.nf_direct(word)
    return f


def agrees(form, s, word):
    """Evaluation at s equals running the eager automaton from s on the word's bytes."""
    st, out = cm.emit(s, word)
    e = cm.evaluate(form, s)
    return e == (st, len(out), cm.xpow8(len(out)), cm.c0_table(out))


# ---------------------------------------------------------------- 1. CRC algebra

def check1():
    assert cg.block_crc(b"123456789") == 0xFC891918
    assert cm.c0_fast(b"123456789") == cm.c0_table(b"123456789")
    assert cm.mul(cm.X8 ^ 1, cm.inverse(cm.X8 ^ 1)) == 1
    assert cm.mul(cm.X8, cm.X8INV) == 1
    rng = random.Random(11)
    affine = 0
    for _ in range(2000):
        s = bytes(rng.randrange(256) for _ in range(rng.randint(0, 200)))
        r = rng.randrange(1 << 32)
        assert cg.crc_update(r, s) == cm.mul(r, cm.xpow8(len(s))) ^ cm.c0_table(s)
        assert cm.c0_fast(s) == cm.c0_table(s)
        affine += 1
    runs = 0
    for b in range(256):
        for n in range(0, 301):
            assert cm.c0_table([b] * n) == cm.mul(cm.BK[b], cm.xpow8(n) ^ 1)
            runs += 1
    report(f"check 1 CRC algebra: check vector 123456789 -> 0xFC891918; x^8 + 1 and x invertible "
           f"mod P; {affine} seeded (register, bytes) pairs satisfy R -> R x^(8n) + C0(s); "
           f"{runs} runs (every byte, n = 0..300) satisfy C0(b^n) = b K (x^(8n) + 1), "
           f"K = {cm.K:#010x}")


# ---------------------------------------------------------------- 2. normal form

def check2():
    rng = random.Random(21)
    nwords = npairs = nrun = 0
    for _, n, letters in EXHAUSTIVE:
        for w in words(letters, n):
            f = nf(w)
            nrun += f[0] == "run"
            b = w[0]
            states = list(cg.reps(b)) + [(rng.randrange(256), 4) for _ in range(2)] + \
                [(rng.randrange(256), rng.randint(1, 3))]
            for s in states:
                assert agrees(f, s, w), (w, s)
                npairs += 1
            nwords += 1
    seeded = seeded_bytes(rng, 120, 40)
    full = 0
    for w in seeded:
        f = nf(w)
        for s in ALL_STATES:
            assert agrees(f, s, w), (w, s)
            full += 1
    # the integer part is #2774's normal form, unchanged
    for w in seeded:
        f = nf(w)
        base = cg.nf_direct(w)
        assert (f[:3] == base[:3]) if f[0] == "run" else (f[1:7] == base[1:7])
    report(f"check 2 normal form: {nwords} words in the exhaustive ranges ({nrun} single runs), "
           f"{npairs} (word, state) pairs (five representatives, two seeded pending bytes, one "
           f"seeded (c, k<4)), and {full} pairs over all 1,025 entering states on {len(seeded)} "
           f"seeded byte words: exit state, length, shift and zero-seeded CRC of the emitted "
           f"bytes agree; the integer part equals #2774's normal form")


# ---------------------------------------------------------------- 3. composition

def check3():
    splits = 0
    for _, n, letters in EXHAUSTIVE:
        for w in words(letters, n):
            for k in range(1, len(w)):
                assert cm.compose(nf(w[:k]), nf(w[k:])) == nf(w), (w, k)
                splits += 1
    rng = random.Random(31)
    triples = 0
    pool = seeded_bytes(rng, 600, 30)
    for _ in range(20000):
        a, b, c = (rng.choice(pool) for _ in range(3))
        x, y, z = nf(a), nf(b), nf(c)
        left = cm.compose(cm.compose(x, y), z)
        assert left == cm.compose(x, cm.compose(y, z)) == cm.nf_direct(a + b + c)
        triples += 1
    report(f"check 3 composition: {splits} splits give the CRC-carrying normal form of the whole "
           f"word exactly; {triples} seeded triples associative and equal to the direct form")


# ---------------------------------------------------------------- 4. block CRC, no bytes

def serial(text):
    out, err = cg.eager_decode(list(text))
    if err:
        return err, len(out), cg.crc_update(cm.MASK, out)
    return None, len(out), cg.block_crc(out)


def check4():
    rng = random.Random(41)
    texts = cutsets = unfinished = 0
    for _, n, letters in CUTS:
        for text in words(letters, n):
            want = serial(text)
            texts += 1
            for r in range(len(text)):
                for pos in itertools.combinations(range(1, len(text)), r):
                    pieces = [tuple(p) for p in cg.cut(list(text), pos)]
                    forms = [nf(p) for p in pieces]
                    got = cm.block_check(cm.fold(forms))
                    assert got == want, (text, pos, got, want)
                    if len(forms) > 2:
                        assert cm.block_check(cm.tree(forms)) == want
                    cutsets += 1
                    unfinished += want[0] == "RunUnfinished"
    seeded = 0
    for _ in range(20000):
        kind = rng.random()
        if kind < 0.5:
            text = seeded_bytes(rng, 1, 300)[0]
        elif kind < 0.8:
            raw = seeded_bytes(rng, 1, 300)[0]
            text = tuple(cg.rle1_encode(list(raw)))
        else:
            raw = tuple(cg.rle1_encode(list(seeded_bytes(rng, 1, 300)[0])))
            text = raw[:rng.randint(1, len(raw))]
        want = serial(text)
        k = rng.randint(0, min(40, len(text) - 1))
        pos = sorted(rng.sample(range(1, len(text)), k)) if len(text) > 1 else []
        forms = [cm.nf_direct(tuple(p)) for p in cg.cut(list(text), pos)]
        assert cm.block_check(cm.fold(forms)) == want == cm.block_check(cm.tree(forms))
        seeded += 1
        unfinished += want[0] == "RunUnfinished"
    report(f"check 4 block CRC with no byte written: {texts} texts, {cutsets} cut sets (every "
           f"subset of positions; left fold, and balanced tree where there are 3 or more pieces) "
           f"and {seeded} seeded byte cut sets (raw, RLE1-encoded and truncated) give the serial "
           f"verdict, output length and bzip2 block CRC (the partial-output register on "
           f"RunUnfinished); {unfinished} end in RunUnfinished")


# ---------------------------------------------------------------- 5. register count

def family_word(rng, b, d, z, SA, SB, k=16):
    """b d^4 e_1^4 ... e_k^4 with e_k = z: the two tracks never merge, track A counts the
    odd e_j and track B the even ones, so the lengths depend only on SA and SB."""
    while True:
        odd = [rng.randrange(256) for _ in range(k // 2 - 1)]
        odd.append(SA - sum(odd))
        even = [rng.randrange(256) for _ in range(k // 2 - 2)]
        even.append(SB - z - sum(even))
        even.append(z)
        if not (0 <= odd[-1] <= 255 and 0 <= even[-2] <= 255):
            continue
        e = [x for pair in zip(odd, even) for x in pair]
        if any(x == y for x, y in zip([d] + e, e)):
            continue
        w = [b, d, d, d, d]
        for x in e:
            w.extend([x] * 4)
        return tuple(w)


def gf2_rank(vectors):
    basis = []
    for v in vectors:
        for bv in basis:
            v = min(v, v ^ bv)
        if v:
            basis.append(v)
    return len(basis)


def check5():
    # (i) single runs: every case's CRC is a function of its length (no register)
    singles = 0
    for b in range(256):
        for m in range(1, 41):
            f = cm.run_form(b, m)
            for s in cg.reps(b):
                e = cm.evaluate(f, s)
                pending = cm.mul(cm.mul(s[0] ^ b, cm.U[b]), e[2]) if cg.classify(s, b) == 4 else 0
                assert e[3] == cm.mul(cm.BK[b], cm.xpow8(e[1]) ^ 1) ^ pending
                assert agrees(f, s, (b,) * m)
                singles += 1
    # (ii) two registers: one tag, fixed (N, D)
    b, d, z, SA, SB = 2, 3, 7, 1024, 1024
    rng = random.Random(51)
    first = cm.nf_direct(family_word(rng, b, d, z, SA, SB))
    head = first[:9]
    vecs, seen, byA, byB = [], set(), {}, {}
    witnessA = witnessB = None
    samples = 0
    while samples < 400000:
        w = family_word(rng, b, d, z, SA, SB)
        if w in seen:
            continue
        seen.add(w)
        f = cm.nf_direct(w)
        assert f[:9] == head, "family left its tag or (N, D)"
        CA, CB = f[9], f[10]
        if len(vecs) < 4000:
            vecs.append(((CA << 32) | CB) ^ ((first[9] << 32) | first[10]))
        samples += 1
        prev = byA.setdefault(CA, (w, CB))
        if prev[1] != CB and witnessA is None:
            witnessA = (prev[0], w)
        prev = byB.setdefault(CB, (w, CA))
        if prev[1] != CA and witnessB is None:
            witnessB = (prev[0], w)
    rank = gf2_rank(vecs)
    rankA = gf2_rank([v >> 32 for v in vecs])
    rankB = gf2_rank([v & cm.MASK for v in vecs])
    report(f"check 5 register count: (i) {singles} single runs (every byte, m = 1..40, five "
           f"cases): each case's CRC is b K (x^(8 L) + 1), a function of its length alone (and, in case 4, of the pending byte c, through (c xor b) K (1 + x^(-8b)) x^(8L))")
    report(f"  (ii) family b d^4 e_1^4 .. e_16^4 (b = {b}, d = {d}, e_16 = {z}, odd counts sum "
           f"{SA}, even {SB}): {samples} distinct words, all with tag {head[1:5]} and "
           f"(N, D) = {head[5:7]}; GF(2) affine span of (CA, CB) over {len(vecs)} of them has "
           f"dimension {rank} (CA alone {rankA}, CB alone {rankB})")
    for name, wit, same, diff in (("A", witnessA, 9, 10), ("B", witnessB, 10, 9)):
        if wit is None:
            report(f"  no witness found with equal C{name} and different other register")
            continue
        u, v = wit
        fu, fv = cm.nf_direct(u), cm.nf_direct(v)
        # independent confirmation by the table CRC through each case's emitted bytes
        for s in cg.reps(b):
            assert agrees(fu, s, u) and agrees(fv, s, v)
        assert fu[:9] == fv[:9] and fu[same] == fv[same] and fu[diff] != fv[diff]
        report(f"  witness: equal tag, N, D and C{name} = {fu[same]:#010x}, other register "
               f"{fu[diff]:#010x} vs {fv[diff]:#010x}; words (hex) "
               f"{bytes(u).hex()} and {bytes(v).hex()}")


if __name__ == "__main__":
    for c in (check1, check2, check3, check4, check5):
        c()
