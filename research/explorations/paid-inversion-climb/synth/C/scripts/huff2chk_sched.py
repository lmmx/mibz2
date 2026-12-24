#!/usr/bin/env python3
"""huff2chk_sched.py: geometry of SparseStarts windows and a discrete-event model of the direct route's pool,
shipped (full candidate list) against chained discovery (C-huff-2), at ten workers. Build-free model, not a
measurement: per-block job times are x1 stage prices (T.STAGE_MS, corrected chase) apportioned by each block's
own symbols and BWT length from huff2chk_chain.py.

Pool rules copied from the shipped code (placed/contiguous.rs:275-370 at 10ffe9de12b6):
  take(): Finish(front) if front is planned (front advances when the Finish is TAKEN; finishes run in
  parallel); else Plan(next) if next - front < window (= workers x WINDOW_PER_WORKER = 40); else wait.
Chained variant: a block is plannable only once its start is known: a seed (found by the sparse window
scan, or block 0), or published when its predecessor's Huffman ends (Plan start + h + publication). The
plannable block of lowest index inside the window is taken first. Waiting workers wake after `wake` us.

    python3 huff2chk_sched.py            -> out/huff2chk_sched.json (and a printed table)
"""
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
# x1 stage prices (ms) over the 233 Open blocks, apportioned per unit
S = T.STAGE_MS
SYMS, NN = T.N["syms"], T.N["n"]
NS_SYM_H = S["scan+huffman"] * 1e6 / SYMS - 5.981e6 / SYMS  # huffman_scan alone: 35.605 ms / syms
NS_SYM_MP = (S["mtf"] + S["pass1"]) * 1e6 / SYMS             # MTF/RLE2 + Pass 1, per symbol (runs ~ syms)
NS_N_IND = (S["arena"] + S["eliminate"] + S["seal"] + S["wire"]) * 1e6 / NN
CHASE_CORR = 29.2                                            # vocab/prices.md correction (stale 42.644)
NS_N_FIN = (CHASE_CORR + S["spell+check"]) * 1e6 / NN
TINY_US = 5.0                                                # a non-Open block's whole job (us), generous


def load(tag):
    d = json.loads((OUT / ("huff2chk_chain_%s.json" % tag)).read_text())
    return d["bytes"], d["blocks"]


def geometry(tag):
    if tag == "x4":
        nbytes, b1 = load("x1")
        L = 8 * nbytes
        blocks = [dict(b, start=b["start"] + c * L, end=b["end"] + c * L) for c in range(4) for b in b1]
        return 4 * nbytes, blocks
    return load(tag)


def jobs(blocks, heldout_scale=False):
    """(huffman us, rest-of-plan us, finish us) per block. heldout_scale: scale m-proportional terms by the
    held-out m/n (0.2247 against 0.1267 on x1)."""
    k = 0.2247 / 0.1267 if heldout_scale else 1.0
    out = []
    for b in blocks:
        if b["nsel"] < 48:
            out.append((TINY_US * 0.5, TINY_US * 0.25, TINY_US * 0.25))
            continue
        h = b["nsym"] * NS_SYM_H / 1e3
        r = (b["nsym"] * NS_SYM_MP + b["n"] * NS_N_IND * k) / 1e3
        # finish: chase and visit work scale with m; byte-proportional spelling, CRC, first touch do not
        fin_m = (CHASE_CORR + 14.8) * 1e6 / NN
        fin_b = (S["spell+check"] - 14.8) * 1e6 / NN
        f = b["n"] * (fin_m * k + fin_b) / 1e3
        out.append((h, r, f))
    return out


def seeds_for(nbytes, blocks, W, D):
    """Blocks whose start byte lies in some window [jD, jD + W) (plus block 0, known from the header)."""
    s = {0}
    for i, b in enumerate(blocks):
        byte = b["start"] // 8
        if byte % D < W:
            s.add(i)
    return s


def segments(nbytes, blocks, J, seeds):
    idx = sorted(seeds)
    segs = []
    for a, z in zip(idx, idx[1:] + [len(blocks)]):
        large = sum(blocks[i]["nsel"] >= 48 for i in range(a, z))
        chain_ms = sum(J[i][0] for i in range(a, z - 1)) / 1e3  # serial Huffman before the last start
        segs.append((z - a, large, chain_ms))
    return segs


def simulate(J, seeds=None, wake=10.0, pub=0.3, t0=0.0):
    """Makespan (us) of the epoch from t0. seeds None = shipped (every start known at t0)."""
    n = len(J)
    known = [t0] * n if seeds is None else [None] * n
    if seeds is not None:
        for i in seeds:
            known[i] = t0
    planned_at = [None] * n
    taken = [False] * n
    front = 0
    nxt = 0  # shipped: next candidate index
    free_at = [t0] * WORKERS
    idle = 0.0
    # event loop: workers ask for work at times; process in time order
    q = [(t0, w) for w in range(WORKERS)]
    heapq.heapify(q)
    pending_wait = []  # (since, worker) waiting
    end = t0
    events = []  # future (time, kind, i): plan done / start published

    def plannable(t):
        if seeds is None:
            return nxt if nxt < n and nxt - front < WINDOW else None
        for i in range(front, min(n, front + WINDOW)):
            if not taken[i] and known[i] is not None and known[i] <= t:
                return i
        return None

    while q:
        t, w = heapq.heappop(q)
        # Finish at the front?
        if front < n and planned_at[front] is not None and planned_at[front] <= t:
            i = front
            front += 1
            done = t + J[i][2]
            end = max(end, done)
            heapq.heappush(q, (done, w))
            continue
        i = plannable(t)
        if i is not None:
            taken[i] = True
            if seeds is None:
                nxt += 1
            h, r, _f = J[i]
            planned_at[i] = t + h + r
            if seeds is not None and i + 1 < n and known[i + 1] is None:
                known[i + 1] = t + h + pub
            heapq.heappush(q, (t + h + r, w))
            continue
        if front >= n:
            continue  # this worker is done
        # wait until the next state change: a plan completion or a start publication, then wake
        cand = [p for p in planned_at if p is not None and p > t]
        if seeds is not None:
            cand += [k for k in known[front:front + WINDOW] if k is not None and k > t]
        nt = min(cand) if cand else None
        if nt is None:
            # nothing will change by itself: someone else must finish first; poll at next queue time
            nt = q[0][0] if q else t
            if nt <= t:
                nt = t + 1.0
        idle += nt + wake - t
        heapq.heappush(q, (nt + wake, w))
    return end - t0, idle


def main():
    res = {}
    rows = []
    for tag, scale in (("x4", False), ("heldout", True), ("dev", True)):
        nbytes, blocks = geometry(tag)
        J = jobs(blocks, heldout_scale=scale)
        cpu = sum(h + r + f for h, r, f in J) / 1e3
        ship, ship_idle = simulate(J)
        out = dict(blocks=len(blocks), large=sum(b["nsel"] >= 48 for b in blocks), cpu_ms=round(cpu, 2),
                   ideal_ms=round(cpu / WORKERS, 3), shipped_epoch_ms=round(ship / 1e3, 3),
                   shipped_idle_ms=round(ship_idle / 1e3, 3), variants={})
        for W, D in ((64 * KiB, 256 * KiB), (64 * KiB, 1024 * KiB), (128 * KiB, 512 * KiB),
                     (16 * KiB, 256 * KiB), (64 * KiB, 128 * KiB)):
            seeds = seeds_for(nbytes, blocks, W, D)
            segs = segments(nbytes, blocks, J, seeds)
            nwin = -(-nbytes // D)
            empty = nwin - len({(blocks[i]["start"] // 8) // D for i in seeds if (blocks[i]["start"] // 8) % D < W})
            v = dict(W_KiB=W // KiB, D_KiB=D // KiB, scanned_frac=round(min(1.0, W / D), 4), windows=nwin,
                     windows_without_start=empty, seeds=len(seeds),
                     blocks_per_segment_max=max(s[0] for s in segs),
                     large_per_segment_mean=round(sum(s[1] for s in segs) / len(segs), 2),
                     large_per_segment_max=max(s[1] for s in segs),
                     chain_ms_max=round(max(s[2] for s in segs), 3))
            for wake in (5.0, 20.0, 50.0):
                sp, sp_idle = simulate(J, seeds, wake=wake)
                v["epoch_ms_wake%d" % wake] = round(sp / 1e3, 3)
                v["stall_ms_wake%d" % wake] = round((sp - ship) / 1e3, 3)
            sh5, _ = simulate(J, None, wake=5.0)
            v["shipped_epoch_ms_wake5"] = round(sh5 / 1e3, 3)
            out["variants"]["W%d_D%d" % (W // KiB, D // KiB)] = v
            rows.append((tag, W // KiB, D // KiB, v))
        res[tag] = out
    (OUT / "huff2chk_sched.json").write_text(json.dumps(res, indent=1))
    for tag, o in res.items():
        print(tag, {k: v for k, v in o.items() if k != "variants"})
    print("tag  W  D  scan% windows empty seeds maxblk/seg large/seg(mean,max) chain_max_ms  "
          "stall_ms(wake5,20,50)")
    for tag, W, D, v in rows:
        print(tag, W, D, "%.1f%%" % (100 * v["scanned_frac"]), v["windows"], v["windows_without_start"],
              v["seeds"], v["blocks_per_segment_max"], (v["large_per_segment_mean"], v["large_per_segment_max"]),
              v["chain_ms_max"], (v["stall_ms_wake5"], v["stall_ms_wake20"], v["stall_ms_wake50"]))


if __name__ == "__main__":
    main()
