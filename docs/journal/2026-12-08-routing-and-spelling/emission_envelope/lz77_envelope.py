"""Own experiment (21:11Z): on 900 kB proxies of a bzip2 block (real JSONL records from the repository, and the
repository's Rust source corpus), measure (1) the bzip2 ratio and the BWT run density r/n after RLE1, against the
Wikidata census; (2) the greedy LZ77 envelope for any copying emitter: fraction of decoded bytes inside phrases of
length >= L, the part of it that is self-overlapping with period <= 64 (register fills), and phrase-distance quantiles."""

import bz2, sys, numpy as np, time


def rle1(b):
    out = bytearray()
    i = 0
    n = len(b)
    while i < n:
        j = i
        while j < n and b[j] == b[i] and j - i < 255 + 4:
            j += 1
        run = j - i
        if run >= 4:
            out += bytes([b[i]]) * 4
            out.append(run - 4)
        else:
            out += b[i:j]
        i = j
    return bytes(out)


def sa_doubling(t, cyclic):
    a = np.frombuffer(t, dtype=np.uint8).astype(np.int64)
    n = len(a)
    rank = a.copy()
    k = 1
    while True:
        if cyclic:
            second = rank[(np.arange(n) + k) % n]
        else:
            second = np.full(n, -1, dtype=np.int64)
            second[: n - k] = rank[k:] if k < n else second[:0]
        order = np.lexsort((second, rank))
        r1 = rank[order]
        r2 = second[order]
        diff = np.concatenate(([1], ((r1[1:] != r1[:-1]) | (r2[1:] != r2[:-1])).astype(np.int64)))
        new = np.empty(n, dtype=np.int64)
        new[order] = np.cumsum(diff) - 1
        rank = new
        if rank.max() == n - 1 or k >= n:
            return order
        k *= 2


def runs_of_bwt(t):
    sa = sa_doubling(t, True)
    n = len(t)
    a = np.frombuffer(t, dtype=np.uint8)
    L = a[(sa - 1) % n]
    return 1 + int(np.count_nonzero(L[1:] != L[:-1]))


def lz_envelope(t):
    n = len(t)
    sa = sa_doubling(t, False)
    rank = np.empty(n, dtype=np.int64)
    rank[sa] = np.arange(n)
    sa = sa.tolist()
    rk = rank.tolist()
    lcp = [0] * n
    h = 0
    for i in range(n):  # Kasai
        r = rk[i]
        if r > 0:
            j = sa[r - 1]
            while i + h < n and j + h < n and t[i + h] == t[j + h]:
                h += 1
            lcp[r] = h
            if h:
                h -= 1
        else:
            h = 0
    L = np.array(lcp + [0], dtype=np.int64)  # L[r] = lcp(sa[r-1], sa[r])
    lg = max(1, (n + 1).bit_length())
    table = [L]
    for j in range(1, lg):
        prev = table[-1]
        step = 1 << (j - 1)
        if step >= len(prev):
            break
        table.append(np.minimum(prev[:-step], prev[step:]))

    def rmq(a, b):  # min L[a..b], a<=b
        k = (b - a + 1).bit_length() - 1
        return int(min(table[k][a], table[k][b - (1 << k) + 1]))

    psv = [-1] * n
    st = []
    for r in range(n):
        while st and sa[st[-1]] > sa[r]:
            st.pop()
        psv[r] = st[-1] if st else -1
        st.append(r)
    nsv = [-1] * n
    st = []
    for r in range(n - 1, -1, -1):
        while st and sa[st[-1]] > sa[r]:
            st.pop()
        nsv[r] = st[-1] if st else -1
        st.append(r)
    plcp = [rmq(psv[r] + 1, r) if psv[r] >= 0 else 0 for r in range(n)]
    nlcp = [rmq(r + 1, nsv[r]) if nsv[r] >= 0 else 0 for r in range(n)]
    psv = [sa[x] if x >= 0 else -1 for x in psv]
    nsv = [sa[x] if x >= 0 else -1 for x in nsv]
    LPF = [0] * n
    SRC = [-1] * n
    for r in range(n):
        p = sa[r]
        a, b = plcp[r] if psv[r] >= 0 else 0, nlcp[r] if nsv[r] >= 0 else 0
        if a >= b:
            LPF[p] = a
            SRC[p] = psv[r]
        else:
            LPF[p] = b
            SRC[p] = nsv[r]
    i = 0
    phrases = []
    while i < n:
        l = LPF[i]
        if l <= 0:
            phrases.append((i, 1, -1))
            i += 1
        else:
            phrases.append((i, l, SRC[i]))
            i += l
    return phrases


def report(name, raw):
    t0 = time.time()
    enc = rle1(raw)
    n = len(enc)
    r = runs_of_bwt(enc)
    ratio = len(raw) / len(bz2.compress(raw, 9))
    ph = lz_envelope(raw)
    N = len(raw)
    print(
        f"{name}: N={N}, bzip2 ratio {ratio:.1f}x, n after RLE1={n} (u={n / N:.3f}), r={r}, r/n={r / n:.4f}, LZ77 phrases z={len(ph)} ({time.time() - t0:.0f}s)"
    )
    for L in (8, 16, 32, 64, 128, 256):
        cov = sum(l for i, l, s in ph if l >= L and s >= 0)
        fill = sum(l for i, l, s in ph if l >= L and s >= 0 and i - s <= 64 and i - s < l)
        cnt = sum(1 for i, l, s in ph if l >= L and s >= 0)
        print(
            f"   L={L:3d}: bytes in phrases >= L {cov / N:6.1%} ({cnt} phrases, mean length {cov / max(cnt, 1):7.1f}); of which self-overlapping period<=64 fills {fill / N:6.2%}"
        )
    d = sorted(i - s for i, l, s in ph if l >= 64 and s >= 0)
    if d:
        print(
            "   distances of phrases >= 64: quantiles 10/50/90%:",
            d[len(d) // 10],
            d[len(d) // 2],
            d[9 * len(d) // 10],
        )


src = bz2.decompress(
    open(
        os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../../")
        + "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
        "rb",
    ).read()
)[:900000]
js = open(
    os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../../")
    + "docs/notebook/2026-12-02-segmented-scratch-decoupled-flush/runs.jsonl",
    "rb",
).read()[:900000]
report("JSONL records", js)
report("Rust source", src)
