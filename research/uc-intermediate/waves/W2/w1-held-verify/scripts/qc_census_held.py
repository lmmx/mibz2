"""Composed-permutation census (E0, exact counts on captures; oracle-derived ONLY for counting/validation).

Question: Open materialises its retained successor map S as `edges[..m]` (4 B a row) by wiring it from the
front's u16 queue Q and the seal's bands. S = Q o sigma^-1, where
  * Q (k -> D-rank) is the front's byte queues in byte-major order (k-space), u16 low halves + epoch cuts,
    stored in 2 KiB chunks of 1,008 ranks (src/runs/ranks.rs:378-428);
  * sigma (k -> D-rank of the SOURCE) is a piecewise translation, one piece per band (seal output).
This script builds, per block and from the captures only as oracles for checking:
  * the D-ordered band directory ("DB") that a wiring-free chase needs: pieces of sigma^-1 in D order, split at
    queue-chunk ends, epoch cuts, and the 96 anchor sentinels (x and x+1 boundaries);
  * the rank directory W (u64 per 32 D-rows: prefix count:32 | piece-start bitmap:32);
  * the exact identity S(x) == Q16[addr_b + (x - dst_b)] | epoch_b << 16 for every retained row x (asserted);
  * the per-block working-set ledger (KiB) for Open, body A (wiring-free) and body B (A + tape over dead arena).
Piece boundaries use the MAXIMAL band rule (census/bands.py); Open's own bands (block-costs.tsv) are a refinement,
so the identity holds for them too, and every size is ALSO reported at Open's band count.

Usage: python3 -B qc_census.py OUT.tsv ID [ID ...]      (x1 TRAIN ids only; never HELD)
"""
import sys
from multiprocessing import Pool

import numpy as np

ROOT = "/home/user/mibz2/research/uc-intermediate"
sys.path.insert(0, ROOT + "/tools")
import blocks as B  # noqa: E402

CHUNK, STRIDE = 1008, 1024          # u16 ranks used / slot per 2 KiB chunk (open::CHUNK, open::STRIDE)
N_ANCH = 96                         # out_tail_tour::N
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"


def block_costs():
    rows = open(COSTS).read().splitlines()
    head = rows[0].split("\t")
    out = {}
    for r in rows[1:]:
        d = dict(zip(head, r.split("\t")))
        out[int(d["block"])] = {k: (float(v) if "." in v else int(v)) for k, v in d.items()}
    return out


def maximal_band_starts(b, srt, S, ks, LRS, wl, wst):
    """D-ordered piece starts of sigma^-1 under the maximal band rule (consecutive sources -> consecutive
    k in one byte with one word).  Returns bool[m] start flags."""
    m = len(srt)
    same = np.zeros(m, bool)
    cand = np.flatnonzero((ks[1:] == ks[:-1] + 1) & (LRS[1:] == LRS[:-1]) & (wl[1:] == wl[:-1]))
    T = b.T
    n = b.n
    TT = np.concatenate([T, T[:16384]])
    ok = np.ones(len(cand), bool)
    Lw = wl[cand]
    a0, b0 = wst[cand], wst[cand + 1]
    for k in range(int(Lw.max()) if len(Lw) else 0):
        live = ok & (Lw > k)
        if not live.any():
            break
        idx = np.flatnonzero(live)
        ok[idx[TT[(a0[idx] + k) % n] != TT[(b0[idx] + k) % n]]] = False
    same[cand[ok] + 1] = True
    return ~same


def analyse(i):
    b = B.load(i, "x1")
    n, L = b.n, b.L
    st, ln, by = b.runs()
    mask = b.open_retained()
    srt = np.flatnonzero(mask)                       # D order (row order) of retained rows
    m = len(srt)
    d_of = np.full(n, -1, np.int64)
    d_of[srt] = np.arange(m)
    rows, t, lens = b.tour(mask)                     # tour order (ORACLE: sa)
    dr = d_of[rows]
    S = np.empty(m, np.int64)
    S[dr] = np.roll(dr, -1)                          # successor in D-ranks (ORACLE, for checking only)
    wl = np.empty(m, np.int64); wl[dr] = lens
    wst = np.empty(m, np.int64); wst[dr] = t
    root = int(d_of[b.p])
    # ---- the front's queue Q: retained rows grouped by L byte, row order inside a byte (no oracle) ----
    LR = L[srt].astype(np.int64)
    order = np.argsort(LR, kind="stable")            # k -> D-rank
    Q = order
    thin = np.bincount(LR, minlength=256)
    base = np.concatenate(([0], np.cumsum(thin)))[:256]
    kinv = np.empty(m, np.int64); kinv[order] = np.arange(m)
    qi = kinv - base[LR]                             # index of each D-rank inside its byte queue
    # chunk ids: allocated when entry j*CHUNK of a byte is queued, in row (= D) order
    nch = (thin + CHUNK - 1) // CHUNK
    firsts = []
    for a in np.flatnonzero(nch):
        js = np.arange(nch[a])
        firsts.append(np.stack([Q[base[a] + js * CHUNK], np.full(len(js), a), js], 1))
    firsts = np.concatenate(firsts)
    firsts = firsts[np.argsort(firsts[:, 0], kind="stable")]
    chunk_id = {}
    for cid, (_, a, j) in enumerate(firsts.tolist()):
        chunk_id[(a, j)] = cid
    used_chunks = len(firsts)
    # u16 address (in u16 units) of every k
    aK = LR[Q]
    qiK = np.arange(m) - base[aK]
    cidK = np.array([chunk_id[(a, j)] for a, j in zip(aK.tolist(), (qiK // CHUNK).tolist())], np.int64)
    addrK = cidK * STRIDE + qiK % CHUNK
    Q16 = np.zeros(used_chunks * STRIDE + 32, np.uint16)
    Q16[addrK] = (Q & 0xFFFF).astype(np.uint16)
    # ---- sigma^-1 per source x: ks[x] = k of S(x) ----
    ks = kinv[S]
    LRS = LR[S]
    start = maximal_band_starts(b, srt, S, ks, LRS, wl, wst)
    bands_max = int(start.sum())
    # splits a wiring-free chase needs inside a band: queue-chunk ends and epoch cuts (target side)
    addr_x = addrK[ks]                               # u16 address of the target of x
    ep_x = S >> 16
    chunk_split = np.zeros(m, bool)
    chunk_split[1:] = (~start[1:]) & ((addr_x[1:] != addr_x[:-1] + 1))
    epoch_split = np.zeros(m, bool)
    epoch_split[1:] = (~start[1:]) & (~chunk_split[1:]) & (ep_x[1:] != ep_x[:-1])
    piece = start | chunk_split | epoch_split
    # anchor sentinels: x = at[i] is its own piece (stop code, self loop) and x+1 starts a piece
    at = (root + np.arange(N_ANCH) * m // N_ANCH) % m
    anch = np.zeros(m, bool)
    anch[at] = True
    anch[(at + 1) % m] = True
    anchor_new = int((anch & ~piece).sum())
    pieces_d = piece | anch
    P = int(pieces_d.sum())
    # ---- the composed lookup, exactly as the kernel would do it, checked against S on every row ----
    ps = np.flatnonzero(pieces_d)                    # piece start D-ranks (sorted)
    delta = addr_x[ps] - ps                          # u16 address offset of the piece
    epoch = ep_x[ps]
    pid = np.cumsum(pieces_d) - 1                    # piece of every x (rank of starts <= x)
    # rank directory: 32-row granules, prefix = starts strictly before the granule
    g = (m + 31) // 32
    bits = np.zeros(g * 32, np.uint64); bits[:m] = pieces_d
    bm = (bits.reshape(g, 32) * (np.uint64(1) << np.arange(32, dtype=np.uint64))).sum(1).astype(np.uint64)
    pre = np.concatenate(([0], np.cumsum(pieces_d[: (g - 1) * 32].reshape(g - 1, 32).sum(1)))) if g > 1 else np.zeros(1, np.int64)
    x = np.arange(m)
    sh = (31 - (x & 31)).astype(np.uint64)
    low = (bm[x >> 5] << sh) & np.uint64(0xFFFFFFFF)  # shlx r32: keep bits <= x&31 of the granule
    # vectorised popcount of 32-bit values
    v = low.astype(np.uint64)
    v = v - ((v >> np.uint64(1)) & np.uint64(0x55555555))
    v = (v & np.uint64(0x33333333)) + ((v >> np.uint64(2)) & np.uint64(0x33333333))
    v = (v + (v >> np.uint64(4))) & np.uint64(0x0F0F0F0F)
    pc = ((v * np.uint64(0x01010101)) & np.uint64(0xFFFFFFFF)) >> np.uint64(24)
    bidx = pre[x >> 5] + pc.astype(np.int64) - 1
    assert np.array_equal(bidx, pid), "rank directory disagrees with piece ids"
    y = Q16[x + delta[bidx]].astype(np.int64) | (epoch[bidx] << 16)
    sent = np.zeros(m, bool); sent[at] = True
    ok_rows = ~sent
    assert np.array_equal(y[ok_rows], S[ok_rows]), "composed successor != S"
    # sentinel rows: their piece is (stop, self); the original successor is kept as the lane's initial word
    # word equality inside every piece (so one code per piece is exact)
    assert np.all(~start[1:] <= ((wl[1:] == wl[:-1]))), "piece with two word lengths"
    # single cycle through root (the chase's taken == m and trace_cycle conditions)
    seen = np.zeros(m, bool)
    cur, cnt = root, 0
    order_t = np.empty(m, np.int64)
    while not seen[cur]:
        seen[cur] = True; order_t[cnt] = cur; cnt += 1; cur = S[cur]
    assert cnt == m and cur == root
    # ---- sizes ----
    bits_needed = int(np.ceil(np.log2(m)))
    dmin, dmax = int(delta.min()), int(delta.max())
    # per-chunk touched u16 slots (payload + the 32 B overshoot store at the tail)
    fill = np.minimum(np.maximum(thin[firsts[:, 1]] - firsts[:, 2] * CHUNK, 0), CHUNK)
    q_touch_lines = int(np.sum((fill * 2 + 30 + 63) // 64))
    ns = int((ln > 16).sum())
    pr = int(np.searchsorted(st, b.p, "right") - 1)
    if ln[pr] > 16:                                  # primary splits a strip: fragments stay thick
        ns += int(b.p > st[pr]) + int(b.p < st[pr] + ln[pr] - 1) - 1
    return dict(id=i, n=n, m=m, r=len(st), ns=ns, root=root, bits=bits_needed, used_chunks=used_chunks,
                q_payload_kib=round(2 * m / 1024, 2), q_alloc_kib=round(used_chunks * 2048 / 1024, 2),
                q_touch_kib=round(q_touch_lines * 64 / 1024, 2),
                bands_max=bands_max, chunk_split=int(chunk_split.sum()), epoch_split=int(epoch_split.sum()),
                anchor_new=anchor_new, pieces=P, granules=g, w_kib=round(g * 8 / 1024, 2),
                db_kib=round(P * 8 / 1024, 2), delta_min=dmin, delta_max=dmax,
                pieces_per_granule_max=int(np.add.reduceat(pieces_d.astype(np.int64), np.arange(0, m, 32)).max()),
                pre_max=int(pre.max()), epochs=int(S.max() >> 16) + 1, exact=1)


if __name__ == "__main__":
    out = sys.argv[1]
    ids = [int(a) for a in sys.argv[2:]]
    tr, _ = B.split("x1")
    # W2 checker copy: the TRAIN-only assert is lifted after TRAIN reproduction (w1-held-verify.md)
    with Pool(int(__import__("os").environ.get("QC_PROCS", "3"))) as p:
        res = p.map(analyse, ids)
    cols = list(res[0].keys())
    with open(out, "w") as f:
        f.write("\t".join(cols) + "\n")
        for r in res:
            f.write("\t".join(str(r[c]) for c in cols) + "\n")
    print("wrote", out, len(res), "blocks")
