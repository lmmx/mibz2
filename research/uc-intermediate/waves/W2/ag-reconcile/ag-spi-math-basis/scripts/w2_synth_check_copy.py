"""spi--check malformed / edge input set. Writes DIR/synth/{manifest.tsv, bNNNN.L, bNNNN.T}. T is the REFERENCE
decode: n psi steps from p, wrapping on its cycle (what a bzip2 decoder emits; Open's last rungs give this output or
the exact error). Equal rotations sort by index, as the block sort orders them. TRAIN-derived cases use x1 TRAIN
block 3 (ord < 117) only. No HELD block is read.
usage: python3 tools/synth_check.py DIR      (prints one line per case)
"""
import os
import random
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402


def rot_sort(t):
    n = len(t)
    a = np.frombuffer(t, dtype=np.uint8).astype(np.int64)
    rank = a.copy()
    k = 1
    while True:
        key2 = rank[(np.arange(n) + k) % n]
        order = np.lexsort((np.arange(n), key2, rank))
        r1, r2 = rank[order], key2[order]
        new = np.empty(n, np.int64)
        new[order] = np.concatenate(([0], np.cumsum((r1[1:] != r1[:-1]) | (r2[1:] != r2[:-1]))))
        rank = new
        k *= 2
        if rank.max() == n - 1 or k >= n:
            break
    return np.lexsort((np.arange(n), rank))


def block_from_text(t):
    o = rot_sort(t)
    n = len(t)
    tb = np.frombuffer(t, dtype=np.uint8)
    L = tb[(o - 1) % n].tobytes()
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
    rng = random.Random(11)
    words = lambda k, lo, hi: b",".join(bytes(rng.choice(b"abcdefgh") for _ in range(rng.randint(lo, hi))) for _ in range(k))
    cases = {}
    desc = {}
    cases[1] = block_from_text(b"abc," * 1000); desc[1] = "periodic 'abc,'x1000: valid, 1000 psi cycles, every cycle holds X rows"
    cases[2] = block_from_text(b"ab" * 2000); desc[2] = "periodic 'ab'x2000: valid, no separator, X = {p}, 2000 cycles"
    cases[3] = (b"a" * 5000, 1234); desc[3] = "one-byte alphabet 'a'x5000 (psi = identity: 5000 cycles)"
    cases[4] = (b"," * 5000, 17); desc[4] = "one-byte alphabet ','x5000 (X = every row, psi = identity)"
    lw = bytes(rng.choice(b"abcde") for _ in range(70000))
    cases[5] = block_from_text((words(16000, 1, 9)[:80000] + b"," + lw)[:150000]); desc[5] = "valid 150,000 B block with one 70,000 B word (> MAXD 65,536)"
    cases[6] = block_from_text(bytes(rng.choice(b"abcde") for _ in range(60000))); desc[6] = "valid 60,000 B text with no ',' (V = 1, one 60,000 B word < MAXD)"
    L7 = bytes(rng.choice(b"ab,") for _ in range(20000)); cases[7] = (L7, rng.randrange(20000)); desc[7] = "random L over 'ab,' with random p: not a block-sort output"
    b3 = B.load(3, "x1")
    L3 = bytes(b3.L.tobytes())
    p3 = int(b3.p)
    n3 = len(L3)
    rs, rl, rb_ = b3.runs()
    runs = list(zip(rs.tolist(), rl.tolist(), rb_.tolist()))
    # 8: one corrupted L byte inside a long run (changes the byte histogram)
    st, ln, by = max(runs, key=lambda r: r[1])
    i8 = int(st) + int(ln) // 2
    newb = (int(by) + 1) % 256
    L8 = bytearray(L3); L8[i8] = newb
    cases[8] = (bytes(L8), p3); desc[8] = f"TRAIN x1 block 3, L[{i8}] {int(by)} -> {newb} (one corrupt byte)"
    # 9: two L bytes of different runs swapped (histogram preserved, cycle structure broken)
    ra, rb = runs[100], runs[len(runs) // 2]
    ia, ib = int(ra[0]), int(rb[0])
    assert L3[ia] != L3[ib]
    L9 = bytearray(L3); L9[ia], L9[ib] = L9[ib], L9[ia]
    cases[9] = (bytes(L9), p3); desc[9] = f"TRAIN x1 block 3, L[{ia}] <-> L[{ib}] swapped (bytes {L3[ia]}, {L3[ib]})"
    cases[10] = (L3, 0); desc[10] = "TRAIN x1 block 3 with p = 0 (valid edge: a rotation of T)"
    cases[11] = (L3, n3 - 1); desc[11] = "TRAIN x1 block 3 with p = n - 1"
    cases[12] = (L3, n3); desc[12] = "TRAIN x1 block 3 with p = n (invalid primary)"
    cases[13] = (b",", 0); desc[13] = "n = 1, L = ','"
    cases[14] = (b"a,", 0); desc[14] = "n = 2, L = 'a,', p = 0"
    cases[15] = block_from_text(words(3000, 1, 12)[:20000] + b",,,,,,," + words(2000, 1, 12)[:10000]); desc[15] = "valid text with a run of 8 commas (G1* refusal expected)"
    q = b",".join(bytes(rng.choice([b"xxxx\x03", b"yyyy\x00", b"zzzzz", b"ab"])) * rng.randint(1, 3) for _ in range(6000))
    cases[16] = block_from_text(q[:40000]); desc[16] = "valid text with RLE1 quartets and count bytes inside words (edit path)"
    w900 = bytes(rng.choice(b"pqrst") for _ in range(900))
    cases[17] = block_from_text(b",".join([w900] * 40 + [words(1, 1, 9) for _ in range(4000)])[:120000]); desc[17] = "valid text: a 900 B word visited 40 times (LONG > 64 B path) plus short words"
    txt = bytearray(rng.choice(b"abcdefghijklmnopqrstuvwxyz") for _ in range(300000))
    for j in range(0, 300000, 40000):
        txt[j] = ord(",")
    cases[18] = block_from_text(bytes(txt)); desc[18] = "valid 300,000 B text, ',' every 40,000 B (V = 9, words ~40 KB)"
    L19 = bytearray(L3); i19 = int(runs[200][0]); L19[i19] = ord(",")
    cases[19] = (bytes(L19), p3); desc[19] = f"TRAIN x1 block 3, L[{i19}] -> ',' (adds an X row; corrupt)"
    cases[20] = block_from_text(bytes(rng.randrange(256) for _ in range(100000))); desc[20] = "valid 100,000 B uniform random bytes (r ~ n; Open's r/n admission would refuse)"
    d = os.path.join(sys.argv[1], "synth")
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "manifest.tsv"), "w") as m:
        m.write("ord\tidx\tn\tprimary\tcrc\truns\trecords\n")
        for i, (L, p) in sorted(cases.items()):
            T = ref_decode(L, min(p, len(L) - 1)) if p < len(L) else bytes(len(L))
            open(os.path.join(d, f"b{i:04d}.L"), "wb").write(L)
            open(os.path.join(d, f"b{i:04d}.T"), "wb").write(T)
            r = 1 + sum(1 for j in range(1, len(L)) if L[j] != L[j - 1])
            m.write(f"{i}\t{i}\t{len(L)}\t{p}\t0\t{r}\t0\n")
            print(f"case {i}: n {len(L)} p {p} r {r} psi-cycles {cycles(L)} :: {desc[i]}", flush=True)


if __name__ == "__main__":
    main()
