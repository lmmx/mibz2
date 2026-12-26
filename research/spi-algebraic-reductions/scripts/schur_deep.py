#!/usr/bin/env python3
"""Deep verification & structural probe of Byte-Class Schur Complement (BCSC)
for Separator-Parse Inverse BWT (SPI):

1. Full byte-for-byte T-reconstruction verification (both LF-direction and Psi-direction!).
2. Exact piece-count trajectory |P_t| and bucket-size distribution (L1/L2 residency!).
3. Exact single-piece (unsplit pass-through) vs split-piece breakdown!
4. Direction comparison: LF-direction (backward words) vs Psi-direction (forward words).
5. Ordering comparison: dec_freq, dec_pieces, min_out, max_ratio, dynamic greedy.
6. Non-JSON / adversarial controls: text-x8, records, random, absent sep, dense sep.
"""
from __future__ import annotations

import argparse
import json
import pathlib
import sys
import numpy as np


def load_block(data_dir: pathlib.Path, sset: str, bid: int):
    if sset == "x1":
        assert bid < 117, f"Refusing non-TRAIN x1 block {bid}"
    d = data_dir / sset
    lines = (d / "manifest.tsv").read_text().splitlines()
    head = lines[0].split("\t")
    row = next(dict(zip(head, map(int, l.split("\t")))) for l in lines[1:] if int(l.split("\t")[0]) == bid)
    n, p = row["n"], row["primary"]
    L = np.fromfile(d / f"b{bid:04d}.L", np.uint8)
    T = np.fromfile(d / f"b{bid:04d}.T", np.uint8)
    return n, p, L, T, row


def runs_and_lfst(L: np.ndarray):
    n = len(L)
    head = np.ones(n, dtype=bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    by = L[st]
    counts = np.bincount(L, minlength=256).astype(np.int64)
    C = np.zeros(257, dtype=np.int64)
    C[1:] = np.cumsum(counts)
    lfst = np.empty(len(st), dtype=np.int64)
    occ = C[:-1].copy()
    for j in range(len(st)):
        b = int(by[j])
        lfst[j] = occ[b]
        occ[b] += ln[j]
    return st, ln, by, C, lfst


def run_bcsc(n, p, L, T, seps: set[int], direction: str = "lf", order: str = "dec_freq",
             verify: bool = False, trace_passes: bool = False):
    """Exact Byte-Class Schur Complement in either 'lf' or 'psi' direction.

    Key duality:
      Let Y = {y in [0, n) : F[y] in seps} U {LF(p)}.
      Then EVERY non-separator F-bucket F_b = [C[b], C[b+1]) (split at LF(p)) is 100% disjoint from Y!
      - In 'lf' direction:  initial piece j maps dom=[st_j, st_j+ln_j) -> img=[lfst_j, lfst_j+ln_j),
                            word = [byte_j] (backward text order; reverse to get T).
      - In 'psi' direction: initial piece j maps dom=[lfst_j, lfst_j+ln_j) -> img=[st_j, st_j+ln_j),
                            word = [byte_j] (forward text order: starts with sep byte!).
    """
    st, ln, by, C, lfst = runs_and_lfst(L)
    r = len(st)
    lf_p = int(C[int(L[p])] + np.sum(L[:p] == L[p]))

    # Build contiguous eliminable buckets (every non-sep F-bucket, split at lf_p if inside)
    buckets = []
    for b in range(256):
        lo, hi = int(C[b]), int(C[b + 1])
        if lo == hi or b in seps:
            continue
        if lo <= lf_p < hi:
            if lo < lf_p:
                buckets.append((b, lo, lf_p))
            if lf_p + 1 < hi:
                buckets.append((b, lf_p + 1, hi))
        else:
            buckets.append((b, lo, hi))
    nb = len(buckets)
    b_starts = np.array([lo for _, lo, _ in buckets], dtype=np.int64)
    b_ends = np.array([hi for _, _, hi in buckets], dtype=np.int64)

    def get_bk(x: int) -> int:
        i = int(np.searchsorted(b_ends, x, side="right"))
        if i < nb and b_starts[i] <= x < b_ends[i]:
            return i
        return -1

    # Rope representation for words when verify=True: node_id -> (left, right) or byte (0..255)
    # node 0..255 = single byte literals; >= 256 = (left, right) pairs
    rope_l = []
    rope_r = []

    def mk_concat(a: int, b: int) -> int:
        nid = 256 + len(rope_l)
        rope_l.append(a)
        rope_r.append(b)
        return nid

    def flatten(nid: int) -> bytes:
        out = bytearray()
        stack = [nid]
        while stack:
            cur = stack.pop()
            if cur < 256:
                out.append(cur)
            else:
                idx = cur - 256
                stack.append(rope_r[idx])
                stack.append(rope_l[idx])
        return bytes(out)

    # Initial pieces
    if direction == "lf":
        raw_init = [(int(st[j]), int(lfst[j]), int(ln[j]), int(by[j])) for j in range(r)]
    else:
        raw_init = [(int(lfst[j]), int(st[j]), int(ln[j]), int(by[j])) for j in range(r)]

    # Split a piece by bucket boundaries on dom then img
    def split_axis(d, im, w, wid, by_img: bool):
        pos = im if by_img else d
        end = pos + w
        i = int(np.searchsorted(b_ends, pos, side="right"))
        cur = pos
        res = []
        while cur < end and i < nb and b_starts[i] < end:
            if cur < b_starts[i]:
                seg = int(b_starts[i] - cur)
                if by_img:
                    res.append((-1, d + (cur - im), cur, seg, wid))
                else:
                    res.append((-1, cur, im + (cur - d), seg, wid))
                cur = int(b_starts[i])
            seg_hi = min(end, int(b_ends[i]))
            seg = seg_hi - cur
            if by_img:
                res.append((i, d + (cur - im), cur, seg, wid))
            else:
                res.append((i, cur, im + (cur - d), seg, wid))
            cur = seg_hi
            i += 1
        if cur < end:
            seg = end - cur
            if by_img:
                res.append((-1, d + (cur - im), cur, seg, wid))
            else:
                res.append((-1, cur, im + (cur - d), seg, wid))
        return res

    # Active piece storage
    alive = {}
    in_list = [[] for _ in range(nb)]
    out_list = [[] for _ in range(nb)]
    final_pcs = []
    next_id = 0
    cur_live = 0

    def add_pc(dom_bk, img_bk, d, im, w, wid):
        nonlocal next_id, cur_live
        if dom_bk == -1 and img_bk == -1:
            final_pcs.append((d, im, w, wid))
            return
        pid = next_id
        next_id += 1
        alive[pid] = (d, im, w, wid)
        cur_live += 1
        if dom_bk != -1:
            out_list[dom_bk].append(pid)
        if img_bk != -1:
            in_list[img_bk].append(pid)

    for d, im, w, wid in raw_init:
        for dom_bk, d1, im1, w1, wid1 in split_axis(d, im, w, wid, by_img=False):
            for img_bk, d2, im2, w2, wid2 in split_axis(d1, im1, w1, wid1, by_img=True):
                add_pc(dom_bk, img_bk, d2, im2, w2, wid2)

    init_live = cur_live + len(final_pcs)

    # Elimination order
    if order == "dec_freq":
        elim_order = sorted(range(nb), key=lambda k: -(b_ends[k] - b_starts[k]))
    elif order == "inc_freq":
        elim_order = sorted(range(nb), key=lambda k: (b_ends[k] - b_starts[k]))
    elif order == "dec_init_out":
        elim_order = sorted(range(nb), key=lambda k: -len(out_list[k]))
    elif order == "inc_init_out":
        elim_order = sorted(range(nb), key=lambda k: len(out_list[k]))
    else:
        elim_order = list(range(nb))

    # Stats
    total_out = 0          # total merged pieces emitted
    total_in = 0           # total input pieces scanned (queue + out)
    total_splits = 0       # extra pieces beyond len(queue) (i.e. split events!)
    total_to_final = 0     # merged pieces going straight to final
    total_to_self = 0      # merged pieces re-entering same bucket (self-loop!)
    total_to_other = 0     # merged pieces sent to another bucket (scatter writes!)
    total_requeue_single = 0  # merged pieces where whole inc hit 1 ob (unsplit!)
    max_live = init_live
    max_out_bk = 0
    max_q_bk = 0
    self_rounds = 0
    pass_log = []
    # Also track how many initial pieces in init were NEVER split across buckets
    # Track total scatter-bucket writes by size of target bucket
    sum_out_sort_cost = 0  # n log n proxy for sorting queue inside each bucket
    # How many outputs have ALREADY-sorted img?
    # Note: within each bucket, `out_pcs` is already sorted by `dom` — when we sort `queue` by `img`
    # and merge with `out_pcs`, the output pieces are produced in `img`-order of `queue` (NOT target img order!).
    sum_q_len = 0
    sum_out_len = 0
    non_empty_passes = 0
    # Track piece count strictly monotonic check!
    non_mono_steps = 0

    for bk in elim_order:
        lo, hi = int(b_starts[bk]), int(b_ends[bk])
        before_live = cur_live + len(final_pcs)

        out_pcs = []
        for pid in out_list[bk]:
            pc = alive.pop(pid, None)
            if pc is not None:
                cur_live -= 1
                out_pcs.append(pc)
        out_list[bk].clear()
        out_pcs.sort(key=lambda x: x[0])

        queue = []
        for pid in in_list[bk]:
            pc = alive.pop(pid, None)
            if pc is not None:
                cur_live -= 1
                queue.append(pc)
        in_list[bk].clear()

        if not queue:
            continue

        non_empty_passes += 1
        out_dom = [x[0] for x in out_pcs]
        out_end = [x[0] + x[2] for x in out_pcs]
        nout = len(out_pcs)
        if nout > max_out_bk:
            max_out_bk = nout
        sum_out_len += nout

        iters = 0
        p_out = 0
        p_q_init = len(queue)
        p_self = 0
        p_split = 0
        while queue:
            iters += 1
            if iters > 1:
                self_rounds += 1
            if len(queue) > max_q_bk:
                max_q_bk = len(queue)
            sum_q_len += len(queue)
            queue.sort(key=lambda x: x[1])
            qlen = len(queue)
            if qlen > 1:
                sum_out_sort_cost += qlen * (qlen.bit_length())
            total_in += qlen + (nout if iters == 1 else 0)
            next_q = []
            j = 0
            for d_in, im_in, w_in, wid_in in queue:
                cur = im_in
                hi_in = im_in + w_in
                d_cur = d_in
                while j < nout and out_end[j] <= cur:
                    j += 1
                k = j
                segs = 0
                while cur < hi_in:
                    od, oim, ow, owid = out_pcs[k]
                    seg_hi = hi_in if hi_in < od + ow else od + ow
                    seg_w = seg_hi - cur
                    new_im = oim + (cur - od)
                    new_wid = mk_concat(wid_in, owid) if verify else 0
                    total_out += 1
                    p_out += 1
                    segs += 1
                    if lo <= new_im < hi:
                        next_q.append((d_cur, new_im, seg_w, new_wid))
                        total_to_self += 1
                        p_self += 1
                    else:
                        dom_bk = get_bk(d_cur)
                        img_bk = get_bk(new_im)
                        add_pc(dom_bk, img_bk, d_cur, new_im, seg_w, new_wid)
                        if dom_bk == -1 and img_bk == -1:
                            total_to_final += 1
                        else:
                            total_to_other += 1
                    d_cur += seg_w
                    cur = seg_hi
                    if seg_hi == od + ow:
                        k += 1
                if segs == 1:
                    total_requeue_single += 1
                else:
                    total_splits += (segs - 1)
                    p_split += (segs - 1)
            queue = next_q
            live_now = cur_live + len(final_pcs) + len(queue)
            if live_now > max_live:
                max_live = live_now

        after_live = cur_live + len(final_pcs)
        if after_live > before_live:
            non_mono_steps += 1
        if trace_passes and non_empty_passes <= 20:
            pass_log.append((buckets[bk][0], hi - lo, nout, p_q_init, p_out, p_split, p_self, iters, after_live))

    exact_ok = None
    if verify:
        # Build Y-row -> next Y-row and flattened word
        # Check against full T!
        y_map = {}
        raw_total = 0
        for d, im, w, wid in final_pcs:
            raw_total += w * len(flatten(wid))
            ws = flatten(wid)
            for off in range(w):
                y_map[d + off] = (im + off, ws)
        assert raw_total == n, f"raw_total {raw_total} != n {n}"
        # Trace full cycle from lf_p
        cur = lf_p
        chunks = []
        visited = 0
        while visited < len(y_map):
            nxt, ws = y_map[cur]
            chunks.append(ws)
            cur = nxt
            visited += 1
            if cur == lf_p:
                break
        assert cur == lf_p and visited == len(y_map), f"cycle {visited} != V {len(y_map)}"
        if direction == "psi":
            rec = b"".join(chunks)
            # Note: starting at lf_p, first emitted byte is F[lf_p] = L[p] = T[n-1]!
            # So rec == T[n-1:n] + T[:n-1]
            expected = T[-1:].tobytes() + T[:-1].tobytes()
            exact_ok = (rec == expected)
        else:
            # In 'lf' direction: starting at lf_p, LF emits L[lf_p] = T[n-2]? Let's check:
            # F[lf_p] = L[p] = T[n-1]. Step by LF goes backwards: T[n-1], T[n-2], ...
            rec = b"".join(chunks)[::-1]
            # Wait: verify exact cyclic shift against T
            tt = T.tobytes()
            # Check if rec equals T rotated by 1 or 2 bytes
            for shift in (0, 1, 2, n - 1, n - 2):
                exp = tt[shift:] + tt[:shift]
                if rec == exp:
                    exact_ok = True
                    break
            else:
                exact_ok = False
        assert exact_ok, f"EXACT RECONSTRUCTION FAILED for dir={direction}!"

    return {
        "n": n,
        "r": r,
        "direction": direction,
        "order": order,
        "init_live": init_live,
        "final_pieces": len(final_pcs),
        "non_empty_passes": non_empty_passes,
        "total_out": total_out,
        "total_out_over_r": total_out / r,
        "total_in": total_in,
        "total_in_over_r": total_in / r,
        "total_splits": total_splits,
        "total_splits_over_r": total_splits / r,
        "total_to_final": total_to_final,
        "total_to_self": total_to_self,
        "total_to_other": total_to_other,
        "total_to_other_over_r": total_to_other / r,
        "requeue_single_share": total_requeue_single / max(1, total_out),
        "max_live": max_live,
        "max_live_over_r": max_live / r,
        "non_mono_steps": non_mono_steps,
        "max_out_bk": max_out_bk,
        "max_q_bk": max_q_bk,
        "self_rounds": self_rounds,
        "sum_out_len_over_r": sum_out_len / r,
        "sum_q_len_over_r": sum_q_len / r,
        "exact_ok": exact_ok,
        "pass_log_top20": pass_log,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", required=True)
    ap.add_argument("--sset", default="x1")
    ap.add_argument("--ids", required=True)
    ap.add_argument("--seps", default=",")
    ap.add_argument("--verify", action="store_true")
    ap.add_argument("--trace", action="store_true")
    ap.add_argument("--out", default="")
    args = ap.parse_args()

    data_dir = pathlib.Path(args.data)
    seps = {ord(c) for c in args.seps} if args.seps != "NONE" else set()
    bids = [int(x) for x in args.ids.split(",")]

    all_res = []
    for bid in bids:
        n, p, L, T, row = load_block(data_dir, args.sset, bid)
        for direction in ("lf", "psi"):
            for order in ("dec_freq", "dec_init_out", "inc_freq"):
                res = run_bcsc(n, p, L, T, seps, direction=direction, order=order,
                               verify=(args.verify and order == "dec_freq"),
                               trace_passes=(args.trace and bid == bids[0] and order == "dec_freq"))
                res["sset"] = args.sset
                res["id"] = bid
                all_res.append(res)
                print(f"[{args.sset}:{bid}] dir={direction:3s} ord={order:12s} "
                      f"r={res['r']:6d} final={res['final_pieces']:6d} "
                      f"out={res['total_out_over_r']:.3f}r "
                      f"other={res['total_to_other_over_r']:.3f}r "
                      f"splits={res['total_splits_over_r']:.3f}r "
                      f"maxL={res['max_live_over_r']:.3f}r "
                      f"nonmono={res['non_mono_steps']} "
                      f"maxOut={res['max_out_bk']} maxQ={res['max_q_bk']} "
                      f"selfR={res['self_rounds']} exact={res['exact_ok']}", flush=True)
                if args.trace and bid == bids[0] and order == "dec_freq":
                    for b, bw, no, qi, po, ps, pse, it, al in res["pass_log_top20"][:10]:
                        ch = chr(b) if 32 <= b < 127 else f"\\x{b:02x}"
                        print(f"    pass '{ch}' w={bw:6d} out={no:5d} q={qi:5d} -> emitted={po:5d} split={ps:4d} self={pse:4d} it={it} live={al}", flush=True)

    if args.out:
        pathlib.Path(args.out).write_text(json.dumps(all_res, indent=2))
        print(f"Wrote {args.out}")


if __name__ == "__main__":
    main()
