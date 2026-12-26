"""Scale the spi-math-basis checkpoint's adversarial witnesses into blocks the W2 composed body can run
(fk2 constructor + checked ck consumer, via a copy of spi--check/tools/malformed_run.py), plus one RLE1
count-byte case. Writes DIR/synth/{manifest.tsv, bNNNN.L, bNNNN.T}; T = the reference decode (n psi steps
from p, wrapping on its cycle), as spi--check/tools/synth_check.py does. No capture block is read.
usage: python3 synth_ckpt_witnesses.py DIR
"""
import os
import random
import sys

import numpy as np


def cyc_sort(succ, key):
    """Prefix-doubling sort of positions by the omega-order of their cyclic sequences (succ = next position
    in the position's own cycle; key = byte). Ties (equal infinite sequences) by position index."""
    n = len(succ)
    rank = key.astype(np.int64).copy()
    jump = succ.copy()
    for _ in range(64):
        key2 = rank[jump]
        order = np.lexsort((np.arange(n), key2, rank))
        r1, r2 = rank[order], key2[order]
        new = np.empty(n, np.int64)
        new[order] = np.concatenate(([0], np.cumsum((r1[1:] != r1[:-1]) | (r2[1:] != r2[:-1]))))
        done = new.max() == n - 1
        rank = new
        if done:
            break
        jump = jump[jump]
    return np.lexsort((np.arange(n), rank))


def ebwt(texts):
    """Extended BWT of several primitive, pairwise non-conjugate cyclic words: L column whose stable LF has
    exactly one cycle per word; p = the row of texts[0] rotation 0."""
    succ, key, pred = [], [], []
    base = 0
    for t in texts:
        m = len(t)
        idx = np.arange(m)
        succ.append(base + (idx + 1) % m)
        pred.append(base + (idx - 1) % m)
        key.append(np.frombuffer(t, np.uint8))
        base += m
    succ = np.concatenate(succ); pred = np.concatenate(pred); key = np.concatenate(key)
    o = cyc_sort(succ, key)
    L = key[pred[o]].tobytes()
    p = int(np.where(o == 0)[0][0])
    return L, p


def ref_decode(L, p):
    n = len(L)
    Lb = np.frombuffer(L, dtype=np.uint8)
    psi = np.argsort(Lb, kind="stable")
    F = Lb[psi]
    out = np.empty(n, np.uint8)
    x = p
    for t in range(n):
        out[t] = F[x]
        x = psi[x]
    return out.tobytes()


def cycles(L):
    Lb = np.frombuffer(L, dtype=np.uint8)
    psi = np.argsort(Lb, kind="stable")
    seen = np.zeros(len(L), bool)
    c = 0
    for s in range(len(L)):
        if not seen[s]:
            c += 1
            x = s
            while not seen[x]:
                seen[x] = True
                x = psi[x]
    return c


def main():
    rng = random.Random(23)
    words = lambda k, alpha, lo, hi: b",".join(bytes(rng.choice(alpha) for _ in range(rng.randint(lo, hi))) for _ in range(k))
    cases, desc = {}, {}
    # checkpoint census synthetic 'comma_dense_adv' exactly (n = 800, V = 400 for ',')
    adv = b"".join(bytes([97 + (i % 4), 44]) for i in range(400))[:-1] + b"z"
    cases[101] = ebwt([adv]); desc[101] = "checkpoint comma_dense_adv, n=800 (a,b,c,d alternating with ',')"
    adv2 = b"".join(bytes([97 + (i % 4), 44]) for i in range(100000))[:-1] + b"z"
    cases[102] = ebwt([adv2]); desc[102] = "comma_dense_adv scaled to n=200,000 (periodic body + one 'z')"
    # Lean ex_malformed_hidden_nonsep, scaled: all commas in p's cycle; a second cycle with no comma
    t1 = words(20000, b"abcd", 1, 3)[:60000] + b"q"
    t2 = bytes(rng.choice(b"xyz") for _ in range(20000))
    cases[103] = ebwt([t1, t2]); desc[103] = "hidden non-separator cycle: cycle(p)=60,001 B comma text, 2nd cycle 20,000 B without ','"
    # Lean ex_malformed_hidden_sep, scaled: two cycles, both holding commas
    t3 = words(7000, b"efgh", 1, 3)[:20000] + b"r"
    cases[104] = ebwt([t1, t3]); desc[104] = "hidden separator cycle: two cycles (60,001 + 20,001 B), both with ','"
    # second cycle comma-free but p's cycle ALSO comma-free (X = {p} u commas of the other cycle)
    cases[105] = ebwt([t2 + b"w", t1]); desc[105] = "p's cycle has no ',' (20,001 B); the 2nd cycle holds every ','"
    # checkpoint census 'english_prose_space' (no ',' at all; c = ',' gives V = 1)
    prose = (b"the quick brown fox jumps over the lazy dog and the quick brown fox runs fast " * 20)[:-1] + b"."
    cases[106] = ebwt([prose]); desc[106] = "checkpoint english_prose_space (no ',')"
    # RLE1: a quartet whose count byte is ',' (0x2C = 44 repeats) ends a word; plus ordinary quartets
    toks = [b"ab", b"cd", b"qqqq", b"rrrr\x03", b"ef", b"g"]
    q = b",".join(rng.choice(toks) for _ in range(20000))[:60000] + b"h"
    cases[107] = ebwt([q]); desc[107] = "RLE1: words ending in a quartet whose count byte is the ',' itself (x48 expansion)"
    d = os.path.join(sys.argv[1], "synth")
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "manifest.tsv"), "w") as m:
        m.write("ord\tidx\tn\tprimary\tcrc\truns\trecords\n")
        for i, (L, p) in sorted(cases.items()):
            T = ref_decode(L, p)
            open(os.path.join(d, f"b{i:04d}.L"), "wb").write(L)
            open(os.path.join(d, f"b{i:04d}.T"), "wb").write(T)
            r = 1 + sum(1 for j in range(1, len(L)) if L[j] != L[j - 1])
            m.write(f"{i}\t{i}\t{len(L)}\t{p}\t0\t{r}\t0\n")
            V = L.count(b",") + (0 if L[p] == 44 else 1)
            print(f"case {i}: n {len(L)} p {p} r {r} V {V} psi-cycles {cycles(L)} :: {desc[i]}", flush=True)
    # sanity: single-cycle cases decode to a rotation-consistent text
    for i in (101, 102, 106, 107):
        L, p = cases[i]
        T = ref_decode(L, p)
        src = {101: adv, 102: adv2, 106: prose, 107: q}[i]
        assert T == src, f"case {i}: reference decode != source text"
    print("single-cycle cases decode to their source text: ok")


if __name__ == "__main__":
    main()
