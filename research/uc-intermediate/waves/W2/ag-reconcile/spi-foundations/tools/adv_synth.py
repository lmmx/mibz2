"""Adversarial witnesses for the spi-foundations reconcile (reconciler's own script; rot_sort/block_from_text/
ref_decode copied from W2 spi--check/tools/synth_check.py). Writes DIR/synth/{manifest.tsv,bNNNN.L,bNNNN.T} in the
W2 synthetic format (ids 101..) and DIR/x1/{manifest.tsv,b0000..} for the checkpoint's prototype (which only reads x1).
Cases:
 101  wrap word 'a' (non-separator tail) is a proper prefix of the frequent word 'ab,' and T starts with 'b,m...':
      the wrap row sorts strictly inside the X-rank interval of 'ab,' -> 'every distinct word is one contiguous
      X-rank interval' fails on a valid single-cycle block with V >= 256.
 102  as 101 but with the RLE1-safe word set and a second wrap prefix depth (wrap 'ab' inside 'abc,').
 103  valid block whose word longer than 65,536 B (prototype path_buf CAP_DEPTH) -- prototype robustness.
usage: python3 -I adv_synth.py DIR
"""
import os, random, sys
import numpy as np

def rot_sort(t):
    n = len(t)
    a = np.frombuffer(t, dtype=np.uint8).astype(np.int64)
    rank = a.copy(); k = 1
    while True:
        key2 = rank[(np.arange(n) + k) % n]
        order = np.lexsort((np.arange(n), key2, rank))
        r1, r2 = rank[order], key2[order]
        new = np.empty(n, np.int64)
        new[order] = np.concatenate(([0], np.cumsum((r1[1:] != r1[:-1]) | (r2[1:] != r2[:-1]))))
        rank = new; k *= 2
        if rank.max() == n - 1 or k >= n: break
    return np.lexsort((np.arange(n), rank))

def block_from_text(t):
    o = rot_sort(t); n = len(t)
    tb = np.frombuffer(t, dtype=np.uint8)
    return tb[(o - 1) % n].tobytes(), int(np.where(o == 0)[0][0]), o

def ref_decode(L, p):
    n = len(L); Lb = np.frombuffer(L, dtype=np.uint8)
    psi = np.argsort(Lb, kind="stable"); F = Lb[psi]
    out = np.empty(n, np.uint8); x = p
    for t in range(n):
        out[t] = F[x]; x = psi[x]
    return out.tobytes()

def word_intervals(t, L, p, o, sep=ord(",")):
    """X-rank order word ids; return (V, D, number of maximal word-id runs in X-rank order, wrap word, its X-rank,
    the X-rank interval of every row whose word equals the wrap word's extension class)."""
    n = len(t); Lb = np.frombuffer(L, dtype=np.uint8)
    X = Lb == sep; X[p] = True
    xr = np.flatnonzero(X); V = len(xr)
    pos = o[xr]                     # text start of each X row (rotation start)
    ordt = np.argsort(pos, kind="stable"); tpos = pos[ordt]
    wl = np.diff(np.append(tpos, n))
    wlen = np.empty(V, np.int64); wlen[ordt] = wl
    ids = {}; wid = np.empty(V, np.int64)
    for q in range(V):
        w = t[int(pos[q]): int(pos[q]) + int(wlen[q])]
        wid[q] = ids.setdefault(w, len(ids))
    runs = 1 + int(np.count_nonzero(wid[1:] != wid[:-1]))
    return V, len(ids), runs, wid, pos, wlen

def main():
    D = sys.argv[1]; rng = random.Random(7)
    cases = {}; desc = {}
    vocab = [b"ab"] * 30 + [bytes(rng.choice(b"cdefghijklmnopq") for _ in range(rng.randint(1, 6))) for _ in range(400)]
    body = b",".join(rng.choice(vocab) for _ in range(9000))
    t101 = b"b,m," + body + b",a"                      # wrap word 'a' ; rotation of its row = 'ab,m,' + ...
    cases[101] = t101; desc[101] = "wrap word 'a' proper prefix of frequent 'ab,'; T starts 'b,m,' (wrap row inside the 'ab,' interval)"
    vocab2 = [b"abc"] * 30 + [bytes(rng.choice(b"defghijklmnopq") for _ in range(rng.randint(1, 6))) for _ in range(400)]
    body2 = b",".join(rng.choice(vocab2) for _ in range(9000))
    t102 = b"c,k," + body2 + b",ab"
    cases[102] = t102; desc[102] = "wrap word 'ab' proper prefix of frequent 'abc,'; T starts 'c,k,'"
    long = bytes(rng.choice(b"rstuvw") for _ in range(70000))
    t103 = b",".join(rng.choice(vocab) for _ in range(3000)) + b"," + long + b","
    cases[103] = t103; desc[103] = "valid block with one 70,000 B word (> prototype path_buf 65,536)"
    for sub in ("synth", "x1"):
        os.makedirs(os.path.join(D, sub), exist_ok=True)
    ms = open(os.path.join(D, "synth", "manifest.tsv"), "w"); mx = open(os.path.join(D, "x1", "manifest.tsv"), "w")
    for m in (ms, mx): m.write("ord\tidx\tn\tprimary\tcrc\truns\trecords\n")
    for k, (i, t) in enumerate(sorted(cases.items())):
        L, p, o = block_from_text(t)
        T = ref_decode(L, p); assert T == t, "reference decode != text (not single-cycle?)"
        V, Dn, runs, wid, pos, wlen = word_intervals(t, L, p, o)
        r = 1 + sum(1 for j in range(1, len(L)) if L[j] != L[j - 1])
        # locate the wrap row (the X row whose word does not end in ',') and its neighbours
        wq = [q for q in range(V) if t[int(pos[q]) + int(wlen[q]) - 1] != ord(",")]
        info = ""
        for q in wq:
            info += f" wrap X-rank {q} word {t[int(pos[q]):int(pos[q])+int(wlen[q])]!r} neighbours' words " \
                    f"{t[int(pos[q-1]):int(pos[q-1])+int(wlen[q-1])]!r} | {t[int(pos[q+1]):int(pos[q+1])+int(wlen[q+1])]!r}"
        for sub, m, bid in (("synth", ms, i), ("x1", mx, k)):
            open(os.path.join(D, sub, f"b{bid:04d}.L"), "wb").write(L)
            open(os.path.join(D, sub, f"b{bid:04d}.T"), "wb").write(T)
            m.write(f"{bid}\t{bid}\t{len(L)}\t{p}\t0\t{r}\t0\n")
        print(f"case {i} (x1 b{k:04d}): n {len(t)} p {p} r {r} V {V} D {Dn} word-id runs in X-rank order {runs} "
              f"(= D would mean every word one interval){info} :: {desc[i]}", flush=True)
    ms.close(); mx.close()

if __name__ == "__main__":
    main()
