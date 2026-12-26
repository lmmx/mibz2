"""E0 census for the SPI run-graph / forward-DFS constructor (angle spi-forest-kernel, W2).

Input used to BUILD: the L runs (start, length, byte) and the primary row p only.  T is read only to CHECK.
X = {x : L[x] = sep} u {p}.

Objects (all exact, see ../spi-forest-kernel.md s2):
  F-piece of run k  = F-rows [LFst_k, LFst_k + len_k), F byte = byte_k; psi maps it onto L-run k (rows [st_k, ...)).
  run graph G       = common refinement of the L-run partition and the F-piece partition of [0, n): one edge per
                      nonempty (L-run k) cap (F-piece k'), k -> k', listed per k in row order.  Built by ONE merge of
                      the row-order run list against the byte-major (F-order) run list.
  single run        = L-run k with out-degree 1 (its rows lie inside one F-piece).
  forward DFS       = depth-first walk of the prefix trie of the words; a trie node owns a row-sorted cell list;
                      a cell (k, a, w, o) is rows [a, a + w) inside L-run k with origin X-rank o.  Processing a node
                      cuts each cell by k's out-edges (run-id-direct: no rank->run search), translates, and groups
                      the children by byte (bytes are non-decreasing across the concatenation because F is sorted).
  chain step        = a node with ONE cell in a single run k whose target is neither a separator run nor p's run:
                      its child is again a one-cell node (compressible by a jump table).

usage: python3 census.py SSET SEP ID [ID ...]      (prints one JSON line per block; SEP is a character, e.g. ,)
"""
from __future__ import annotations

import json
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B  # noqa: E402


def lf_starts(L, st, ln, by):
    """LFst_k = C[byte_k] + total length of earlier runs of the same byte (one sequential pass with a 256-table)."""
    cnt = np.bincount(L, minlength=256).astype(np.int64)
    C = np.concatenate(([0], np.cumsum(cnt)))[:256]
    out = np.empty(len(st), np.int64)
    # vectorised form of the per-byte running counter
    order = np.lexsort((np.arange(len(st)), by))
    lens_sorted = ln[order]
    cs = np.cumsum(lens_sorted) - lens_sorted
    first = np.searchsorted(by[order], np.arange(256))
    base = np.zeros(256, np.int64)
    ok = first < len(st)
    base[by[order][first[ok]]] = cs[first[ok]]
    out[order] = C[by[order]] + cs - base[by[order]]
    return out


def census(b, sep, check=True):
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
    st = st.astype(np.int64); ln = ln.astype(np.int64); by = by.astype(np.int64)
    r = len(st)
    lfst = lf_starts(L, st, ln, by)
    oq = np.argsort(lfst, kind="stable")            # F-order = byte-major, row order inside a byte
    q_st = lfst[oq]
    assert q_st[0] == 0 and np.all(q_st[1:] == q_st[:-1] + ln[oq][:-1]) and q_st[-1] + ln[oq][-1] == n
    # run graph by merge (here vectorised with searchsorted; the kernel does a sequential merge)
    J0 = np.searchsorted(q_st, st, side="right") - 1
    J1 = np.searchsorted(q_st, st + ln - 1, side="right") - 1
    deg = J1 - J0 + 1
    edges = int(deg.sum())
    kp = int(np.searchsorted(st, p, side="right") - 1)
    p_extra = int(by[kp]) != sep
    sep_run = by == sep
    xb = np.cumsum(np.where(sep_run, ln, 0)) - np.where(sep_run, ln, 0)
    V = int(np.where(sep_run, ln, 0).sum()) + (1 if p_extra else 0)

    def xrank(row, k):                               # row is a separator row inside separator run k
        return int(xb[k] + (row - st[k])) + (1 if (p_extra and row > p) else 0)

    _xr_p = int(np.count_nonzero(L[:p] == sep))      # X-rank of p when p is an extra X row
    # python lists for speed
    st_l, ln_l, by_l = st.tolist(), ln.tolist(), by.tolist()
    J0_l, J1_l = J0.tolist(), J1.tolist()
    q_st_l = q_st.tolist(); q_ln_l = ln[oq].tolist(); q_k_l = oq.tolist()
    deg_l = deg.tolist()

    # root cells
    cells0 = []
    for k in np.flatnonzero(sep_run).tolist():
        cells0.append((k, st_l[k], ln_l[k], int(xb[k]) + (1 if (p_extra and st_l[k] > p) else 0)))
    if p_extra:
        cells0.append((kp, p, 1, _xr_p))
    cells0.sort(key=lambda c: c[1])
    # trie: parent, byte, depth
    t_par, t_byte, t_dep = [-1], [0], [0]
    final = []                                       # (dom, img, w, node)
    term_nodes = set()
    cnt = dict(events=0, chain_steps=0, chain_runs=0, split_cells=0, multi_cells=0, scanned_edges=0,
               wasted_edges=0, nodes_multi_cell=0, cells_in_multi_nodes=0, single_cell_nodes=0, max_stack_cells=0,
               single_run_cell_steps=0, multi_run_cell_steps=0, p_splits=0,
               deg_hist=[0] * 6, bsearch_steps=0, simd8_loads=0, emitted_children_multi=0)
    chain_run_set = set()
    # stack of (node_id, cells, in_chain_flag)
    stack = [(0, cells0, False)]
    stack_cells = len(cells0)
    while stack:
        u, cells, inchain = stack.pop()
        stack_cells -= len(cells)
        du = t_dep[u]
        # chain step detection (one cell, single run, non-terminal target, target not kp)
        if len(cells) == 1:
            cnt["single_cell_nodes"] += 1
        else:
            cnt["nodes_multi_cell"] += 1
            cnt["cells_in_multi_nodes"] += len(cells)
        children = []                                # (byte, k2, a2, w, o)
        for (k, a, w, o) in cells:
            j = J0_l[k]
            jend = J1_l[k]
            dk = deg_l[k]
            if dk == 1:
                cnt["single_run_cell_steps"] += 1
            else:
                cnt["multi_run_cell_steps"] += 1
                cnt["deg_hist"][0 if dk == 2 else 1 if dk <= 4 else 2 if dk <= 8 else 3 if dk <= 16 else 4 if dk <= 64 else 5] += 1
                cnt["bsearch_steps"] += (dk - 1).bit_length()
                cnt["simd8_loads"] += (dk + 7) // 8
            # scan k's out-edges from the first; skip edges ending at or before a
            e_hi = a + w
            while True:
                qs = q_st_l[j]; qe = qs + q_ln_l[j]
                cnt["scanned_edges"] += 1
                if qe <= a:
                    cnt["wasted_edges"] += 1
                    j += 1
                    continue
                lo = a if a > qs else qs
                hi = e_hi if e_hi < qe else qe
                k2 = q_k_l[j]
                a2 = st_l[k2] + (lo - qs)
                children.append((by_l[k2], k2, a2, hi - lo, o + (lo - a)))
                if qe >= e_hi or j == jend:
                    break
                j += 1
        nch = len(children)
        if len(cells) == 1 and nch == 1 and deg_l[cells[0][0]] == 1:
            c0 = children[0]
            if c0[0] != sep and not (p_extra and c0[1] == kp):
                cnt["chain_steps"] += 1
                chain_run_set.add(cells[0][0])
                if not inchain:
                    cnt["chain_runs"] += 1
                isch = True
            else:
                isch = False
        else:
            isch = False
            cnt["split_cells"] += nch
        # p split on landing
        if p_extra:
            ch2 = []
            for c in children:
                byte, k2, a2, w2, o2 = c
                if k2 == kp and a2 <= p < a2 + w2:
                    cnt["p_splits"] += 1
                    if a2 < p:
                        ch2.append((byte, k2, a2, p - a2, o2))
                    ch2.append((byte, k2, p, 1, o2 + (p - a2), "P"))
                    if p + 1 < a2 + w2:
                        ch2.append((byte, k2, p + 1, a2 + w2 - p - 1, o2 + (p - a2) + 1))
                else:
                    ch2.append(c)
            children = ch2
        cnt["events"] += len(children)
        # group by byte -> child nodes (push in reverse so the smallest byte is processed first)
        groups = []
        i = 0
        while i < len(children):
            bb = children[i][0]
            jx = i
            while jx < len(children) and children[jx][0] == bb:
                jx += 1
            groups.append((bb, children[i:jx]))
            i = jx
        for bb, g in reversed(groups):
            v = len(t_par)
            t_par.append(u); t_byte.append(bb); t_dep.append(du + 1)
            cont = []
            for c in g:
                if len(c) == 6:                       # the p cell: word ends at p
                    final.append((c[4], _xr_p, 1, v)); term_nodes.add(v)
                elif bb == sep:
                    final.append((c[4], xrank(c[2], c[1]), c[3], v)); term_nodes.add(v)
                else:
                    cont.append((c[1], c[2], c[3], c[4]))
            if cont:
                stack.append((v, cont, isch))
                stack_cells += len(cont)
        if stack_cells > cnt["max_stack_cells"]:
            cnt["max_stack_cells"] = stack_cells
    cnt.update(r=r, n=n, V=V, edges=edges, single_runs=int((deg == 1).sum()), deg_ge3=int((deg >= 3).sum()),
               trie_nodes=len(t_par) - 1, words=len(term_nodes),
               Lambda=int(sum(t_dep[v] for v in term_nodes)), final_cells=len(final),
               chain_distinct_runs=len(chain_run_set), sep_runs=int(sep_run.sum()), p_extra=bool(p_extra))
    # merged pieces (adjacent final cells with continuing domain, continuing image, same word)
    fin = sorted(final)
    dom = np.array([f[0] for f in fin]); w = np.array([f[2] for f in fin])
    assert dom[0] == 0 and np.all(dom[1:] == dom[:-1] + w[:-1]) and dom[-1] + w[-1] == V, "domain must tile X"
    img = np.array([f[1] for f in fin]); fw = np.array([f[3] for f in fin])
    mer = np.ones(len(fin), bool)
    mer[1:] = ~((fw[1:] == fw[:-1]) & (img[1:] == img[:-1] + w[:-1]))
    cnt["pieces"] = int(mer.sum())
    if check:
        nxt = np.empty(V, np.int64); wid = np.empty(V, np.int64)
        for d, i_, ww, f in fin:
            nxt[d:d + ww] = np.arange(i_, i_ + ww); wid[d:d + ww] = f
        memo = {}

        def word(f):
            if f in memo:
                return memo[f]
            out = []
            g = f
            while g > 0:
                out.append(t_byte[g]); g = t_par[g]
            wb = bytes(out[::-1]); memo[f] = wb
            return wb
        parts = []
        x = _xr_p if p_extra else int(xb[kp] + (p - st[kp]))
        x0 = x
        for _ in range(V):
            parts.append(word(int(wid[x]))); x = int(nxt[x])
        cnt["exact"] = bool(x == x0 and b"".join(parts) == b.T.tobytes())
    return cnt


if __name__ == "__main__":
    sset, sepc = sys.argv[1], sys.argv[2]
    sep = ord(sepc)
    for i in map(int, sys.argv[3:]):
        if sset == "x1":
            assert i < 117, "inventor: TRAIN only"
        else:
            assert i % 50 == 0, "inventor: DEV only"
        b = B.load(i, sset)
        c = census(b, sep)
        c.update(id=i, sset=sset, sep=sepc)
        print(json.dumps(c), flush=True)
