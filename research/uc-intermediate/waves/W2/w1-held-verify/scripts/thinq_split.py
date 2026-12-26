"""I3 ThinQ compressibility: can the front emit the byte queues in <= 1.1 B a retained row?

The closure atlas reopens wiring variants (dst-order DBands, aliased links, backward wire) only for
a ThinQ under ~128 KB a block (<= 1.1 B a retained row). Shipped: u16 low halves (2 B a row) in
2 KiB chunks of 1,008 ranks, epochs cut every 2^16.

Q_a = retained ranks (row-order rank among retained rows) of the retained rows with L byte a, in
row order (= F order of their images; the arrival law). The front knows each thin run's start
rank (the global counter) and width when it emits the run.

Formats measured (exact, per block, train only):
  u16      shipped payload 2 B/row; chunk span sum_a ceil(thin_a/1008)*2 KiB
  d8       per-byte u8 deltas d = Q[k]-Q[k-1] (first: Q[0]-0), escape when d > 255 (escape costs
           a 4 B side record); sequential decode only (prefix sum)
  wW       random-access windows of W entries: u32 base + W u8 offsets (Q[k]-base) when the
           window's span <= 255, else u32 base + W u16 offsets when span <= 65535, else 4 B/entry
  dW       windows of W entries: u32 base + W u8 deltas (escape 4 B side record when d > 255);
           random access by a prefix sum from the window start
Usage: python3 thinq.py [N|all]
"""
import sys
from multiprocessing import Pool

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402

WS = (16, 32, 64, 128)


def one(i):
    b = B.load(i, "x1")
    mask = b.open_retained()
    y = np.flatnonzero(mask)
    m = len(y)
    a = b.L[y].astype(np.int64)
    o = np.argsort(a, kind="stable")
    q = o.astype(np.int64)          # retained ranks grouped by byte, row order within a byte
    ab = a[o]
    first = np.ones(m, bool)
    first[1:] = ab[1:] != ab[:-1]
    d = np.empty(m, np.int64)
    d[1:] = q[1:] - q[:-1]
    d[first] = q[first]             # first entry of a byte: delta from 0
    thin = np.bincount(a, minlength=256)
    res = {"id": i, "m": m, "u16_payload": 2 * m,
           "u16_span": int(sum(-(-t // 1008) for t in thin if t) * 2048)}
    esc = d > 255
    res["d8_esc"] = int(esc.sum())
    res["d8_bytes"] = int(m + 4 * esc.sum())
    # thin runs: a run start is an entry whose delta != 1 or the first of a byte (exact runs in
    # Q_a coincide with maximal thin runs except where two same-byte runs are separated only by
    # strip rows; count both)
    res["q_runs"] = int(((d != 1) | first).sum())
    for W in WS:
        tot_w = 0
        tot_d = 0
        for c in np.flatnonzero(thin):
            s = np.searchsorted(ab, c)
            e = s + thin[c]
            qa = q[s:e]
            da = d[s:e]
            nw = -(-len(qa) // W)
            for k in range(nw):
                seg = qa[k * W:(k + 1) * W]
                span = seg[-1] - seg[0]
                if span <= 255:
                    tot_w += 4 + len(seg)
                elif span <= 65535:
                    tot_w += 4 + 2 * len(seg)
                else:
                    tot_w += 4 + 4 * len(seg)
                dd = da[k * W:(k + 1) * W]
                # first delta of a window is replaced by the base
                tot_d += 4 + len(seg) + 4 * int((dd[1:] > 255).sum())
        res[f"w{W}_bytes"] = int(tot_w)
        res[f"d{W}_bytes"] = int(tot_d)
    return res


if __name__ == "__main__":
    tr = B.split("x1")[int(sys.argv[2]) if len(sys.argv) > 2 else 0]   # W2 checker copy: split index (0 TRAIN, 1 HELD)
    arg = sys.argv[1] if len(sys.argv) > 1 else "24"
    ids = tr if arg == "all" else [tr[k] for k in np.linspace(0, len(tr) - 1, int(arg)).astype(int)]
    with Pool(1) as p:   # W2 checker copy: one process
        rows = p.map(one, ids)
    import json
    for r in rows:
        print(json.dumps(r))
    M = sum(r["m"] for r in rows)
    nb = len(rows)
    print(f"# pooled {nb} train blocks, m {M} ({M / nb:.0f}/blk)")
    print(f"# u16 payload {2.0:.3f} B/row; chunk span {sum(r['u16_span'] for r in rows) / M:.3f} B/row "
          f"({sum(r['u16_span'] for r in rows) / nb / 1024:.1f} KiB/blk)")
    e = sum(r["d8_esc"] for r in rows)
    print(f"# d8: escapes {e} = {e / M:.4f} of entries; {sum(r['d8_bytes'] for r in rows) / M:.4f} B/row; "
          f"Q-runs/row {sum(r['q_runs'] for r in rows) / M:.4f}")
    for W in WS:
        bw = sum(r[f'w{W}_bytes'] for r in rows)
        bd = sum(r[f'd{W}_bytes'] for r in rows)
        over_w = sum(r[f'w{W}_bytes'] > 128 * 1024 for r in rows)
        over_d = sum(r[f'd{W}_bytes'] > 128 * 1024 for r in rows)
        print(f"# W={W}: windowed-offset {bw / M:.4f} B/row ({bw / nb / 1024:.1f} KiB/blk, {over_w}/{nb} blocks > 128 KiB); "
              f"windowed-delta {bd / M:.4f} B/row ({bd / nb / 1024:.1f} KiB/blk, {over_d}/{nb} > 128 KiB)")
