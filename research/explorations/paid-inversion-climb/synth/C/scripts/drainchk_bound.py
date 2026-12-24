"""Independent check of chase-drain-huff-fill, part 2: how long the terminal drain can be, and therefore the
most ANY drain filler can save (PRICED from exact counts and atlas latencies; the ideal-overlap bound is
model-free).

A co-schedule that places a partner only inside the drain ends no earlier than the longer of (drain, partner
placed), so its saving is at most min(T_drain, T_partner placed) <= T_drain of the shipped kernel. This script
measures T_drain three ways on every capture block:
  (q) proportional: drain quanta / quanta x the chase (a drain quantum has a subset of the lanes of a full
      quantum on the same links, so it is not longer in expectation; this is the generous upper estimate);
  (c) critical path: per quantum, the longest lane's 32 dependent loads at fixed L1/L2/L3 latencies, from an
      independent stack-distance LRU (32 KiB / 256 KiB fully associative, 64 B lines, 4 B links; a lane that
      has ended spins on its anchor's own link line). This is a lower bound on each quantum's time;
  (m) the inventor's window model share (read from out/cosched_drain_*.json), for comparison.
It also cross-checks the inventor's cache levels (out/cosched_levels_*.npz) and saves the checker's own levels
as out/drainchk_levels_<blk>.npz (same program order) for drainchk_model.py.

    python3 drainchk_bound.py        # writes out/drainchk_bound.json (about 1-2 min)
"""
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
sys.path.insert(0, str(HERE))
from load import blocks, load  # noqa: E402
from drainchk_replay import N, L, Q, bits_for  # noqa: E402

CHASE_X1_MS = 29.2          # corrected chase price, map/prices.md:120-124 (derived, not measured)
GHZ = 4.881
LAT = {"model61": (5, 14, 61), "mid90": (5, 14, 90), "atlas10T": (5, 19, 104)}


def program_order(B):
    """Executed lane-hops in shipped program order (quantum, step, lane 0..11): the link index each hop loads
    and whether the hop is useful. Exact shipped schedule (anchor hand-out in epilogue lane order)."""
    thin = np.asarray(B.thin)
    S = np.asarray(B.S).astype(np.int64)
    m = len(S)
    rank = np.cumsum(thin) - 1
    r = rank[S]
    succ = np.empty(m, dtype=np.int64)
    succ[r] = np.roll(r, -1)
    root = int(r[0])
    at = [(root + i * m // N) % m for i in range(N)]
    is_anchor = np.zeros(m, dtype=bool)
    is_anchor[at] = True
    cur = [at[k] for k in range(L)]           # row (rank) whose entry the lane holds
    owner = list(range(L))
    nxt, complete = L, 0
    idx, live, qstart = [], [], []
    while complete < N:
        qstart.append(len(idx))
        ended = [owner[k] == N for k in range(L)]
        stopped = [False] * L
        for _step in range(Q):
            for k in range(L):
                if ended[k] or stopped[k]:
                    idx.append(cur[k])         # sentinel self-loop on the anchor's own entry
                    live.append(0)
                    continue
                nx = int(succ[cur[k]])
                idx.append(nx)                 # the hop loads the next row's entry
                live.append(1)
                cur[k] = nx
                if is_anchor[nx]:
                    stopped[k] = True          # reached the next anchor: its sentinel (code stop)
        for k in range(L):
            if owner[k] != N and stopped[k]:
                complete += 1
                if nxt < N:
                    owner[k] = nxt
                    cur[k] = at[nxt]
                    nxt += 1
                else:
                    owner[k] = N
    return np.array(idx, dtype=np.int64), np.array(live, dtype=np.int8), np.array(qstart), m


def lru_levels(lines, c1=512, c2=4096):
    """Exact LRU stack distances by a Fenwick tree over time; level 1/2/3 for each access."""
    n = len(lines)
    tree = np.zeros(n + 1, dtype=np.int64)
    t_list = tree.tolist()

    def add(i, v):
        i += 1
        while i <= n:
            t_list[i] += v
            i += i & -i

    def pref(i):          # sum of [0, i)
        s = 0
        while i > 0:
            s += t_list[i]
            i -= i & -i
        return s

    last = {}
    out = np.empty(n, dtype=np.int8)
    for t, x in enumerate(lines.tolist()):
        p = last.get(x)
        if p is None:
            out[t] = 3
        else:
            d = pref(t) - pref(p + 1)
            out[t] = 1 if d < c1 else (2 if d < c2 else 3)
            add(p, -1)
        add(t, 1)
        last[x] = t
    return out


def critical(levels, qstart, nhops, lat):
    l1, l2, l3 = lat
    cost = np.where(levels == 1, l1, np.where(levels == 2, l2, l3)).astype(np.int64)
    q = len(qstart)
    per_q = cost[:q * Q * L].reshape(q, Q, L).sum(axis=1)       # per quantum, per lane
    return per_q.max(axis=1)


def main():
    out = dict(rows=[], latencies=LAT)
    for b in blocks():
        B = load(b)
        name = f"{b[0]}-b{b[1]}"
        idx, live, qstart, m = program_order(B)
        lines = idx // 16
        lv = lru_levels(lines)
        np.savez_compressed(HERE / f"out/drainchk_levels_{name}.npz", levels=lv, live=live)
        q = len(qstart)
        qlive = live.reshape(q, Q, L).max(axis=1).sum(axis=1)
        drain = qlive < L
        useful = int(live.sum())
        u = live.astype(bool)
        row = dict(block=name, m=m, quanta=q, drain_quanta=int(drain.sum()), useful=useful,
                   l1=float((lv[u] == 1).mean()), l2=float((lv[u] == 2).mean()), l3=float((lv[u] == 3).mean()))
        inv = HERE / f"out/cosched_levels_{name}.npz"
        if inv.exists():
            iv = np.load(inv)
            row["inventor_live_equal"] = bool(np.array_equal(iv["live"], live))
            row["inventor_levels_agree"] = float((iv["levels"][u] == lv[u]).mean())
        for key, lat in LAT.items():
            cp = critical(lv, qstart, len(lv), lat)
            row[f"cp_drain_{key}"] = int(cp[drain].sum())
            row[f"cp_full_{key}"] = int(cp[~drain].sum())
            row[f"cp_drain_share_{key}"] = float(cp[drain].sum() / cp.sum())
        dj = HERE / f"out/cosched_drain_{name}.json"
        if dj.exists():
            d = json.loads(dj.read_text())
            row["model_chase_cycles"] = d["shipped"]["cycles"]
            row["model_drain_cycles"] = d["shipped"]["drain_cycles"]
            row["model_drain_share"] = d["shipped"]["drain_share"]
            row["model_cycles_per_useful"] = d["shipped"]["cycles"] / useful
            # critical path at 61 against the model's own drain time (how tight the lower bound is)
            row["cp61_over_model_drain"] = row["cp_drain_model61"] / d["shipped"]["drain_cycles"]
        out["rows"].append(row)
        print(json.dumps({k: (round(v, 4) if isinstance(v, float) else v) for k, v in row.items()}), flush=True)
    for tag in ("x1", "dev"):
        sel = [r for r in out["rows"] if r["block"].startswith(tag)]
        qs = sum(r["drain_quanta"] for r in sel) / sum(r["quanta"] for r in sel)
        pooled = dict(drain_share_of_quanta=qs, l3=sum(r["l3"] * r["useful"] for r in sel) / sum(r["useful"] for r in sel))
        for key in LAT:
            pooled[f"cp_drain_share_{key}"] = (sum(r[f"cp_drain_{key}"] for r in sel)
                                               / sum(r[f"cp_drain_{key}"] + r[f"cp_full_{key}"] for r in sel))
        # T_drain if the full quanta keep their calibrated time and the drain runs at its critical path
        # (the case the window model cannot represent: a core that decouples full quanta better than the model,
        # with the drain stuck at k-lane MLP), x1 pooled:
        out[f"pooled_{tag}"] = pooled
        print(tag, json.dumps({k: round(v, 4) for k, v in pooled.items()}), flush=True)
    # ideal-overlap ceilings for any drain filler, x1 ms (chase 29.2 corrected; 42.644 stale for reference)
    px = out["pooled_x1"]
    b325 = [r for r in out["rows"] if r["block"] == "x1-b325"][0]
    out["ideal_overlap_ceiling_x1_ms"] = dict(
        quanta_proportional=px["drain_share_of_quanta"] * CHASE_X1_MS,
        model_share_b325_scaled=b325["model_drain_share"] * px["drain_share_of_quanta"]
        / (b325["drain_quanta"] / b325["quanta"]) * CHASE_X1_MS,
        critical_path_share_atlas10T=px["cp_drain_share_atlas10T"] * CHASE_X1_MS,
        quanta_proportional_stale_42644=px["drain_share_of_quanta"] * 42.644,
        bar=10.58)
    print(json.dumps(out["ideal_overlap_ceiling_x1_ms"]), flush=True)
    (HERE / "out/drainchk_bound.json").write_text(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
