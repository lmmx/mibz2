#!/usr/bin/env python3
"""Is the PHRASE-level dependency graph of lex-parse / Phi-BMS acyclic? (P -> Q iff P's source range overlaps
phrase Q). If it were, a topological order would decode each phrase once. Reports the share of phrases and
bytes inside non-trivial strongly connected components (Tarjan, iterative). ANALYSIS ONLY.
Usage: python3 bms_dag.py ID ... -> out/bms_dag.jsonl"""
import json, os, sys
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/map/census-text')
import blocks as B  # noqa: E402
import ct  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))


def scc_sizes(nv, adj_ptr, adj):
    index = [-1] * nv; low = [0] * nv; onst = [False] * nv; st = []; comp = [-1] * nv
    idx = 0; nc = 0
    for root in range(nv):
        if index[root] != -1:
            continue
        work = [(root, adj_ptr[root])]
        index[root] = low[root] = idx; idx += 1; st.append(root); onst[root] = True
        while work:
            v, i = work[-1]
            if i < adj_ptr[v + 1]:
                work[-1] = (v, i + 1)
                w = adj[i]
                if index[w] == -1:
                    index[w] = low[w] = idx; idx += 1; st.append(w); onst[w] = True
                    work.append((w, adj_ptr[w]))
                elif onst[w]:
                    low[v] = min(low[v], index[w])
            else:
                work.pop()
                if work:
                    u = work[-1][0]
                    low[u] = min(low[u], low[v])
                if low[v] == index[v]:
                    while True:
                        w = st.pop(); onst[w] = False; comp[w] = nc
                        if w == v:
                            break
                    nc += 1
    return np.array(comp)


def graph(st, ln, q, n):
    """edges P -> Q for every phrase Q overlapping P's (cyclic) source range; self-overlap edges dropped"""
    srcs, dsts = [], []
    for P in np.flatnonzero(q >= 0).tolist():
        a, l = int(q[P]), int(ln[P])
        segs = [(a, min(a + l, n))] + ([(0, a + l - n)] if a + l > n else [])
        for x, y in segs:
            q0 = int(np.searchsorted(st, x, 'right') - 1)
            q1 = int(np.searchsorted(st, y - 1, 'right') - 1)
            for Q in range(q0, q1 + 1):
                if Q != P:
                    srcs.append(P); dsts.append(Q)
    srcs, dsts = np.array(srcs, np.int64), np.array(dsts, np.int64)
    o = np.argsort(srcs, kind='stable')
    srcs, dsts = srcs[o], dsts[o]
    ptr = np.searchsorted(srcs, np.arange(len(st) + 1))
    return ptr.tolist(), dsts.tolist(), len(dsts)


with open(os.path.join(HERE, 'out', 'bms_dag.jsonl'), 'a') as f:
    for a in sys.argv[1:]:
        b = B.load(int(a)); n = b.n; isa = b.isa(); sa64 = b.sa.astype(np.int64)
        lst, lln = ct.lex_parse(b.sa, b.lcp, isa)
        lrow = isa[lst]
        lq = np.where((lrow == 0) | (b.lcp[lrow] == 0), -1, sa64[np.maximum(lrow - 1, 0)])
        rst, _, _ = b.runs()
        pst = np.unique(np.append(sa64[rst], 0)); pln = np.diff(np.append(pst, n))
        prow = isa[pst]; pq = np.where(prow > 0, sa64[np.maximum(prow - 1, 0)], -1)
        out = dict(id=int(a))
        for name, (st, ln, q) in (('lex', (lst, lln, lq)), ('phi', (pst, pln, pq))):
            ptr, adj, ne = graph(st, ln, q, n)
            comp = scc_sizes(len(st), ptr, adj)
            sz = np.bincount(comp)
            big = sz[comp] > 1
            out[name] = dict(phrases=int(len(st)), edges=int(ne), sccs_nontrivial=int((sz > 1).sum()), largest_scc=int(sz.max()),
                             phrases_in_cycles=int(big.sum()), bytes_in_cycles=int(ln[big].sum()))
        f.write(json.dumps(out) + '\n'); f.flush()
        print(out, flush=True)
