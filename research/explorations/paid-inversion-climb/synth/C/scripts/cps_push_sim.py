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


def simulate(m, tour, succ, code, wlen, root, deltas_of, n_anch=N_ANCH, lanes=LANES, kmin=2):
    """deltas_of(x) -> iterable of delta to probe at row x. Returns stats and checks exactness."""
    N_ANCH, LANES = n_anch, lanes
    code_l = code.tolist()
    succ_l = succ.tolist()
    wl_row = np.empty(m, np.int64)
    wl_row[tour] = wlen
    wl_row = wl_row.tolist()
    tpos = np.empty(m, np.int64)
    tpos[tour] = np.arange(m)
    tpos = tpos.tolist()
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
              taken_k=0, violations=0, src_before=0, src_before_k=0, copied_bytes=0,
              copied_bytes_before=0, run_k_hist=defaultdict(int))
    complete = 0
    done = [False] * LANES
    skipped_rows = []

    def close(lane, delta, x):
        b0, k, src = runs[lane].pop(delta)
        if k < kmin:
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
        jump[b0] = (k, x + delta, tuple(src), delta)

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
                    k, resume, src, dj = jump[x]
                    seg_codes[part].append(("C", k, src))
                    st["taken"] += 1
                    st["skipped"] += k - 1
                    st["taken_k"] += k
                    cb = sum(wl_row[r] for r in src)
                    st["copied_bytes"] += cb
                    # text order: does the source run start before the target in the block's output?
                    # (tour positions are cyclic from the walk start; the output starts at the walk start)
                    if tpos[src[0]] < tpos[x]:
                        st["src_before"] += 1
                        st["src_before_k"] += k
                        st["copied_bytes_before"] += cb
                    # the interior rows of the target path are never loaded
                    for r in src[1:]:
                        if consumed[r + dj]:
                            st["violations"] += 1
                        consumed[r + dj] = 1
                        skipped_rows.append(r + dj)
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
    st["exact"] = ok and total == m and st["violations"] == 0
    st["m"] = m
    st["run_k_hist"] = dict(st["run_k_hist"])
    st["skipped_rows"] = skipped_rows
    st["at"] = at
    return st


VARIANTS = {
    "P1": lambda x: (1,),
    "P2": lambda x: (1, -1),
    "PL": lambda x: [d for d in range(-15, 16) if d and ((x + d) >> 4) == (x >> 4)],
    "PA": lambda x: [d for d in range(-16, 17) if d],
    "P1L": lambda x: (1,) if (x & 15) != 15 else (),
    "P2L": lambda x: tuple(d for d in (1, -1) if ((x + d) >> 4) == (x >> 4)),
}
ORDERS = {"12lane": (N_ANCH, LANES), "text": (1, 1)}
KEYS = ("visits", "probes", "pushes", "push_dead", "push_over", "taken", "skipped", "taken_k", "m",
        "violations", "src_before", "src_before_k", "copied_bytes", "copied_bytes_before")


def main():
    only = sys.argv[1:]  # optional variant names / order names to restrict the run
    pooled = {(tag, o, v): defaultdict(int) for tag in ("x1", "dev") for o in ORDERS for v in VARIANTS}
    nbytes = {"x1": 0, "dev": 0}
    for b in blocks():
        B = load(b)
        m, tour, succ, code, wlen, root = block_links(B)
        nbytes[b[0]] += int(B.n)
        line = [f"{b[0]}-b{b[1]} m={m}"]
        for o, (na, ln) in ORDERS.items():
            for v, fn in VARIANTS.items():
                if only and (v not in only and o not in only):
                    continue
                st = simulate(m, tour, succ, code, wlen, int(root), fn, na, ln)
                p = pooled[(b[0], o, v)]
                for k in KEYS:
                    p[k] += st[k]
                p["exact_blocks"] += int(st["exact"])
                p["blocks"] += 1
                line.append(f"{o}/{v}: skip {st['skipped'] / m:.4f} taken {st['taken']} pushes {st['pushes']} "
                            f"dead {st['push_dead']} exact {st['exact']}")
        print(" | ".join(line), flush=True)
    for (tag, o, v), p in pooled.items():
        if not p["blocks"]:
            continue
        m = p["m"]
        t = max(1, p["taken"])
        print(f"POOLED {tag} {o} {v}: m {m} visits {p['visits']} skipped {p['skipped']} ({p['skipped'] / m:.4f} of m) "
              f"taken {p['taken']} ({p['taken'] / m:.5f}/m, mean k {p['taken_k'] / t:.2f}; copied visits "
              f"{p['taken_k'] / m:.4f}/m; bytes {p['copied_bytes'] / nbytes[tag]:.4f} of n) "
              f"src-before {p['src_before'] / t:.3f} (visits {p['src_before_k'] / m:.4f}/m, bytes "
              f"{p['copied_bytes_before'] / nbytes[tag]:.4f}) pushes {p['pushes']} ({p['pushes'] / m:.5f}/m) "
              f"dead {p['push_dead']} over {p['push_over']} probes {p['probes'] / m:.2f}/m "
              f"viol {p['violations']} exact {p['exact_blocks']}/{p['blocks']}")


if __name__ == "__main__":
    main()
