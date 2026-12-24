"""Exact counts for the chase/Huffman co-schedule (b-seed-sys-chase-huff-coschedule.md).

Build-free: numpy on the shared captures and research/cost-map/results/block-costs.tsv.

1. The shipped 12-lane chase's segment schedule on each capture block, replayed exactly as
   run_out_u16_const_bits::<BITS, 12> does it (out_tail_tour.rs:1606-1713): N = 96 anchors at
   ranks (root + i*m/96) % m, lanes 0..11 start on segments 0..11, a lane whose segment ends
   inside a quantum idles to the quantum end and then takes the next unstarted anchor, QUANTUM = 32.
   Output: executed lane-steps / m (waste), quanta, and the live-lane profile (drain).
2. Pairing on the 233 x1 Open blocks: what a co-schedule can hide if the chase of block i hosts the
   Huffman decode of block j, under perfect overlap inside each pair (saving_i <= min(Tc_i, Th_j)).

Usage: python3 cosched_counts.py   (writes out/cosched_counts.json)
"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

N_ANCH, LANES, QUANTUM = 96, 12, 32


def segment_lengths(B):
    thin = np.asarray(B.thin)
    S = np.asarray(B.S).astype(np.int64)
    m = len(S)
    rank = np.cumsum(thin) - 1                     # rank of a thin row = its index in row order
    r_of_S = rank[S]                               # ranks in tour order
    tourpos = np.empty(m, dtype=np.int64)
    tourpos[r_of_S] = np.arange(m)
    root = int(r_of_S[0])
    at = [(root + i * m // N_ANCH) % m for i in range(N_ANCH)]
    tp = np.array([tourpos[a] for a in at])
    order = np.argsort(tp)
    nxt = np.empty(N_ANCH, dtype=np.int64)
    srt = tp[order]
    gaps = np.diff(np.concatenate([srt, [srt[0] + m]]))
    nxt[order] = gaps
    return m, nxt                                   # nxt[i] = length of the segment from anchor i


def schedule(m, seglen):
    """Exact lane schedule: returns quanta, live-lane count per quantum, useful steps per quantum."""
    rem = [int(seglen[i]) for i in range(LANES)]
    owner = list(range(LANES))
    nxt = LANES
    live_hist, useful_hist = [], []
    complete = 0
    while complete < N_ANCH:
        live = sum(1 for k in range(LANES) if owner[k] is not None)
        useful = 0
        for k in range(LANES):
            if owner[k] is None:
                continue
            take = min(rem[k], QUANTUM)
            useful += take
            rem[k] -= take
            if rem[k] == 0:
                complete += 1
                if nxt < N_ANCH:
                    owner[k] = nxt
                    rem[k] = int(seglen[nxt])
                    nxt += 1
                else:
                    owner[k] = None
        live_hist.append(live)
        useful_hist.append(useful)
    assert sum(useful_hist) == m
    return np.array(live_hist), np.array(useful_hist)


def chase_part():
    rows = []
    for b in blocks():
        B = load(b)
        m, seg = segment_lengths(B)
        live, useful = schedule(m, seg)
        q = len(live)
        exec_steps = q * QUANTUM * LANES
        full = useful == QUANTUM * LANES
        # drain: quanta after the last anchor was handed out = quanta with any idle lane at the end
        first_idle = int(np.argmax(live < LANES)) if (live < LANES).any() else q
        drain_q = q - first_idle
        rows.append(dict(block=f"{b[0]}-b{b[1]}", m=m, quanta=q, exec_over_m=exec_steps / m,
                         full_quanta=int(full.sum()), drain_quanta=drain_q,
                         drain_share_of_quanta=drain_q / q,
                         drain_useful_share=float(useful[first_idle:].sum()) / m,
                         drain_mean_live=float(useful[first_idle:].sum()) / (QUANTUM * max(drain_q, 1)),
                         syms=int(len(B.syms))))
    return rows


def pairing():
    tsv = INV.parents[2] / "research/cost-map/results/block-costs.tsv"
    lines = tsv.read_text().splitlines()
    hdr = lines[0].split("\t")
    ix = {k: i for i, k in enumerate(hdr)}
    blk = [l.split("\t") for l in lines[1:]]
    opn = [r for r in blk if r[ix["is_open"]] == "1"]
    m = np.array([int(r[ix["m"]]) for r in opn], dtype=float)
    s = np.array([int(r[ix["huff_syms"]]) for r in opn], dtype=float)
    # chase time per block: lane-steps W = m * (1 + L(H_L-1)/N + Q N/(2m)) (chase-lane-drain model,
    # matched to the captures above); total corrected chase 29.2 ms x1 (map/prices.md section e).
    HL = sum(1.0 / k for k in range(1, LANES + 1))
    W = m * (1 + LANES * (HL - 1) / N_ANCH) + QUANTUM * N_ANCH / 2
    out = {}
    for label, TC in (("corrected_29.2", 29.2), ("stale_42.644", 42.644)):
        Tc = TC * W / W.sum()
        Th = 35.604 * s / s.sum()                    # huffman_scan only (magic scan excluded)
        nxt_open = np.roll(Th, -1)                   # partner = next Open block in stream order
        adj = np.minimum(Tc, nxt_open).sum()
        rng = np.random.default_rng(1)
        rand = np.mean([np.minimum(Tc, Th[rng.permutation(len(Th))]).sum() for _ in range(2000)])
        out[label] = dict(sum_Tc=float(Tc.sum()), sum_Th=float(Th.sum()),
                          perfect_pairing=float(min(Tc.sum(), Th.sum())),
                          adjacent_open=float(adj), random_pairs=float(rand),
                          share_of_blocks_Tc_gt_Th_next=float((Tc > nxt_open).mean()))
    # tiny blocks between Open blocks in the stream
    seq = "".join("O" if r[ix["is_open"]] == "1" else "t" for r in blk)
    out["stream_open_followed_by_tiny"] = sum(1 for i in range(len(seq) - 1)
                                              if seq[i] == "O" and seq[i + 1] == "t") / seq.count("O")
    out["n_open"], out["n_tiny"] = seq.count("O"), seq.count("t")
    return out


if __name__ == "__main__":
    ch = chase_part()
    pr = pairing()
    res = dict(chase=ch, pairing=pr)
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out/cosched_counts.json").write_text(json.dumps(res, indent=1))
    print(f"{'block':10} {'m':>7} {'quanta':>6} {'exec/m':>7} {'drainQ%':>8} {'drainUse%':>9} {'drainLive':>9} {'syms':>7}")
    for r in ch:
        print(f"{r['block']:10} {r['m']:7d} {r['quanta']:6d} {r['exec_over_m']:7.3f} "
              f"{100*r['drain_share_of_quanta']:8.1f} {100*r['drain_useful_share']:9.1f} "
              f"{r['drain_mean_live']:9.2f} {r['syms']:7d}")
    for tag in ("x1", "dev"):
        sel = [r for r in ch if r["block"].startswith(tag)]
        mm = sum(r["m"] for r in sel)
        ex = sum(r["exec_over_m"] * r["m"] for r in sel) / mm
        dq = sum(r["drain_quanta"] for r in sel) / sum(r["quanta"] for r in sel)
        print(f"pooled {tag}: exec/m {ex:.3f}, drain share of quanta {dq:.3f}, "
              f"syms/m {sum(r['syms'] for r in sel)/mm:.3f}")
    print(json.dumps(pr, indent=1))
