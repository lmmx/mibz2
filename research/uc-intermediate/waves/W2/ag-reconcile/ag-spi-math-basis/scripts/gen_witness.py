#!/usr/bin/env python3
"""Lift the ag/spi-math-basis checkpoint's small witnesses to admissible blocks (V >= 256) and write them in the
spi--check synthetic format DIR/synth/{manifest.tsv, bNNNN.L, bNNNN.T} (T = reference decode: n psi steps from p,
wrapping on p's cycle), so W2's composed body (fk xport -> ck spi-b) can be run on them unchanged.
  41  primal RLE1 count byte == ',' (checkpoint primal_rle1_count_eq_sep_exact, "xxxx,a"), many occurrences
  42  count byte == ',' followed by three commas (primal_rle1_count_then_three_commas, "xxxx,,,,a")
  43  comma quartet with count 0 (primal_rle1_four_sep_counterexample, ",,,,\\0")
  44  hidden psi cycle with no X row (hidden_cycle_counterexample): extended BWT of {T1 with commas, T2 without}
  45  two psi cycles that both hold X rows (exMulti6_readout_exact_and_guard_refuses): extended BWT of {T1, T2'}
usage: python3 -I gen_witness.py DIR"""
import os
import random
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from w2_synth_check_copy import block_from_text, ref_decode, cycles  # noqa: E402


def ebwt(words):
    """Extended BWT (omega-order of the infinite periodic rotations) of primitive, pairwise non-conjugate words.
    Returns (L, row of words[0] offset 0). LF/psi of L (stable sort) then has one cycle per word."""
    wid = np.concatenate([np.full(len(w), i) for i, w in enumerate(words)])
    off = np.concatenate([np.arange(len(w)) for w in words])
    lens = np.array([len(w) for w in words])
    base = np.concatenate(([0], np.cumsum(lens)))[:-1]
    chars = np.concatenate([np.frombuffer(w, np.uint8) for w in words]).astype(np.int64)
    N = len(chars)
    rank = chars.copy()
    s = 1
    while True:
        nxt = base[wid] + (off + s) % lens[wid]
        key2 = rank[nxt]
        order = np.lexsort((np.arange(N), key2, rank))
        r1, r2 = rank[order], key2[order]
        new = np.empty(N, np.int64)
        new[order] = np.concatenate(([0], np.cumsum((r1[1:] != r1[:-1]) | (r2[1:] != r2[:-1]))))
        rank = new
        s *= 2
        if rank.max() == N - 1 or s >= 2 * N:
            break
    assert rank.max() == N - 1, "words not primitive / conjugate"
    order = np.argsort(rank, kind="stable")
    prev = base[wid] + (off - 1) % lens[wid]
    L = chars[prev][order].astype(np.uint8).tobytes()
    row_of = np.empty(N, np.int64); row_of[order] = np.arange(N)
    return L, int(row_of[0])


def main():
    rng = random.Random(4110)
    word = lambda lo, hi, al=b"abcdefgh": bytes(rng.choice(al) for _ in range(rng.randint(lo, hi)))
    cases, desc = {}, {}
    toks = []
    for _ in range(4000):
        u = rng.random()
        toks.append(b"xxxx," if u < 0.08 else (word(1, 4) + b"yyyy," if u < 0.12 else word(1, 9)))
    t41 = b",".join(toks)[:30000]
    cases[41] = block_from_text(t41); desc[41] = "count byte 44 after quartets inside words ('xxxx,' / 'abyyyy,'), single ',' words after them"
    t42 = b",".join(word(1, 9) for _ in range(2000))[:12000] + b",xxxx,,,,a," + b",".join(word(1, 9) for _ in range(2000))[:12000]
    cases[42] = block_from_text(t42); desc[42] = "one 'xxxx' quartet with count ',' followed by three commas ('xxxx,,,,a')"
    t43 = b",".join(word(1, 9) for _ in range(2000))[:12000] + b",,,,\x00b," + b",".join(word(1, 9) for _ in range(2000))[:12000]
    cases[43] = block_from_text(t43); desc[43] = "comma quartet with count 0 (',,,,\\x00')"
    T1 = b",".join(word(1, 9) for _ in range(3000))[:20000] + b","
    T2 = word(3000, 3000, b"ijklmnop")
    cases[44] = ebwt([T1, T2]); desc[44] = f"hidden psi cycle: eBWT of T1 ({len(T1)} B, commas) + T2 ({len(T2)} B, no comma); p on T1"
    T2b = b",".join(word(1, 9, b"ijklmnop") for _ in range(800))[:5000] + b","
    cases[45] = ebwt([T1, T2b]); desc[45] = f"two psi cycles both holding X rows: eBWT of T1 ({len(T1)} B) + T2' ({len(T2b)} B, commas)"
    d = os.path.join(sys.argv[1], "synth")
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "manifest.tsv"), "w") as m:
        m.write("ord\tidx\tn\tprimary\tcrc\truns\trecords\n")
        for i, (L, p) in sorted(cases.items()):
            T = ref_decode(L, p)
            open(os.path.join(d, f"b{i:04d}.L"), "wb").write(L)
            open(os.path.join(d, f"b{i:04d}.T"), "wb").write(T)
            r = 1 + sum(1 for j in range(1, len(L)) if L[j] != L[j - 1])
            V = L.count(b",") + (0 if L[p] == 44 else 1)
            m.write(f"{i}\t{i}\t{len(L)}\t{p}\t0\t{r}\t0\n")
            print(f"case {i}: n {len(L)} p {p} r {r} V {V} psi-cycles {cycles(L)} :: {desc[i]}", flush=True)
    # sanity: the valid-text cases decode to their source text
    for i, t in ((41, t41), (42, t42), (43, t43)):
        L, p = cases[i]
        assert ref_decode(L, p) == t


if __name__ == "__main__":
    main()
