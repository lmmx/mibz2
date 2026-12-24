#!/usr/bin/env python3
"""cps_push_sim.py: source-pushed jump links (b-seed-sys-copy-phrase-spell, climb C/b).

A bundle copy pushed by its source. While a lane walks strand a, it probes the link of the row a + delta
(the same 64 B line of links for |delta| small) and tests the twin relation
    links[a + delta] == links[a] + delta      (same code, successor displaced by delta).
A maximal run of k >= 2 consecutive successes from a_j0 means the strand b = a + delta repeats the k codes
of a_j0 .. a_j0+k-1 and arrives at a_j0+k + delta. At the run's end the source lane overwrites the single
link of b_j0 with a jump (COPY_c << bits | a_j0+k + delta), and appends (tape position of a_j0, k) to a copy
table. A lane that later reads links[b_j0] emits COPY_c and continues at the resume row: the k - 1 interior
rows of b are never loaded. No rank log, no scatter, no visited bits: the source knows its own tape position,
and the target's read of the jump is the read it was going to make anyway.

The simulation replays the shipped twelve-lane, 96-anchor chase order (out_tail_tour.rs:967-1055 and
run_out_u16_const_bits :1606-1719: anchors at (root + i*m/96) % m in row space, sentinel self-loops at anchors,
QUANTUM = 32 steps a lane, lanes interleaved step by step, a finished lane takes the next unstarted anchor
at the quantum boundary), with the jumps live in the links. It checks exactness by expanding every COPY code
into its source codes and comparing each segment's code sequence with the original tour. Code identity is
approximated by word identity (production inline codes are per band, so the production test is at most as
permissive: an upper bound on twins; literal and LONG codes are shared or deduplicated).

Usage (from /home/user/mibz2): python3 research/explorations/paid-inversion-climb/synth/C/scripts/cps_push_sim.py
Prints per block and pooled (x1, dev) counts for variants:
  P1   delta = +1 only (one probe, one run tracker a lane)
  P2   delta = +1 and -1 (two probes, two trackers)
  PL   any delta inside the 16-link line of a (one SIMD line compare; one tracker per delta)
"""
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[3] / "captures"))
from load import blocks, load  # noqa: E402

N_ANCH, LANES, QUANTUM = 96, 12, 32


def block_links(B):
    thin = np.asarray(B.thin)
    rr = np.cumsum(thin) - 1
    S = np.asarray(B.S).astype(np.int64)
    m = len(S)
    tour = rr[S].astype(np.int64)
    succ = np.empty(m, np.int64)
    succ[tour] = np.roll(tour, -1)
    text = bytes(np.asarray(B.text))
    n = len(text)
    off = np.asarray(B.off).astype(np.int64)
    wlen = np.asarray(B.wlen).astype(np.int64)
    ids = {}
    code = np.empty(m, np.int64)
    for i in range(m):
        o, ln = int(off[i]), int(wlen[i])
        w = text[o:o + ln] if o + ln <= n else text[o:] + text[:o + ln - n]
        code[tour[i]] = ids.setdefault(w, len(ids))
    return m, tour, succ, code, wlen, tour[0]


def simulate(m, tour, succ, code, wl_by_row, root, deltas_of):
    """deltas_of(x) -> iterable of delta to probe at row x. Returns stats and checks exactness."""
    code_l = code.tolist()
    succ_l = succ.tolist()
    at = [(root + i * m // N_ANCH) % m for i in range(N_ANCH)]
    anchor_id = {a: i for i, a in enumerate(at)}
    jump = {}            # row -> (k, resume, src_rows tuple)
    visited = bytearray(m)
    consumed = bytearray(m)   # visited or skipped
    owner = list(range(LANES))
    nxt = LANES
    cur = [at[k] for k in range(LANES)]
    first = [True] * LANES
    seg_codes = defaultdict(list)    # segment -> emitted items: int code, or ('C', k, src_codes)
    runs = [dict() for _ in range(LANES)]   # lane -> {delta: [b0, k, src_rows list]}
    st = dict(visits=0, probes=0, pushes=0, push_dead=0, push_over=0, taken=0, skipped=0,
              taken_k=0, run_k_hist=defaultdict(int))
    complete = 0
    done = [False] * LANES

    def close(lane, delta, x):
        b0, k, src = runs[lane].pop(delta)
        if k < 2:
            return
        st["pushes"] += 1
        st["run_k_hist"][min(k, 64)] += 1
        if consumed[b0]:
            st["push_dead"] += 1
            return
        if b0 in jump:
            st["push_over"] += 1
            if jump[b0][0] >= k:
                return
        jump[b0] = (k, x + delta, tuple(src))

    while complete < N_ANCH:
        for step in range(QUANTUM):
            for lane in range(LANES):
                part = owner[lane]
                if part is None or done[lane]:
                    continue
                x = cur[lane]
                if not first[lane] and x in anchor_id:
                    # sentinel: segment ends; close open runs with resume x + delta
                    for d in list(runs[lane]):
                        close(lane, d, x)
                    done[lane] = True
                    continue
                first[lane] = False
                visited[x] = 1
                consumed[x] = 1
                st["visits"] += 1
                if x in jump:
                    k, resume, src = jump[x]
                    seg_codes[part].append(("C", k, src))
                    st["taken"] += 1
                    st["skipped"] += k - 1
                    st["taken_k"] += k
                    # the interior rows of the target path are never loaded
                    for r in src[1:]:
                        pass
                    for d in list(runs[lane]):
                        close(lane, d, x)
                    cur[lane] = resume
                    continue
                seg_codes[part].append(code_l[x])
                cx, sx = code_l[x], succ_l[x]
                live = set()
                for d in deltas_of(x):
                    y = x + d
                    st["probes"] += 1
                    if y < 0 or y >= m or y in anchor_id or y in jump or x in anchor_id:
                        continue
                    if code_l[y] == cx and succ_l[y] == sx + d:
                        live.add(d)
                for d in list(runs[lane]):
                    if d not in live:
                        close(lane, d, x)
                for d in live:
                    r = runs[lane].get(d)
                    if r is None:
                        runs[lane][d] = [x + d, 1, [x]]
                    else:
                        r[1] += 1
                        r[2].append(x)
                cur[lane] = sx
        for lane in range(LANES):
            if owner[lane] is None:
                continue
            if done[lane]:
                complete += 1
                done[lane] = False
                first[lane] = True
                if nxt < N_ANCH:
                    owner[lane] = nxt
                    cur[lane] = at[nxt]
                    nxt += 1
                else:
                    owner[lane] = None
    # mark skipped rows (interior of taken jumps' target paths) for the accounting check
    # exactness: expand every segment and compare with the original tour between anchors
    pos_in_tour = np.empty(m, np.int64)
    pos_in_tour[tour] = np.arange(m)
    tour_codes = code[tour].tolist()
    ok = True
    total = 0
    for part in range(N_ANCH):
        exp = []
        for it in seg_codes[part]:
            if isinstance(it, tuple):
                exp.extend(code_l[r] for r in it[2])
            else:
                exp.append(it)
        a = at[part]
        b = at[(part + 1) % N_ANCH]
        # the original segment: tour from a up to the next anchor hit in tour order
        p0 = int(pos_in_tour[a])
        orig = []
        p = p0
        while True:
            orig.append(tour_codes[p])
            p = (p + 1) % m
            if int(tour[p]) in anchor_id:
                break
        total += len(orig)
        if exp != orig:
            ok = False
    st["exact"] = ok and total == m
    st["m"] = m
    st["run_k_hist"] = dict(st["run_k_hist"])
    return st


VARIANTS = {
    "P1": lambda x: (1,),
    "P2": lambda x: (1, -1),
    "PL": lambda x: [d for d in range(-15, 16) if d and ((x + d) >> 4) == (x >> 4)],
}


def main():
    pooled = {tag: {v: defaultdict(int) for v in VARIANTS} for tag in ("x1", "dev")}
    for b in blocks():
        B = load(b)
        m, tour, succ, code, wlen, root = block_links(B)
        line = [f"{b[0]}-b{b[1]} m={m}"]
        for v, fn in VARIANTS.items():
            st = simulate(m, tour, succ, code, wlen, int(root), fn)
            for k in ("visits", "probes", "pushes", "push_dead", "push_over", "taken", "skipped", "taken_k", "m"):
                pooled[b[0]][v][k] += st[k]
            pooled[b[0]][v]["exact_blocks"] += int(st["exact"])
            pooled[b[0]][v]["blocks"] += 1
            line.append(f"{v}: skip {st['skipped'] / m:.4f} taken {st['taken']} pushes {st['pushes']} "
                        f"dead {st['push_dead']} exact {st['exact']}")
        print(" | ".join(line), flush=True)
    for tag in ("x1", "dev"):
        for v in VARIANTS:
            p = pooled[tag][v]
            m = p["m"]
            print(f"POOLED {tag} {v}: m {m} visits {p['visits']} skipped {p['skipped']} ({p['skipped'] / m:.4f} of m) "
                  f"taken {p['taken']} ({p['taken'] / m:.5f}/m, mean k {p['taken_k'] / max(1, p['taken']):.2f}) "
                  f"pushes {p['pushes']} ({p['pushes'] / m:.5f}/m) dead {p['push_dead']} over {p['push_over']} "
                  f"probes {p['probes']} ({p['probes'] / m:.2f}/m) exact {p['exact_blocks']}/{p['blocks']}")


if __name__ == "__main__":
    main()
