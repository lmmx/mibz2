"""Partial pair-quotient refinement: split only a fraction f of the nodes at their exception boundaries
(the rest keep the pairing ignored, i.e. Open's node). Exact for every f (same map + word hashes);
reports steps / Open steps. Also the best of per-node single splits on a sample (does any one split help?)."""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R7/pair-quotient-induction")
import pq  # noqa: E402

B = pq.B


def run(i, fracs=(0.0, 0.01, 0.05, 0.1, 0.25, 0.5, 0.75, 1.0), single=300, seed=7):
    b = B.load(i)
    st, ln, by = b.runs()
    width, kind, byte, top, bot, m, thin_base, ntopdom = pq.build_arena(b.n, b.p, st, ln, by)
    N = len(width)
    o = pq.replay(width, kind, top, bot, b.n, want_trace=False)
    open_steps = o[0]["steps"]
    pos_open = set(pq.POS)
    pc = pq.pair_census(top, bot, width, "heur")
    rng = np.random.default_rng(seed)
    # nodes that the full refinement actually splits
    nw, nk, na, nt, nb, pr, er = pq.refine(top, bot, width, kind, pc)
    split_nodes = sorted(set(u for u in range(1, N) if sum(1 for a in na if a == u) > 1))
    res = dict(id=i, open_steps=open_steps, nodes=N - 1, split_candidates=len(split_nodes), frac={})
    order = rng.permutation(len(split_nodes))
    for f in fracs:
        chosen = set(split_nodes[j] for j in order[: int(round(f * len(split_nodes)))])
        pcf = dict(pc)
        pcf["ivs"] = {u: (pc["ivs"].get(u, []) if u in chosen else [(0, -1)]) for u in range(1, N)}
        # unchosen node: no split -> represent the whole node as one run
        nw2, nk2, na2, nt2, nb2, _, _ = refine_sel(top, bot, width, kind, pc, chosen)
        r = pq.replay(nw2, kind, nt2, nb2, b.n, atoms=na2, want_trace=False)
        sup = pos_open <= set(pq.POS)
        res["frac"][str(f)] = dict(superset=sup, nodes=len(nw2) - 1, steps=r[0]["steps"], ratio=round(r[0]["steps"] / open_steps, 4))
    # single splits: does any single node's split reduce Open's steps?
    best = None
    worse = same = better = nsup = 0
    sample = [split_nodes[j] for j in order[:single]]
    for u in sample:
        nw2, nk2, na2, nt2, nb2, _, _ = refine_sel(top, bot, width, kind, pc, {u})
        r = pq.replay(nw2, kind, nt2, nb2, b.n, atoms=na2, want_trace=False)
        d = r[0]["steps"] - open_steps
        nsup += pos_open <= set(pq.POS)
        better += d < 0; same += d == 0; worse += d > 0
        best = d if best is None else min(best, d)
    res["single_split"] = dict(sample=len(sample), better=int(better), same=int(same), worse=int(worse),
                               best_delta=best, positions_superset=int(nsup))
    return res


def refine_sel(top, bot, width, kind, pc, chosen):
    """refine only the chosen nodes; others become a single run (no split)."""
    N = len(width)
    pcx = dict(pc)
    ivs = {}
    for u in range(1, N):
        if u in chosen:
            if u in pc["ivs"]:
                ivs[u] = pc["ivs"][u]
    pcx["ivs"] = ivs
    nw, nk, na, nt, nb, pr, er = pq.refine(top, bot, width, kind, pcx)
    # un-split the unchosen nodes: refine() splits every node with phi/P structure into runs; rebuild
    sub = {}
    nw2, nk2, na2 = [0], [0], [0]
    k = 1
    # map from new ids to original atom, in order
    groups = {}
    for v in range(1, len(nw)):
        groups.setdefault(na[v], []).append(v)
    for u in range(1, N):
        if u in chosen:
            ids = []
            for v in groups[u]:
                nw2.append(nw[v]); nk2.append(nk[v]); na2.append(u); ids.append(len(nw2) - 1)
            sub[u] = ids
        else:
            nw2.append(width[u]); nk2.append(kind[u]); na2.append(u); sub[u] = [len(nw2) - 1]
    nt2 = [v for u in top for v in sub[u]]
    nb2 = [v for u in bot for v in sub[u]]
    return nw2, nk2, na2, nt2, nb2, None, None


if __name__ == "__main__":
    for i in map(int, sys.argv[1:]):
        print(json.dumps(run(i)), flush=True)
