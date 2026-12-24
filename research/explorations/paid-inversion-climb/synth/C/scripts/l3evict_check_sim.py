#!/usr/bin/env python3
"""Checker's sensitivity runs of the inventor's shared-L3 occupancy model (synth/C/scripts/l3evict_sim.py).

MODEL, not measurement (evidence class UNKNOWN). The cache, the policies, the hash, the scale (1/8) and the per-block
sizes are the inventor's, imported unchanged (`l3evict_sim.Cache`). This driver re-implements the inventor's
`run` with four switches the inventor's script fixes:

  workers   decoding workers (inventor: 10). The bundle's 8-thread in-situ cell measured MORE induced traffic
            per block (1,698 KB read) than the 10-thread cell (1,282): a free out-of-sample check.
  lag       blocks between a worker's Plan of a block and the Finish of that block's tape (inventor: 1, so each
            worker always holds one or two tapes and about 10-20 are live). The decoder's pool finishes the front
            block first, by any worker; the VM replay of research/composition-probes/epoch-edge-scratch-ownership
            (README section 3) counts 4.5-4.9 programs live on average at ten workers. lag 0 finishes each block
            right after its own Plan (about 0-10 live), the short-lived end of that range.
  out       'fresh' (inventor: a new zero-filled line a byte position) or 'reused' (each worker spells every block
            into one fixed 900 KB buffer, as a lent/stream-style recycled destination does). L194 compares the
            shipped direct route with the lent route; shared-cache-residual (PREDICTIONS.md round 1) found in its
            own model that "a reused 900 KB buffer brings in as many new lines as a fresh one".
  evict     the inventor's EvictOutput arm (flush each finished tile after its CRC, the rest at block end).

It also reports the mean number of live tapes (planned, not yet finished) over the measured interval.

Usage (repository root):
  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/l3evict_check_sim.py
Writes scripts/out/l3evict_check_sim.json (about 3 minutes; seeds fixed as the inventor's, so deterministic).
"""
import json
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import l3evict_sim as S  # noqa: E402  (the inventor's model: Cache, sizes, scale; imported, not modified)

MEAS_R = {10: 1282.2, 8: 1698.0}       # induced read KB/block, in-situ 10 and 8 threads (l3evict_check.py section 4)


def run2(policy, W_B, evict, workers=10, lag=1, out="fresh", seed=1, consume=False):
    S.Cache.kinds = {1: "scratch", 2: "tape", 3: "input", 4: "output", 5: "output"}
    c = S.Cache(policy, seed)
    rng = random.Random(seed + 7)
    wl = max(1, W_B // S.LINE // S.SCALE)
    tl = max(1, S.T_B // S.LINE // S.SCALE)
    il = max(1, S.I_B // S.LINE // S.SCALE)
    ol = max(1, S.O_B // S.LINE // S.SCALE)
    scratch = [[(1 << 40) | (k << 28) | j for j in range(wl)] for k in range(workers)]
    pool_free = list(range(workers * 3))
    buf_of = {}
    next_in = [0]
    next_out = [0]
    live = [0]

    def plan_ops(blk, k):
        b = pool_free.pop() if pool_free else len(buf_of) + 1000
        buf_of[blk] = b
        ops = []
        for _ in range(il):
            ops.append(((3 << 40) | next_in[0], "input", False, False, False))
            next_in[0] += 1
        for a in scratch[k]:
            ops.append((a, "scratch", True, False, False))
        for j in range(tl):
            ops.append(((2 << 40) | (b << 24) | j, "tape", True, False, False))
        ops.append((0, "planned", False, False, "planned"))
        return ops

    def finish_ops(blk, k):
        b = buf_of.pop(blk)
        ops = [((2 << 40) | (b << 24) | j, "tape", False, False, False) for j in range(tl)]
        if out == "fresh":
            base = next_out[0]
            next_out[0] += ol
            addr = lambda j: (4 << 40) | (base + j)
            zero = True
        else:                                      # one recycled 900 KB destination buffer per worker
            addr = lambda j: (5 << 40) | (k << 28) | j
            zero = False
        flushed = 0
        for j in range(ol):
            ops.append((addr(j), "output", True, zero, False))
            if evict and (j + 1) % S.TILE_LINES == 0:
                for q in range(flushed, j):
                    ops.append((addr(q), "output", False, False, True))
                flushed = j
        if evict:
            for q in range(flushed, ol):
                ops.append((addr(q), "output", False, False, True))
        if consume:                                # a lent/stream consumer reads the finished block once
            for j in range(ol):
                ops.append((addr(j), "output", False, False, False))
        ops.append((b, "free", False, False, "free"))
        ops.append((0, "fin", False, False, "fin"))
        return ops

    total = S.WARM + S.MEAS
    queues = []
    for k in range(workers):
        q = []
        for s_ in range(total):
            q.append(("plan", s_ * workers + k, k))
            if lag == 0:
                q.append(("finish", s_ * workers + k, k))
            elif s_ >= lag:
                q.append(("finish", (s_ - lag) * workers + k, k))
        queues.append(q)
    cur = [[] for _ in range(workers)]
    qi = [0] * workers
    started = [rng.randrange(0, 4000) for _ in range(workers)]
    snap = None
    measure_from = S.WARM * workers
    done_plans = 0
    fin_after = [0]
    live_sum = live_n = 0
    active = set(range(workers))
    while active:
        for k in list(active):
            if started[k] > 0:
                started[k] -= S.CHUNK
                continue
            nleft = S.CHUNK
            while nleft > 0:
                if not cur[k]:
                    if qi[k] >= len(queues[k]):
                        active.discard(k)
                        break
                    kind, blk, kk = queues[k][qi[k]]
                    qi[k] += 1
                    if kind == "plan":
                        cur[k] = plan_ops(blk, kk)
                        done_plans += 1
                        if done_plans == measure_from and snap is None:
                            snap = (c.reads, c.writes, {x: list(v) for x, v in c.by.items()})
                    else:
                        cur[k] = finish_ops(blk, kk)
                    cur[k].reverse()
                a, kind_, write, zero, fl = cur[k].pop()
                if fl == "free":
                    pool_free.append(a)
                    live[0] -= 1
                    continue
                if fl == "planned":
                    live[0] += 1
                    continue
                if fl == "fin":
                    if snap is not None:
                        fin_after[0] += 1
                    continue
                if fl:
                    c.flush(a)
                else:
                    c.access(a, kind_, write, zero_fill=zero)
                nleft -= 1
        if snap is not None:
            live_sum += live[0]
            live_n += 1
    r0, w0, by0 = snap
    blocks = (total * workers - measure_from + fin_after[0]) / 2
    per = S.SCALE * S.LINE / 1e3 / blocks
    kinds = {}
    for x, v in c.by.items():
        v0 = by0.get(x, [0, 0])
        kinds[x] = [round((v[0] - v0[0]) * per, 1), round((v[1] - v0[1]) * per, 1)]
    out_wb = kinds.get("output", [0, 0])
    return dict(policy=policy, W_KB=W_B / 1e3, evict=evict, workers=workers, lag=lag, out=out,
                induced_read_KB_block=round((c.reads - r0) * per - kinds.get("input", [0, 0])[0]
                                            - (out_wb[0] if out == "reused" else 0), 1),
                induced_write_KB_block=round((c.writes - w0) * per - out_wb[1], 1),
                by_kind_KB_block=kinds, live_tapes_mean=round(live_sum / max(1, live_n), 2))


def interp_W(rows, target):
    rows = sorted(rows, key=lambda r: r[0])
    for (x0, y0, e0), (x1, y1, e1) in zip(rows, rows[1:]):
        if (y0 - target) * (y1 - target) <= 0 and y0 != y1:
            t = (target - y0) / (y1 - y0)
            return round(x0 + t * (x1 - x0)), [round(a + t * (b - a), 1) for a, b in zip(e0, e1)]
    return None, None


def main():
    res = []

    def go(*a, **k):
        r = run2(*a, **k)
        res.append(r)
        print(json.dumps({x: r[x] for x in ("policy", "W_KB", "evict", "workers", "lag", "out",
                                             "induced_read_KB_block", "induced_write_KB_block", "live_tapes_mean")}),
              "kinds", json.dumps(r["by_kind_KB_block"]), flush=True)
        return r

    # (a) reproduce the inventor's rows (QLRU-A, W 1000 KB: 1,126.7 / 999.3 shipped, 147.0 / 135.2 evict)
    a0 = go("QLRU-A", 1_000_000, False)
    a1 = go("QLRU-A", 1_000_000, True)
    # (b) 8 workers at the inventor's calibrated W
    b = [go("QLRU-A", 1_081_000, False, workers=8), go("QLRU-A", 1_081_000, True, workers=8),
         go("LRU", 998_000, False, workers=8)]
    # (c) lag 0 (tapes finished right after their Plan): recalibrate W, read the evict arm there
    grid = []
    for W in (1_000_000, 1_200_000, 1_400_000, 1_600_000):
        s = go("QLRU-A", W, False, lag=0)
        e = go("QLRU-A", W, True, lag=0)
        grid.append((W / 1e3, s["induced_read_KB_block"], [s["induced_read_KB_block"], s["induced_write_KB_block"],
                                                          e["induced_read_KB_block"], e["induced_write_KB_block"]]))
    Wc, vals = interp_W(grid, MEAS_R[10])
    lag0 = dict(calibrated_W_KB=Wc, shipped_RW=vals[:2] if vals else None, evict_RW=vals[2:] if vals else None,
                removed_fraction=round(1 - (vals[2] + vals[3]) / (vals[0] + vals[1]), 3) if vals else None)
    print("lag 0 calibration", json.dumps(lag0), flush=True)
    # (d) a recycled destination (lent/stream-style) at the inventor's calibrated W
    d = [go("QLRU-A", 1_081_000, False, out="reused"), go("LRU", 998_000, False, out="reused"),
         go("QLRU-A", 1_081_000, False, out="reused", consume=True),
         go("QLRU-A", 1_081_000, False, workers=8, out="reused", consume=True)]
    # (e) on the inventor's own QLRU-A grid: if only a share f of the measured induced traffic is
    #     capacity-caused, where does W calibrate and how much of the MEASURED induced does the flush remove?
    inv = json.load(open(os.path.join(HERE, "out", "l3evict_sim-qlru.json")))["results"]
    qa = [(r["W_KB"], r["shipped"]["induced_read_KB_block"],
           [r["shipped"]["induced_read_KB_block"], r["shipped"]["induced_write_KB_block"],
            r["evict"]["induced_read_KB_block"], r["evict"]["induced_write_KB_block"]]) for r in inv
          if r["policy"] == "QLRU-A"]
    meas_rw = 1282.2 + 1155.8
    share = {}
    for f in (1.0, 0.75, 0.5, 0.25):
        Wf, v = interp_W(qa, f * MEAS_R[10])
        if v:
            removed = (v[0] + v[1]) - (v[2] + v[3])
            share[str(f)] = dict(W_KB=Wf, removed_KB_block=round(removed, 1),
                                 removed_share_of_measured_induced=round(removed / meas_rw, 3))
    print("capacity share sensitivity (inventor's QLRU-A grid)", json.dumps(share), flush=True)
    outp = dict(runs=res, lag0_calibration=lag0, capacity_share=share,
                measured_induced_read_KB_block=MEAS_R,
                reproduce_inventor=dict(shipped=[a0["induced_read_KB_block"], a0["induced_write_KB_block"]],
                                        evict=[a1["induced_read_KB_block"], a1["induced_write_KB_block"]],
                                        inventor=[[1126.7, 999.3], [147.0, 135.2]]))
    os.makedirs(os.path.join(HERE, "out"), exist_ok=True)
    with open(os.path.join(HERE, "out", "l3evict_check_sim.json"), "w") as f:
        json.dump(outp, f, indent=1)


if __name__ == "__main__":
    main()
