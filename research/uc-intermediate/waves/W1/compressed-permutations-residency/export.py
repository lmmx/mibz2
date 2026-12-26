"""Export, per TRAIN block, the exact structures both chase kernels consume (for the isolated VM bench only).

Open replica: links[x] = code(x) << bits | S(x) with the 96 anchor sentinels installed (stop << bits | at[i]),
  initial[i] = the anchor's original link (out_tail_tour.rs:979-983).
Wiring-free (body A): W[g] = prefix(starts before granule g) << 32 | piece-start bitmap of rows 32g..32g+31,
  DB[b] = (code_b << bits | epoch_b << 16) << 32 | (u32)(addr_b - x_b) (u16 units), Q16 = the front's chunked
  queue (u16 low halves, 2 KiB chunks of 1,008), with N sentinel targets appended after the last chunk.
Codes: one code per piece (pid % (stop - 1)), so both kernels emit the same codes and their page tapes must be
equal byte for byte (checked by the bench).  Oracle use: S comes from the tour (sa) -- counting/validation only.
Usage: python3 -B export.py OUTDIR ID [ID ...]
"""
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import qc_census as Q  # noqa: E402
B = Q.B


def build(i):
    b = B.load(i, "x1")
    n, L = b.n, b.L
    mask = b.open_retained()
    srt = np.flatnonzero(mask)
    m = len(srt)
    d_of = np.full(n, -1, np.int64); d_of[srt] = np.arange(m)
    rows, t, lens = b.tour(mask)
    dr = d_of[rows]
    S = np.empty(m, np.int64); S[dr] = np.roll(dr, -1)
    wl = np.empty(m, np.int64); wl[dr] = lens
    wst = np.empty(m, np.int64); wst[dr] = t
    root = int(d_of[b.p])
    LR = L[srt].astype(np.int64)
    order = np.argsort(LR, kind="stable"); Qk = order
    thin = np.bincount(LR, minlength=256)
    base = np.concatenate(([0], np.cumsum(thin)))[:256]
    kinv = np.empty(m, np.int64); kinv[order] = np.arange(m)
    nch = (thin + Q.CHUNK - 1) // Q.CHUNK
    firsts = []
    for a in np.flatnonzero(nch):
        js = np.arange(nch[a])
        firsts.append(np.stack([Qk[base[a] + js * Q.CHUNK], np.full(len(js), a), js], 1))
    firsts = np.concatenate(firsts); firsts = firsts[np.argsort(firsts[:, 0], kind="stable")]
    cid = {(a, j): c for c, (_, a, j) in enumerate(firsts.tolist())}
    used = len(firsts)
    aK = LR[Qk]; qiK = np.arange(m) - base[aK]
    cidK = np.array([cid[(a, j)] for a, j in zip(aK.tolist(), (qiK // Q.CHUNK).tolist())], np.int64)
    addrK = cidK * Q.STRIDE + qiK % Q.CHUNK
    bits = max(1, int(np.ceil(np.log2(m))))
    stop = min((0xFFFFFFFF >> bits), 65535)
    N = Q.N_ANCH
    sent_base = used * Q.STRIDE
    Q16 = np.zeros(sent_base + N + 64, np.uint16)
    Q16[addrK] = (Qk & 0xFFFF).astype(np.uint16)
    ks = kinv[S]; LRS = LR[S]
    start = Q.maximal_band_starts(b, srt, S, ks, LRS, wl, wst)
    addr_x = addrK[ks]; ep_x = S >> 16
    piece = start.copy()
    piece[1:] |= (addr_x[1:] != addr_x[:-1] + 1) | (ep_x[1:] != ep_x[:-1])
    at = (root + np.arange(N) * m // N) % m
    piece_orig = piece.copy()
    pid0 = np.cumsum(piece_orig) - 1
    code_x = pid0 % (stop - 1)                         # one code per original piece
    links = ((code_x << bits) | S).astype(np.uint32)
    initial = links[at].copy()
    links_s = links.copy(); links_s[at] = ((stop << bits) | at).astype(np.uint32)
    # optional: refine to Open's band count (extra piece starts at node boundaries carry the same delta/code)
    extra = int(os.environ.get("QC_EXTRA_" + str(i), "0"))
    if extra > 0:
        rng = np.random.default_rng(i)
        cand = np.flatnonzero(~piece)
        piece[rng.choice(cand, size=min(extra, len(cand)), replace=False)] = True
    piece[at] = True; piece[(at + 1) % m] = True
    ps = np.flatnonzero(piece)
    pid = np.cumsum(piece) - 1
    delta = addr_x[ps] - ps
    hi = (code_x[ps] << bits) | ((ep_x[ps]) << 16)
    # sentinel pieces: self loop on the anchor through an appended target slot
    sp = pid[at]
    Q16[sent_base + np.arange(N)] = (at & 0xFFFF).astype(np.uint16)
    delta[sp] = sent_base + np.arange(N) - at
    hi[sp] = (stop << bits) | ((at >> 16) << 16)
    DB = ((hi.astype(np.uint64) << np.uint64(32)) | (delta.astype(np.int64) & 0xFFFFFFFF).astype(np.uint64))
    g = (m + 31) // 32
    pb = np.zeros(g * 32, np.uint64); pb[:m] = piece
    bm = (pb.reshape(g, 32) * (np.uint64(1) << np.arange(32, dtype=np.uint64))).sum(1).astype(np.uint64)
    cnt = pb.reshape(g, 32).sum(1).astype(np.int64)
    pre = np.concatenate(([0], np.cumsum(cnt)[:-1])).astype(np.uint64)
    W = (pre << np.uint64(32)) | bm
    # k-order band records for the constructor bench: (dst, span, delta, hi) in k order of their first target
    kfirst = ks[ps]
    ko = np.argsort(kfirst, kind="stable")
    span = np.diff(np.append(ps, m))
    rec = np.stack([ps[ko], span[ko], delta[ko] & 0xFFFFFFFF, hi[ko]], 1).astype(np.uint32)
    return dict(m=m, bits=bits, stop=stop, root=root, links=links_s, initial=initial, W=W, DB=DB, Q16=Q16, rec=rec,
                pages=m // 256 + N + 2)


def write(outdir, i, d):
    p = os.path.join(outdir, f"b{i:04d}")
    hdr = np.array([d["m"], d["bits"], d["stop"], d["root"], len(d["W"]), len(d["DB"]), len(d["Q16"]),
                    len(d["rec"]), d["pages"]], np.uint64)
    with open(p + ".qc", "wb") as f:
        f.write(hdr.tobytes())
        f.write(d["links"].astype("<u4").tobytes())
        f.write(d["initial"].astype("<u4").tobytes())
        f.write(d["W"].astype("<u8").tobytes())
        f.write(d["DB"].astype("<u8").tobytes())
        f.write(d["Q16"].astype("<u2").tobytes())
        f.write(d["rec"].astype("<u4").tobytes())


if __name__ == "__main__":
    outdir = sys.argv[1]
    os.makedirs(outdir, exist_ok=True)
    tr, _ = B.split("x1")
    for a in sys.argv[2:]:
        i = int(a)
        assert i in tr, "TRAIN only"
        d = build(i)
        write(outdir, i, d)
        print(i, "m", d["m"], "bits", d["bits"], "pieces", len(d["DB"]), "W", len(d["W"]), "Q16", len(d["Q16"]))
