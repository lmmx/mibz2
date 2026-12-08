#!/usr/bin/env python3
"""Checks 1-6 of the frozen protocol, plus the fixture census; writes the report to stdout.

python3 check.py > report.txt   (deterministic; standard library only)
"""
from __future__ import annotations

import bz2
import hashlib
import itertools
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cutglue as cg  # noqa: E402

ROOT = HERE.parents[2]


def words(q, n):
    for length in range(1, n + 1):
        yield from itertools.product(range(q), repeat=length)


def seeded_bytes(rng, count, maxlen):
    """Byte words biased to runs and small counts, plus uniform bytes."""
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
    print(*a)


def check1():
    count = 0
    for q, n in ((2, 12), (3, 8)):
        for w in words(q, n):
            assert cg.unrle_scalar(list(w)) == cg.eager_decode(w), w
            count += 1
    rng = random.Random(1)
    for w in seeded_bytes(rng, 3000, 60):
        assert cg.unrle_scalar(list(w)) == cg.eager_decode(w), w
        count += 1
    report(f"check 1 transcription: {count} inputs, eager automaton == unrle_scalar "
           "(output, error, partial output)")


def phase(s, x):
    return 0 if s is cg.IDLE else (s[1] if s[0] == x else None)


def adjacent_or_equal(A, B):
    """A == B, or A and B are cyclically adjacent phases of one byte's 5-cycle."""
    if A == B:
        return True
    for x in {s[0] for s in (A, B) if s is not cg.IDLE}:
        pa, pb = phase(A, x), phase(B, x)
        if pa is not None and pb is not None and (pa - pb) % 5 in (1, 4):
            return True
    return False


def check2():
    count, kinds = 0, {"run": 0, "brk": 0}
    tags = {}
    for q, n in ((2, 12), (3, 8)):
        for w in words(q, n):
            nf = cg.nf_direct(w)
            assert cg.nf_expand(nf) == cg.five_direct(w), (w, nf)
            if nf[0] == "brk":
                assert adjacent_or_equal(nf[3], nf[4]), nf
                tags.setdefault(q, set()).add(nf[1:5])
            kinds[nf[0]] += 1
            count += 1
    rng = random.Random(2)
    for w in seeded_bytes(rng, 4000, 80):
        nf = cg.nf_direct(w)
        assert cg.nf_expand(nf) == cg.five_direct(w), (w, nf)
        kinds[nf[0]] += 1
        count += 1
    # every one of the 1,025 real entering states, on seeded byte words
    states = [cg.IDLE] + [(c, k) for c in range(256) for k in range(1, 5)]
    rng = random.Random(3)
    full = 0
    for w in seeded_bytes(rng, 120, 40):
        nf = cg.nf_direct(w)
        for s in states:
            assert cg.nf_eval(nf, s) == cg.run(s, w), (w, s)
            full += 1
    report(f"check 2 tracks: in every normal form with a break the two exit states are equal "
           f"or adjacent phases of one byte's 5-cycle; break tags (b, m mod 5, A, B) realised: "
           f"{len(tags[2])} (q = 2, length <= 12), {len(tags[3])} (q = 3, length <= 8)")
    report(f"check 2 normal form: {count} nonempty words ({kinds['run']} single-run, "
           f"{kinds['brk']} with a break) reproduce all five cases; {full} (word, state) "
           "pairs over all 1,025 entering states agree")


def check3():
    splits = assoc = 0
    for q, n in ((2, 10), (3, 7)):
        for w in words(q, n):
            nfw = cg.nf_direct(w)
            for k in range(1, len(w)):
                assert cg.nf_compose(cg.nf_direct(w[:k]), cg.nf_direct(w[k:])) == nfw, (w, k)
                splits += 1
    for q, n in ((2, 7), (3, 4)):
        ws = list(words(q, n))
        nfs = [cg.nf_direct(w) for w in ws]
        rng = random.Random(4)
        for _ in range(20000):
            a, b, c = (rng.randrange(len(ws)) for _ in range(3))
            x, y, z = nfs[a], nfs[b], nfs[c]
            left = cg.nf_compose(cg.nf_compose(x, y), z)
            right = cg.nf_compose(x, cg.nf_compose(y, z))
            assert left == right == cg.nf_direct(ws[a] + ws[b] + ws[c])
            assoc += 1
    rng = random.Random(5)
    bw = seeded_bytes(rng, 1500, 50)
    for w in bw:
        for k in range(1, len(w)):
            assert cg.nf_compose(cg.nf_direct(w[:k]), cg.nf_direct(w[k:])) == cg.nf_direct(w)
            splits += 1
    report(f"check 3 composition: {splits} splits give the normal form of the whole word; "
           f"{assoc} random triples associative and equal to the direct normal form")


def check4(K=6):
    done = 0
    for b in range(256):
        d = (b + 1) % 256
        base = None
        for x in range(K + 1):
            for y in range(K + 1):
                w = (b, d) + (d, d, d, b, b, b, b, d) * x + (d,) * 5 * y
                five = cg.five_direct(w)
                states = tuple(t for t, _ in five)
                L = tuple(l for _, l in five)
                if base is None:
                    base, L0 = states, L
                assert states == base, (b, x, y)
                W1 = tuple(7 + b + ((d - b) if i == 3 else 0) for i in range(5))
                W2 = (4 + d,) * 5
                assert L == tuple(L0[i] + x * W1[i] + y * W2[i] for i in range(5)), (b, x, y)
                done += 1
        assert base[3] is cg.IDLE and all(base[i] == (d, 1) for i in (0, 1, 2, 4))
    report(f"check 4 two counters are necessary: for every first byte b (d = b + 1 mod 256), "
           f"the words b d (ddd bbbb d)^x (d^5)^y, 0 <= x, y <= {K}, all leave the five cases in "
           f"the same states and have length vectors L0 + x W1 + y W2 with W1 = (7+b)1 + (d-b)e3, "
           f"W2 = (4+d)1, which are independent; {done} words evaluated directly")


_PW = {}


def pw(piece):
    key = tuple(piece)
    r = _PW.get(key)
    if r is None:
        r = _PW[key] = cg.piece_work(key)
    return r


def glue_ok(text, positions):
    pieces = cg.cut(text, positions)
    out, err, crc, _ = cg.glue([pw(p) for p in pieces])
    ref_out, ref_err = cg.unrle_scalar(list(text))
    assert (out, err) == (ref_out, ref_err), (text, positions)
    if err is None:
        assert crc == cg.block_crc(ref_out), (text, positions)
    return err is not None


def check5():
    texts = cutsets = errs = 0
    for q, n in ((2, 10), (3, 7)):
        for w in words(q, n):
            texts += 1
            inner = range(1, len(w))
            for r in range(len(w)):
                for pos in itertools.combinations(inner, r):
                    errs += glue_ok(w, pos)
                    cutsets += 1
    rng = random.Random(6)
    seeded = 0
    for i in range(2500):
        if i % 2:
            raw = []
            while len(raw) < rng.randint(1, 600):
                raw.extend([rng.choice((0, 32, 65, 255, rng.randrange(256)))] * rng.choice((1, 1, 2, 3, 4, 5, 9, 40, 300)))
            text = tuple(cg.rle1_encode(raw))
            assert cg.unrle_scalar(list(text)) == (raw, None)
            if i % 4 == 1 and len(text) > 5:
                text = text[:rng.randint(1, len(text))]
        else:
            text = seeded_bytes(rng, 1, 300)[0]
        for _ in range(8):
            k = rng.randint(0, min(40, len(text) - 1))
            pos = sorted(rng.sample(range(1, len(text)), k)) if len(text) > 1 else []
            errs += glue_ok(text, pos)
            seeded += 1
    report(f"check 5 cut and glue: {texts} texts, {cutsets} cut sets (every subset of positions) "
           f"and {seeded} seeded byte cut sets give the serial output, error and partial output, "
           f"and the bzip2 block CRC; {errs} of them end in RunUnfinished")


def check6():
    texts = kept_sets = intervals = 0
    for q, n in ((2, 8), (3, 5)):
        for w in words(q, n):
            if len(w) < 2:
                continue
            texts += 1
            for r in range(len(w) + 1):
                for kept in itertools.combinations(range(len(w)), r):
                    ks = set(kept)
                    pieces, cuts = cg.forward_walk_pieces(list(w), ks)
                    assert pieces == [list(p) for p in cg.cut(w, cuts)], (w, kept)
                    out, err, crc, _ = cg.glue([pw(p) for p in pieces])
                    assert (out, err) == cg.unrle_scalar(list(w))
                    kept_sets += 1
                    if r and kept == tuple(range(kept[0], kept[0] + r)):
                        intervals += 1
    report(f"check 6 kept sets: {texts} texts, {kept_sets} kept row sets of the forward walk "
           f"({intervals} contiguous intervals) cut the text at the kept rows' positions and "
           "glue to the serial output")


FIXTURES = [
    "research/composition-probes/zero-memset-u9u10-i9/corpora/text.bz2",
    "research/pooled-division/corpora/records.bz2",
    "research/composition-probes/zero-memset-u9u10-i9/corpora/runs.bz2",
]


def census():
    report("")
    report("fixture census (repository fixtures, not the primary benchmark corpus):")
    report("  file | pre-RLE1 bytes | RLE1 runs | heads at 100,000 seeded positions: "
           "mean, <=1, <=2, <=4, none in 64 | entering case != 0 | head differs from IDLE "
           "speculation | head share at stride 8, 64Ki")
    for rel in FIXTURES:
        path = ROOT / rel
        data = path.read_bytes()
        raw = bz2.decompress(data)
        P = cg.rle1_encode(raw)
        n = len(P)
        # serial pass: the entering state at each position
        state_at = [None] * n
        s, runs = cg.IDLE, 0
        for i, x in enumerate(P):
            state_at[i] = s
            s, _ = cg.step(s, x)
            if s is not cg.IDLE and s[1] == 4:
                runs += 1
        rng = random.Random(7)
        heads, none = [], 0
        sample = [rng.randrange(n) for _ in range(100000)]
        for p in sample:
            h = cg.sync_point(P[p:p + 64])
            if h is None:
                none += 1
            else:
                heads.append(h)
        nonzero = miss = 0
        for p in sample:
            w = P[p:p + 64]
            if cg.classify(state_at[p], w[0]) != 0:
                nonzero += 1
            h = cg.sync_point(w) or len(w)
            got, spec = [], []
            if (cg.run_bytes(state_at[p], w[:h], got), got) != (cg.run_bytes(cg.IDLE, w[:h], spec), spec):
                miss += 1
        mean = sum(heads) / len(heads)
        f = lambda t: sum(1 for h in heads if h <= t) / len(sample)  # noqa: E731
        shares = []
        for stride in (8, 65536):
            hb = 0
            for start in range(0, n, stride):
                h = cg.sync_point(P[start:min(n, start + stride)])
                hb += min(n, start + stride) - start if h is None else h
            shares.append(hb / n)
        digest = hashlib.sha256(data).hexdigest()[:16]
        report(f"  {rel} (sha256 {digest}) | {n} | {runs} | {mean:.3f}, {f(1):.4f}, {f(2):.4f}, "
               f"{f(4):.4f}, {none / len(sample):.5f} | {nonzero / len(sample):.4f} | "
               f"{miss / len(sample):.5f} | "
               f"{shares[0]:.4f}, {shares[1]:.6f}")


if __name__ == "__main__":
    check1()
    check2()
    check3()
    check4()
    check5()
    check6()
    census()
