"""R7 run-signature-sources, count 3: validation + construction-side share.

(a) Validation of the counting model on the oracle text: for every certified pair (z, z' = z - D)
    from the window ending at z's run, check Theorem W1 exactly:
      L[z] == L[z'] and LF(z) - LF(z') == beta_c - alpha_c computed from per-byte prefix counts
    (the decoder-side formula, no oracle), and that the measured depth k equals the brute-force
    common suffix of T[:sa[z]] and T[:sa[z']] (oracle), on a random sample.
(b) Construction side: share of strips (maximal runs > 16) and of strip rows inside B windows, and the
    oracle left-context depth of those strips' first rows (a strip pair certifies its image pair
    LF(S), LF(S') only at depth >= 2).
ANALYSIS ONLY: sa, T are oracles.
"""
import sys, json
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R7/run-signature-sources")
import blocks as B
from wincount import classes, prev_same, depth_pairs

rng = np.random.default_rng(7)


def run_block(bid, Ws):
    b = B.load(bid)
    st, ln, by = b.runs()
    r = len(st)
    lf = b.lf()
    R = b.open_retained()
    L = b.L
    T = b.T
    sa = b.sa.astype(np.int64)
    C = b.C()
    # per-byte prefix counts at run starts (decoder-side: Pass-1 running counters)
    occ_at_run = np.zeros((r, 256), np.int32)
    cnt = np.zeros(256, np.int64)
    # vectorised: cumulative counts per byte at run starts
    onehot_w = np.zeros((r, 256), np.int64)
    onehot_w[np.arange(r), by] = ln
    cum = np.cumsum(onehot_w, axis=0) - onehot_w          # counts before each run
    out = []
    v = (by.astype(np.uint32) << 20) | np.minimum(ln, (1 << 20) - 1).astype(np.uint32)
    thick = ln > 16
    for W in Ws:
        nw = r - W + 1
        K = np.stack([v[j:j + nw] for j in range(W)], axis=1)
        cls = classes(K)
        prev = prev_same(cls)
        # (a) W1 check on the window ending at run j
        j = np.arange(W - 1, r)
        i = j - W + 1
        ok = prev[i] >= 0
        jj, ii = j[ok], i[ok]
        ip = prev[ii]
        D = st[ii] - st[ip]
        jp = jj - (ii - ip)                                # partner run index
        assert (by[jp] == by[jj]).all() and (ln[jp] == ln[jj]).all()
        c = by[jj]
        beta = cum[jj, c]
        alpha = cum[jp, c]
        lf_pred_off = beta - alpha                         # Theorem W1 offset, decoder-side
        lf_true_off = lf[st[jj]] - lf[st[jp]]
        w1_ok = bool((lf_pred_off == lf_true_off).all())
        # sampled brute-force depth check
        samp = rng.choice(len(jj), size=min(300, len(jj)), replace=False)
        z = st[jj[samp]]
        zp = z - D[samp]
        k, _, _ = depth_pairs(L, lf, R, z, zp)
        bf = []
        for a, bb in zip(sa[z].tolist(), sa[zp].tolist()):
            q = 0
            while q < 4096 and T[(a - 1 - q) % b.n] == T[(bb - 1 - q) % b.n]:
                q += 1
            bf.append(q)
        depth_ok = bool((np.minimum(k, 4096) == np.array(bf)).all())
        # (b) construction side: strips inside B windows (union) and certified-by-ending-window strips
        diff = np.zeros(r + 1, np.int64)
        ib = np.flatnonzero(prev >= 0)
        np.add.at(diff, ib, 1)
        np.add.at(diff, ib + W, -1)
        cov_run = np.cumsum(diff[:-1]) > 0
        strips = int(thick.sum())
        strips_cov = int((thick & cov_run).sum())
        strip_rows = int(ln[thick].sum())
        strip_rows_cov = int(ln[thick & cov_run].sum())
        # depth of certified strips (window ending at the strip's run), first row of the strip
        sel = thick[jj]
        zs = st[jj[sel]]
        zsp = zs - D[sel]
        ks, _, _ = depth_pairs(L, lf, R, zs, zsp)
        rec = dict(block=bid, W=W, w1_offset_law_ok=w1_ok, w1_pairs=int(len(jj)), depth_bruteforce_ok=depth_ok,
                   depth_samples=int(len(samp)), strips=strips, strips_cov=strips_cov,
                   strip_rows=strip_rows, strip_rows_cov=strip_rows_cov,
                   strips_cert=int(sel.sum()), strips_cert_depth_ge2=int((ks >= 2).sum()),
                   strips_cert_depth_ge16=int((ks >= 16).sum()), strips_cert_rows=int(ln[jj[sel]].sum()))
        out.append(rec)
        print(json.dumps(rec), flush=True)
    return out


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1].split(",")]
    Ws = [int(a) for a in sys.argv[2].split(",")] if len(sys.argv) > 2 else [1, 2, 4, 8]
    for bid in ids:
        run_block(bid, Ws)
