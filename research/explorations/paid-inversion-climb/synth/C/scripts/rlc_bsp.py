#!/usr/bin/env python3
"""rlc_bsp.py (climb b, seed-words pick 2a): the hierarchical reading of "level-batched nested composition".

#4010's nested composition (port in rlc_census.Nested) solves nodes depth-first: a node composes with the solved
form of the node holding its image (host), looks its image up in the host's kids, and either finishes (inside a
retained kid), composes again (inside a node kid), or is cut (straddles kids). A level-synchronous (BSP) execution
batches these actions in rounds: an action runs in the first round after every node it reads is solved. This script
replays the same algorithm and records, for every action, its earliest BSP round:

  * compose action: needs the host solved;      round = max(previous action of the node, finish(host)) + 1
  * cut action (straddle):                       round = previous action + 1 (geometry and the host's kids only)
  * entry hop: needs the node solved and the parent hop done.

It reports the critical path (rounds a block), actions per round, the share of actions in rounds with fewer than
16 / 64 / 256 actions (where batching cannot amortise a round), and the trip-count distributions of the per-action
loops that #4010 found to mispredict (kid search position, kids emitted per cut, kids visited per hop).

    python3 rlc_bsp.py            # all 16 blocks; writes out/rlc_bsp.json
"""
import bisect
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rlc_census as RC  # noqa: E402
from load import blocks, load  # noqa: E402

sys.setrecursionlimit(1_000_000)


class NestedBSP(RC.Nested):
    def __init__(self, G):
        super().__init__(G)
        self.fin = {}            # node -> round at which it is solved
        self.acts = []           # (round, kind) for every action
        self.kidpos = []         # position of the kid found inside the host's kid list (search trip count)
        self.cutkids = []        # kids emitted per cut
        self.chain = []          # compositions per solved node

    def solve(self, i, level):
        nd = self.nodes[i]
        if nd[6] == 2:
            return
        assert nd[6] == 0
        nd[6] = 1
        y = nd[0] + nd[2]
        k = self.find(y)
        kf, ke = (self.sf[k], self.ends[k]) if k < self.ns else (self.n, self.n)
        w = nd[1]
        t = 0
        comps = 0
        if kf <= y and y + w <= ke:
            self.solve(k, 0)
            t = max(t, self.fin[k]) + 1
            self.acts.append((t, "compose"))
            comps += 1
            q = self.nodes[k]
            nd[2] += q[2]; nd[3] += q[3]; self.compose += 1
            at = nd[0] + nd[2]
            host = q
            while True:
                ks = self.kids[host[4]:host[5]]
                h = bisect.bisect_right([c[0] + c[1] for c in ks], at)
                self.kidpos.append(h)
                self.scan += 1
                c = ks[h]
                if at + w <= c[0] + c[1]:
                    if c[2] < 0:
                        s = len(self.kids)
                        self.kids.append((at, w, -1))
                        nd[4], nd[5], nd[6] = s, s + 1, 2
                        self.fin[i] = t
                        self.chain.append(comps)
                        return
                    self.solve(c[2], level + 1)
                    t = max(t, self.fin[c[2]]) + 1
                    self.acts.append((t, "compose"))
                    comps += 1
                    q = self.nodes[c[2]]
                    nd[2] += q[2]; nd[3] += q[3]; self.compose += 1
                    at = nd[0] + nd[2]
                    host = q
                else:
                    lst = []
                    for cc in ks[h:]:
                        if cc[0] >= at + w:
                            break
                        lst.append(cc)
                    self.cut(i, at, w, lst)
                    self.cutkids.append(len(lst))
                    self.fin[i] = t
                    self.chain.append(comps)
                    return
        lst = []
        u = y
        while u < y + w:
            kf, ke = (self.sf[k], self.ends[k]) if k < self.ns else (self.n, self.n)
            if u < kf:
                lst.append((u, kf - u, -1)); u = kf
            else:
                lst.append((u, ke - u, k)); u = ke; k += 1
        t += 1
        self.acts.append((t, "cut"))
        self.cut(i, y, w, lst)
        self.cutkids.append(len(lst))
        self.fin[i] = t
        self.chain.append(comps)

    def run(self):
        G = self.G
        J = G["J"]
        work = []
        for j in range(self.ns):
            f, e = self.sf[j], self.ends[j]
            seg = J[f:e]
            if not seg.any():
                continue
            x = np.flatnonzero(seg)
            br = np.flatnonzero(np.diff(x) != 1)
            starts = np.concatenate([[x[0]], x[br + 1]]) + f
            stops = np.concatenate([x[br], [x[-1]]]) + f + 1
            for a, z in zip(starts.tolist(), stops.tolist()):
                work.append((a, z - a, a, 0, j, 0))
        hopkids = []
        hops = 0
        while work:
            x, w, first, ln, node, tp = work.pop()
            self.solve(node, 0)
            hops += 1
            th = max(tp, self.fin[node]) + 1
            self.acts.append((th, "hop"))
            q = self.nodes[node]
            y = x + q[2]
            nk = 0
            for (ca, cw, cn) in self.kids[q[4]:q[5]]:
                lo, hi = max(ca, y), min(ca + cw, y + w)
                if lo >= hi:
                    continue
                nk += 1
                if cn >= 0:
                    work.append((lo, hi - lo, first + (lo - y), ln + q[3], cn, th))
            hopkids.append(nk)
        # solve every node (eager BSP solves all nodes, needed or not): count unsolved parts
        unsolved = sum(1 for nd in self.nodes if nd[6] != 2)
        rounds = np.array([a[0] for a in self.acts], np.int64)
        R = int(rounds.max())
        per = np.bincount(rounds, minlength=R + 1)[1:]
        small = {}
        for cap in (16, 64, 256):
            small[cap] = int(per[per < cap].sum())
        kinds = {}
        for _, kd in self.acts:
            kinds[kd] = kinds.get(kd, 0) + 1
        return dict(rounds=R, actions=int(len(rounds)), kinds=kinds,
                    act_in_small16=small[16], act_in_small64=small[64], act_in_small256=small[256],
                    rounds_lt16=int((per < 16).sum()), rounds_lt64=int((per < 64).sum()),
                    per_round_head=per[:12].tolist(), unsolved=unsolved, nodes=len(self.nodes),
                    kidpos_hist=np.bincount(np.minimum(np.array(self.kidpos, np.int64), 8)).tolist(),
                    cutkids_hist=np.bincount(np.minimum(np.array(self.cutkids, np.int64), 8)).tolist(),
                    hopkids_hist=np.bincount(np.minimum(np.array(hopkids, np.int64), 8)).tolist(),
                    chain_hist=np.bincount(np.minimum(np.array(self.chain, np.int64), 8)).tolist(),
                    hops=hops, compositions=self.compose)


def main():
    rows = []
    for b in blocks():
        B = load(b)
        G = RC.geometry(B)
        r = NestedBSP(G).run()
        r["tag"] = f"{b[0]}-b{b[1]}"; r["ns"] = G["ns"]
        rows.append(r)
        print(r["tag"], {k: v for k, v in r.items() if k not in ("tag",)}, flush=True)
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out" / "rlc_bsp.json").write_text(json.dumps(rows, indent=1) + "\n")
    for tag in ("x1", "dev"):
        sel = [r for r in rows if r["tag"].startswith(tag)]
        A = sum(r["actions"] for r in sel)
        print("TOTAL", tag, "rounds/block", [r["rounds"] for r in sel], "actions", A,
              "share in rounds <16", round(sum(r["act_in_small16"] for r in sel) / A, 3),
              "<64", round(sum(r["act_in_small64"] for r in sel) / A, 3),
              "<256", round(sum(r["act_in_small256"] for r in sel) / A, 3),
              "rounds<16", sum(r["rounds_lt16"] for r in sel), "of", sum(r["rounds"] for r in sel))
        for key in ("kidpos_hist", "cutkids_hist", "hopkids_hist", "chain_hist"):
            h = np.zeros(9, np.int64)
            for r in sel:
                v = np.array(r[key]); h[:len(v)] += v
            print("  ", key, h.tolist(), "share", np.round(h / h.sum(), 3).tolist())


if __name__ == "__main__":
    main()
