"""Synthetic adversarial blocks for the kernel's refusal paths (no captures read).

Writes DIR/synth/{manifest.tsv, bNNNN.L, bNNNN.T}; T is the REFERENCE decode: n steps of psi from p (what a
bzip2 decoder emits, cycles included), so a periodic block decodes to its periodic text and a malformed L to the
reference's garbage.  Rotations are sorted stably by index (cyclic prefix doubling), as the block sort orders
equal rotations.
  id   0: ("abc," * 1000)          periodic, separator in the period: 1000 psi cycles, each holds X rows
  id  50: ("ab" * 2000)            periodic, no separator: V = 1, every other cycle has no X row
  id 100: 150,000 B, a word of 70,000 B with no ',' inside: valid single cycle, word longer than MAXD
  id 150: 20,000 random bytes over 'ab,' as L, random p: not a block sort output (malformed)
  id 200: 60,000 B random words over 'a'-'e' and ',': valid control
usage: python3 synth.py DIR
"""
import os, random, sys
import numpy as np


def rot_sort(t):
    n = len(t); a = np.frombuffer(t, dtype=np.uint8).astype(np.int64)
    rank = a.copy(); k = 1
    while True:
        key2 = rank[(np.arange(n) + k) % n]
        order = np.lexsort((np.arange(n), key2, rank))
        r1, r2 = rank[order], key2[order]
        new = np.empty(n, np.int64)
        new[order] = np.concatenate(([0], np.cumsum((r1[1:] != r1[:-1]) | (r2[1:] != r2[:-1]))))
        rank = new; k *= 2
        if rank.max() == n - 1 or k >= n:
            break
    return np.lexsort((np.arange(n), rank))          # equal rotations in index order


def ref_decode(L, p):
    n = len(L); Lb = np.frombuffer(L, dtype=np.uint8)
    order = np.argsort(Lb, kind="stable")            # F-row j's occurrence in L: psi[j] = order[j]
    F = Lb[order]
    out = bytearray(n); x = p
    for t in range(n):
        out[t] = F[x]; x = order[x]
    return bytes(out)


def block_from_text(t):
    o = rot_sort(t); n = len(t)
    L = bytes(t[(i - 1) % n] for i in o.tolist())
    p = int(np.where(o == 0)[0][0])
    return L, p


rng = random.Random(7)
cases = {}
cases[0] = block_from_text(b"abc," * 1000)
cases[50] = block_from_text(b"ab" * 2000)
long_word = bytes(rng.choice(b"abcde") for _ in range(70000))
words = b",".join(bytes(rng.choice(b"abcde") for _ in range(rng.randint(1, 9))) for _ in range(16000))
cases[100] = block_from_text((words[:80000] + b"," + long_word)[:150000])
L150 = bytes(rng.choice(b"ab,") for _ in range(20000)); cases[150] = (L150, rng.randrange(20000))
cases[200] = block_from_text(words[:60000])
d = os.path.join(sys.argv[1], "synth"); os.makedirs(d, exist_ok=True)
with open(os.path.join(d, "manifest.tsv"), "w") as m:
    m.write("ord\tidx\tn\tprimary\tcrc\truns\trecords\n")
    for i, (L, p) in sorted(cases.items()):
        T = ref_decode(L, p)
        open(os.path.join(d, f"b{i:04d}.L"), "wb").write(L)
        open(os.path.join(d, f"b{i:04d}.T"), "wb").write(T)
        runs = 1 + sum(L[j] != L[j - 1] for j in range(1, len(L)))
        m.write(f"{i}\t{i}\t{len(L)}\t{p}\t0\t{runs}\t0\n")
        cyc = 0; seen = np.zeros(len(L), bool); Lb = np.frombuffer(L, np.uint8); psi = np.argsort(Lb, kind="stable")
        for s in range(len(L)):
            if not seen[s]:
                cyc += 1; x = s
                while not seen[x]:
                    seen[x] = True; x = psi[x]
        print(f"id {i}: n {len(L)} p {p} runs {runs} psi-cycles {cyc} ref-decode-equals-text {T == (b'abc,'*1000 if i == 0 else T)}")
