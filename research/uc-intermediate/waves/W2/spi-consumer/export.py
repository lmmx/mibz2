"""Exporter for the SPI-consumer E1 kernel (waves/W2/spi-consumer).

For each block it writes two binary inputs for kernel/ (Rust):

  <out>/<sset>-<id>.spi   the exact separator-parse map Psi_X for X = {x : L[x] = ','} + {p} in X-rank coordinates:
                          maximal pieces (dom, img, width, code) sorted by dom, the RAW (pre-RLE1) dictionary of the
                          D distinct words (offsets + bytes), V, root = X-rank of p.
  <out>/<sset>-<id>.opn   Open's consumer inputs over Open's retained set R (maximal L runs <= 16 rows, plus p):
                          per-byte u16 rank queues (row order) with epoch cuts, maximal bands (byte-major, k order)
                          (end_k, dst, code), Open's dictionary layout (16 B slots + widths + LONG arena; short words
                          get a fresh code per band, LONG words are deduplicated, 1-byte words are literal codes),
                          the RLE1 code patches (row, new code) that Open's edited_length applies after wiring,
                          ret_start[257], m, root = retained rank of p.

The map is derived from the analysis oracles (T, sa) for speed; this is legitimate here because the E1 kernel
measures the CONSUMER only (the constructor is priced separately and W1's run-only constructors produce the same map:
--crosscheck compares the SPI pieces with waves/W1/interval-maps/fwd_build.py's run-only forward constructor).

RLE1 (bzip2 run-length stage 1): the exporter parses T sequentially (exact decoder semantics: after four equal bytes
the next byte is a count, then the state resets; a quartet ending at n has no count) and VERIFIES the SPI word-local
law: every count byte lies in the same word as its four letters and the word-local sequential parse of each distinct
word, started in the reset state, reproduces exactly the global quartets of every visit of that word. It records the
guard G1 (no one-byte word ',' in the dictionary), under which the law is provable (see spi-consumer.md s3).

usage: python3 export.py OUTDIR SSET ID [ID ...] [--crosscheck]
prints one JSON line per block with the exported counts.
"""
from __future__ import annotations

import json
import struct
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B  # noqa: E402

SEP = ord(",")


def rle1_quartets(T):
    """Exact sequential RLE1 parse. Returns (quartet starts q, count values) ; count byte at q+4 (absent if q+4 == n)."""
    n = len(T)
    head = np.ones(n, bool)
    head[1:] = T[1:] != T[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    qs, cs = [], []
    next_free = 0
    Tl = T  # numpy
    for s, l in zip(st[ln >= 4].tolist(), ln[ln >= 4].tolist()):
        e = s + l
        es = max(s, next_free)
        while e - es >= 4:
            q = es
            if q + 4 < n:
                c = int(Tl[q + 4])
            else:
                c = -1
            qs.append(q)
            cs.append(c)
            next_free = q + 5
            es = q + 5
            if c < 0:
                break
    # a quartet can also start right after a count byte that ends a T-run of length >= 4 handled above; runs of
    # length < 4 that start before next_free cannot form a quartet. A run of length >= 4 that starts at next_free - 1
    # (its first byte is a count byte) is handled by es = max(s, next_free).
    return np.array(qs, np.int64), np.array(cs, np.int64)


def unrle(T, qs, cs):
    out = bytearray()
    prev = 0
    Tb = T.tobytes()
    for q, c in zip(qs.tolist(), cs.tolist()):
        if c < 0:
            continue
        out += Tb[prev:q + 4]
        out += bytes([Tb[q]]) * c
        prev = q + 5
    out += Tb[prev:]
    return bytes(out)


def local_parse(w: bytes):
    """word-local sequential RLE1 parse from the reset state; returns list of (offset of count byte, letter, count)"""
    hits = []
    i, n = 0, len(w)
    prev, run = -1, 0
    while i < n:
        c = w[i]
        if c == prev:
            run += 1
        else:
            prev, run = c, 1
        if run == 4:
            if i + 1 < n:
                hits.append((i + 1, c, w[i + 1]))
                i += 2
                prev, run = -1, 0
                continue
        i += 1
    return hits


def edit_word(w: bytes, hits):
    if not hits:
        return w
    out = bytearray()
    prev = 0
    for j, letter, cnt in hits:
        out += w[prev:j]
        out += bytes([letter]) * cnt
        prev = j + 1
    out += w[prev:]
    return bytes(out)


def spi_export(b, path, qs, cs):
    n, L, T = b.n, b.L, b.T
    X = L == SEP
    X[b.p] = True
    rows, t, lens = b.tour(X)
    assert rows[0] == b.p
    V = len(rows)
    xr = np.flatnonzero(X)
    rank = np.full(n, -1, np.int64)
    rank[xr] = np.arange(V)
    src = rank[rows]
    tgt = np.roll(src, -1)
    Tb = T.tobytes()
    wid = {}
    words = []
    vw = np.empty(V, np.int64)
    for i, (a, l) in enumerate(zip(t.tolist(), lens.tolist())):
        w = Tb[a:a + l]
        k = wid.get(w)
        if k is None:
            k = len(words)
            wid[w] = k
            words.append(w)
        vw[i] = k
    o = np.argsort(src)
    s_w, s_t = vw[o], tgt[o]
    head = np.ones(V, bool)
    head[1:] = (s_w[1:] != s_w[:-1]) | (s_t[1:] != s_t[:-1] + 1)
    hs = np.flatnonzero(head)
    width = np.diff(np.append(hs, V))
    # codes by first appearance in domain (X-rank) order
    first = {}
    for w in s_w[hs].tolist():
        if w not in first:
            first[w] = len(first)
    remap = np.array([first[k] for k in range(len(words))], np.int64)
    pcode = remap[s_w[hs]]
    D = len(words)
    dwords = [None] * D
    for k, w in enumerate(words):
        dwords[remap[k]] = w
    # ---- RLE1 word-local law check (exact) ----
    g1 = b"," not in wid
    cpos = qs + 4
    cnt_ok = cs >= 0
    cpos = cpos[cnt_ok]
    vis_of = np.searchsorted(t, cpos, side="right") - 1          # visit containing the count byte
    qvis = np.searchsorted(t, qs[cnt_ok], side="right") - 1      # visit containing the quartet start
    span_ok = bool(np.all(qvis == vis_of))
    loc = {}
    law_ok = span_ok
    for k, w in enumerate(words):
        h = local_parse(w)
        if h:
            loc[k] = h
    # every visit's local hits must equal the global count bytes inside the visit
    glob = {}
    for v, c in zip(vis_of.tolist(), cpos.tolist()):
        glob.setdefault(v, []).append(c - int(t[v]))
    # visits of words with local hits
    hitwords = set(loc)
    for v in np.flatnonzero(np.isin(vw, list(hitwords))).tolist() if hitwords else []:
        want = [j for j, _, _ in loc[int(vw[v])]]
        if glob.get(v, []) != want:
            law_ok = False
            break
    for v, js in glob.items():
        if int(vw[v]) not in loc or [j for j, _, _ in loc[int(vw[v])]] != js:
            law_ok = False
            break
    lam = sum(len(w) for w in dwords)
    edited = [edit_word(w, local_parse(w)) for w in dwords]
    final_n = int(sum(int(wd) * len(edited[c]) for c, wd in zip(pcode.tolist(), width.tolist())))
    # ---- write ----
    off = np.zeros(D + 1, np.uint32)
    off[1:] = np.cumsum([len(w) for w in dwords])
    pieces = np.stack([hs, s_t[hs], width, pcode], 1).astype(np.uint32)
    root = int(rank[b.p])
    hdr = struct.pack("<4s10Q", b"SPI1", n, V, root, len(hs), D, lam, final_n, b.crc, int(g1), int(law_ok))
    with open(path, "wb") as f:
        f.write(hdr)
        f.write(pieces.tobytes())
        f.write(off.tobytes())
        f.write(b"".join(dwords))
    cls = np.digitize(lens, [17, 33, 65])
    return dict(V=V, pieces=len(hs), D=D, lam=lam, final_n=final_n, g1=g1, rle_law=law_ok, rle_words=len(loc),
                vis_le16=int((cls == 0).sum()), vis_le32=int((cls == 1).sum()), vis_le64=int((cls == 2).sum()),
                vis_gt64=int((cls == 3).sum()), bytes_gt64=int(lens[cls == 3].sum()), spi_root=root), (hs, s_t[hs], width, s_w[hs])


def open_export(b, path, qs, cs):
    n, L, T = b.n, b.L, b.T
    R = b.open_retained(16)
    rows, t, lens = b.tour(R)
    assert rows[0] == b.p
    m = len(rows)
    srt = np.flatnonzero(R)
    rank = np.full(n, -1, np.int64)
    rank[srt] = np.arange(m)
    src = rank[rows]
    trow = np.roll(rows, -1)
    tgt = rank[trow]
    abyte = L[trow].astype(np.int64)
    Ls = L[srt].astype(np.int64)
    oq = np.argsort(Ls, kind="stable")
    qstart = np.searchsorted(Ls[oq], np.arange(257))
    qpos_r = np.empty(m, np.int64)
    qpos_r[oq] = np.arange(m) - qstart[Ls[oq]]
    queue = srt[oq]                       # byte-major, row order inside a byte: these are rows; convert to ranks
    queue = rank[queue]
    Tb = T.tobytes()
    wid = {}
    vw = np.empty(m, np.int64)
    wl = lens
    words = []
    for i, (a, l) in enumerate(zip(t.tolist(), lens.tolist())):
        w = Tb[a:a + l]
        k = wid.get(w)
        if k is None:
            k = len(words)
            wid[w] = k
            words.append(w)
        vw[i] = k
    o = np.argsort(src)
    s_w, s_a, s_t = vw[o], abyte[o], tgt[o]
    s_q = qpos_r[s_t]
    head = np.ones(m, bool)
    head[1:] = (s_w[1:] != s_w[:-1]) | (s_a[1:] != s_a[:-1]) | (s_q[1:] != s_q[:-1] + 1) | ((s_t[1:] >> 16) != (s_t[:-1] >> 16))
    hs = np.flatnonzero(head)
    span = np.diff(np.append(hs, m))
    b_a, b_k, b_w = s_a[hs], s_q[hs], s_w[hs]
    ob = np.lexsort((b_k, b_a))           # byte-major, k order (the seal/wiring order)
    b_a, b_k, b_w, b_dst, b_span = b_a[ob], b_k[ob], b_w[ob], hs[ob], span[ob]
    cursors = np.searchsorted(b_a, np.arange(257))
    # dictionary: codes 0..255 literals; short (2..16 B) a fresh code per band; LONG (>= 17 B) deduplicated
    slots = [bytes([c]) + bytes(15) for c in range(256)]
    widths = [1] * 256
    longb = bytearray()
    longid = {}
    codes = np.empty(len(hs), np.int64)
    for j, w in enumerate(b_w.tolist()):
        wb = words[w]
        if len(wb) == 1:
            codes[j] = wb[0]
        elif len(wb) <= 16:
            codes[j] = len(slots)
            slots.append(wb + bytes(16 - len(wb)))
            widths.append(len(wb))
        else:
            k = longid.get(wb)
            if k is None:
                k = len(slots)
                longid[wb] = k
                st = len(longb)
                longb += wb
                slots.append(struct.pack("<II", st, len(longb)) + bytes(8))
                widths.append(0xFF)
            codes[j] = k
    # RLE1 patches (Open's edited_length: a fresh code for every retained row whose word holds a count byte)
    ok = cs >= 0
    cpos = qs[ok] + 4
    cval = cs[ok]
    letter = T[qs[ok]].astype(np.int64)
    vis = np.searchsorted(t, cpos, side="right") - 1
    per = {}
    for v, c, cv, le in zip(vis.tolist(), cpos.tolist(), cval.tolist(), letter.tolist()):
        per.setdefault(v, []).append((c - int(t[v]), le, cv))
    patches = []
    for v, hits in per.items():
        wb = words[int(vw[v])]
        eb = edit_word(wb, hits)
        code = len(slots)
        if len(eb) <= 16:
            slots.append(eb + bytes(16 - len(eb)))
            widths.append(len(eb))
        else:
            st = len(longb)
            longb += eb
            slots.append(struct.pack("<II", st, len(longb)) + bytes(8))
            widths.append(0xFF)
        patches.append((int(src[v]), code))
    D = len(slots)
    final_n = n + int((cval - 1).sum())
    # epoch cuts per byte: queue index k where the epoch (rank >> 16) increments
    root = int(rank[b.p])
    ret_start = np.searchsorted(srt, np.r_[b.C(), n]).astype(np.uint32)   # retained rank of each F-bucket start
    bands = np.stack([b_k + b_span, b_dst, codes, b_a], 1).astype(np.uint32)
    hdr = struct.pack("<4s10Q", b"OPN1", n, m, root, len(hs), D, len(longb), len(patches), final_n, b.crc, 0)
    with open(path, "wb") as f:
        f.write(hdr)
        f.write(queue.astype(np.uint32).tobytes())         # full ranks; the kernel stores the u16 low half + epoch
        f.write(qstart.astype(np.uint32).tobytes())
        f.write(cursors.astype(np.uint32).tobytes())
        f.write(bands.tobytes())
        f.write(ret_start.tobytes())
        f.write(b"".join(slots))
        f.write(bytes(widths))
        f.write(bytes(longb))
        f.write(np.array(patches, np.uint32).reshape(-1, 2).tobytes())
    lit = wl == 1
    return dict(final_n=final_n, m=m, bands=len(hs), open_D=D, open_long_bytes=len(longb), patches=len(patches), open_root=root,
                lit_visits=int(lit.sum()), short_visits=int(((wl > 1) & (wl <= 16)).sum()),
                long_visits=int((wl > 16).sum()))


def crosscheck(b, spi_pieces):
    sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/waves/W1/interval-maps")
    import fwd_build as FB  # noqa: E402
    cnt, res = FB.build(b, [SEP])
    dom, img, w, fw = res[0], res[1], res[2], res[3]
    mer = np.ones(len(dom), bool)
    mer[1:] = ~((fw[1:] == fw[:-1]) & (img[1:] == img[:-1] + w[:-1]))
    hs = np.flatnonzero(mer)
    wd = np.diff(np.append(dom[hs], dom[-1] + w[-1]))
    ph, pt, pw, pwid = spi_pieces
    same = len(hs) == len(ph) and np.array_equal(dom[hs], ph) and np.array_equal(img[hs], pt) and np.array_equal(wd, pw)
    # word identity partition must agree: map run-only trie node -> oracle word id one-to-one
    pairs = set(zip(fw[hs].tolist(), pwid.tolist()))
    bij = len(pairs) == len(set(fw[hs].tolist())) == len(set(pwid.tolist()))
    return dict(xcheck_pieces=bool(same), xcheck_words=bool(bij), fwd_max_pieces=cnt["max_pieces"])


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    xc = "--crosscheck" in sys.argv
    out, sset = args[0], args[1]
    for i in map(int, args[2:]):
        b = B.load(i, sset)
        qs, cs = rle1_quartets(b.T)
        post = unrle(b.T, qs, cs)
        import zlib  # noqa: F401  (bzip2 CRC is not zlib's; the kernel checks the manifest CRC)
        rec = dict(sset=sset, id=i, n=b.n, quartets=len(qs), post_n=len(post))
        r1, sp = spi_export(b, f"{out}/{sset}-{i}.spi", qs, cs)
        r2 = open_export(b, f"{out}/{sset}-{i}.opn", qs, cs)
        rec.update(r1)
        rec.update(r2)
        assert r1["final_n"] == len(post) == r2["final_n"], (r1["final_n"], len(post), r2["final_n"])
        if xc:
            rec.update(crosscheck(b, sp))
        print(json.dumps(rec), flush=True)
