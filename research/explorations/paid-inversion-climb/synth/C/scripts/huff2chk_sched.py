#!/usr/bin/env python3
"""huff2chk_sched.py: geometry of SparseStarts seeds and a discrete-event model of the direct route's pool,
shipped (full candidate list) against chained discovery (C-huff-2), at ten workers. Build-free MODEL, not a
measurement: per-block job times are x1 stage prices (T.STAGE_MS, corrected chase 29.2) apportioned by each
block's own symbols and BWT length from huff2chk_chain.py; held-out/dev scale the m-proportional terms by
m/n 0.2247 / 0.1267.

Pool rules copied from the shipped code (placed/contiguous.rs:275-370 at 10ffe9de12b6):
  take(): Finish(front) if front is planned (front advances when the Finish is TAKEN; finishes run in
  parallel); else Plan(next) if next - front < window (= workers x WINDOW_PER_WORKER = 40); else wait.
  A buffer is held from Plan start until its Finish completes (free LIFO), so the peak of held buffers is
  the number of distinct buffers a fresh process first-touches.
Chained variant: a block is plannable only once its start is known: a seed (sparse scan, or block 0) or
published when its predecessor's Huffman ends (Plan start + h + pub). The plannable block of lowest index
inside the window is taken first (the shipped order). Waiting workers wake `wake` us after the change.

Seeding rules: "win" = every start whose byte lies in [jD, jD + W) (the candidate as specified, W 64 KiB,
D 256 KiB); "first" = the first start at or after jD (scan forward from jD until a magic: a refinement).

    python3 huff2chk_sched.py            -> out/huff2chk_sched.json (and a printed table)
"""
import bisect
import heapq
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE / "out"
sys.path.insert(0, str(HERE.parents[1]))
import tools as T  # noqa: E402

KiB = 1024
WORKERS, WINDOW = 10, 40
S = T.STAGE_MS
SYMS, NN = T.N["syms"], T.N["n"]
NS_SYM_H = (S["scan+huffman"] - 5.981) * 1e6 / SYMS                # huffman_scan alone, ns a symbol
NS_SYM_MP = (S["mtf"] + S["pass1"]) * 1e6 / SYMS                      # MTF/RLE2 + Pass 1 (runs ~ syms)
NS_N_IND = (S["arena"] + S["eliminate"] + S["seal"] + S["wire"]) * 1e6 / NN
CHASE_CORR, VISIT = 29.2, 14.8                                        # vocab/prices.md corrections
FIN_M = (CHASE_CORR + VISIT) * 1e6 / NN                               # m-proportional finish, ns per n
FIN_B = (S["spell+check"] - VISIT) * 1e6 / NN                         # byte-proportional finish
TINY_US = 5.0                                                         # a non-Open block's whole job, us
PAGE_US = (3049 + 892) / 4881.0                                       # first touch of a 4 KiB page, us
PAGES_PER_BUF = (14826 - 10876) / (44 - 15)                           # marginal pages a pool buffer


def load(tag):
    d = json.loads((OUT / ("huff2chk_chain_%s.json" % tag)).read_text())
    return d["bytes"], d["blocks"]


def geometry(tag):
    if tag == "x4":
        nbytes, b1 = load("x1")
        L = 8 * nbytes
        return 4 * nbytes, [dict(b, start=b["start"] + c * L, end=b["end"] + c * L) for c in range(4) for b in b1]
    return load(tag)


def jobs(blocks, mscale=1.0, hm=1.0, fm=1.0):
    out = []
    for b in blocks:
        if b["nsel"] < 48:
            out.append((TINY_US * 0.5, TINY_US * 0.25, TINY_US * 0.25))
            continue
        h = b["nsym"] * NS_SYM_H / 1e3 * hm
        r = (b["nsym"] * NS_SYM_MP + b["n"] * NS_N_IND * mscale) / 1e3
        f = b["n"] * (FIN_M * mscale + FIN_B) / 1e3 * fm
        out.append((h, r, f))
    return out


def seeds_win(nbytes, blocks, W, D):
    s = {0}
    for i, b in enumerate(blocks):
        if (b["start"] // 8) % D < W:
            s.add(i)
    return s, min(1.0, W / D) * nbytes


def seeds_first(nbytes, blocks, D):
    starts = [b["start"] // 8 for b in blocks]
    s, scanned = {0}, 0
    for j in range(-(-nbytes // D)):
        k = bisect.bisect_left(starts, j * D)
        if k < len(starts):
            s.add(k)
            scanned += starts[k] - j * D + 6
    return s, scanned


def segments(blocks, J, seeds):
    idx = sorted(seeds)
    segs = []
    for a, z in zip(idx, idx[1:] + [len(blocks)]):
        segs.append((z - a, sum(blocks[i]["nsel"] >= 48 for i in range(a, z)),
                     sum(J[i][0] for i in range(a, z - 1)) / 1e3))
    return segs


def simulate(J, seeds=None, wake=10.0, pub=0.3, window=WINDOW):
    """(epoch makespan us, worker idle us, peak held buffers, waits). seeds None = shipped."""
    n = len(J)
    known = [0.0] * n if seeds is None else [None] * n
    if seeds is not None:
        for i in seeds:
            known[i] = 0.0
    planned_at, taken = [None] * n, [False] * n
    front = nxt = 0
    q = [(0.0, w, 0) for w in range(WORKERS)]
    heapq.heapify(q)
    end = idle = 0.0
    held = peak = waits = 0

    def plannable(t):
        if seeds is None:
            return nxt if nxt < n and nxt - front < window else None
        for i in range(front, min(n, front + window)):
            if not taken[i] and known[i] is not None and known[i] <= t:
                return i
        return None

    while q:
        t, w, rel = heapq.heappop(q)
        if rel:
            held -= 1
        if front < n and planned_at[front] is not None and planned_at[front] <= t:
            i = front
            front += 1
            done = t + J[i][2]
            end = max(end, done)
            heapq.heappush(q, (done, w, 1))
            continue
        i = plannable(t)
        if i is not None:
            taken[i] = True
            held += 1
            peak = max(peak, held)
            if seeds is None:
                nxt += 1
            h, r, _f = J[i]
            planned_at[i] = t + h + r
            if seeds is not None and i + 1 < n and known[i + 1] is None:
                known[i + 1] = t + h + pub
            heapq.heappush(q, (t + h + r, w, 0))
            continue
        if front >= n:
            continue
        cand = [p for p in planned_at if p is not None and p > t]
        if seeds is not None:
            cand += [k for k in known[front:front + window] if k is not None and k > t]
        nt = min(cand) if cand else (q[0][0] if q else t + 1.0)
        if nt <= t:
            nt = t + 1.0
        idle += nt + wake - t
        waits += 1
        heapq.heappush(q, (nt + wake, w, 0))
    return end, idle, peak, waits


def main():
    res = {}
    for tag, ms in (("x4", 1.0), ("heldout", 0.2247 / 0.1267), ("dev", 0.2247 / 0.1267)):
        nbytes, blocks = geometry(tag)
        J = jobs(blocks, ms)
        base, base_idle, base_peak, _ = simulate(J)
        o = dict(blocks=len(blocks), large=sum(b["nsel"] >= 48 for b in blocks),
                 cpu_ms=round(sum(map(sum, J)) / 1e3, 2), ideal_ms=round(sum(map(sum, J)) / 1e3 / WORKERS, 3),
                 shipped_epoch_ms=round(base / 1e3, 3), shipped_peak_buffers=base_peak, rules={})
        rules = [("win W64 D256 (as specified)", lambda: seeds_win(nbytes, blocks, 64 * KiB, 256 * KiB)),
                 ("win W64 D128", lambda: seeds_win(nbytes, blocks, 64 * KiB, 128 * KiB)),
                 ("win W64 D1024", lambda: seeds_win(nbytes, blocks, 64 * KiB, 1024 * KiB)),
                 ("first D128", lambda: seeds_first(nbytes, blocks, 128 * KiB)),
                 ("first D256", lambda: seeds_first(nbytes, blocks, 256 * KiB)),
                 ("first D512", lambda: seeds_first(nbytes, blocks, 512 * KiB))]
        for name, fn in rules:
            seeds, scanned = fn()
            segs = segments(blocks, J, seeds)
            v = dict(scanned_frac=round(scanned / nbytes, 4), seeds=len(seeds),
                     large_per_segment_mean=round(sum(s[1] for s in segs) / len(segs), 2),
                     large_per_segment_max=max(s[1] for s in segs), blocks_per_segment_max=max(s[0] for s in segs),
                     chain_ms_max=round(max(s[2] for s in segs), 3))
            if name.startswith("win"):
                W, D = (64 * KiB, int(name.split("D")[1].split()[0]) * KiB)
                v["windows"] = -(-nbytes // D)
                v["windows_without_start"] = v["windows"] - len({(blocks[i]["start"] // 8) // D for i in seeds
                                                                  if (blocks[i]["start"] // 8) % D < W})
            for window in (40, 56):
                e, idle, peak, waits = simulate(J, seeds, window=window)
                v["w%d" % window] = dict(stall_ms_wall=round((e - base) / 1e3, 3), peak_buffers=peak, waits=waits,
                                         extra_buffer_first_touch_ms_cpu=round(
                                             max(0, peak - base_peak) * PAGES_PER_BUF * PAGE_US / 1e3, 3))
            # sensitivity: Huffman share x0.8/1/1.25, finish x0.85/1/1.15, wake 5/30 us (window 40)
            st = []
            for hm in (0.8, 1.0, 1.25):
                for fm in (0.85, 1.0, 1.15):
                    Jv = jobs(blocks, ms, hm, fm)
                    for wake in (5.0, 30.0):
                        b0 = simulate(Jv, None, wake=wake)[0]
                        st.append((simulate(Jv, seeds, wake=wake)[0] - b0) / 1e3)
            st.sort()
            v["stall_sensitivity_ms_wall"] = dict(n=len(st), min=round(st[0], 3), median=round(st[len(st) // 2], 3),
                                                  max=round(st[-1], 3))
            o["rules"][name] = v
        res[tag] = o
    (OUT / "huff2chk_sched.json").write_text(json.dumps(res, indent=1))
    for tag, o in res.items():
        print(tag, {k: v for k, v in o.items() if k != "rules"})
        for name, v in o["rules"].items():
            print("   %-28s scan %5.1f%% seeds %4d large/seg %.2f max %2d chain_max %.2f ms | w40 stall %+.3f ms wall "
                  "peak %d (+FT %.2f ms CPU) | w56 stall %+.3f peak %d | sens median %+.3f [%+.3f, %+.3f]%s" % (
                      name, 100 * v["scanned_frac"], v["seeds"], v["large_per_segment_mean"],
                      v["large_per_segment_max"], v["chain_ms_max"], v["w40"]["stall_ms_wall"], v["w40"]["peak_buffers"],
                      v["w40"]["extra_buffer_first_touch_ms_cpu"], v["w56"]["stall_ms_wall"], v["w56"]["peak_buffers"],
                      v["stall_sensitivity_ms_wall"]["median"], v["stall_sensitivity_ms_wall"]["min"],
                      v["stall_sensitivity_ms_wall"]["max"],
                      " | windows %d without start %d" % (v["windows"], v["windows_without_start"]) if "windows" in v else ""))


if __name__ == "__main__":
    main()
