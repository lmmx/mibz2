#!/usr/bin/env python3
"""R9 gap-tag-free-composition: word structure of a tag-free (cylinder) construction. ANALYSIS ONLY.

A tag-free construction composes strip-word pieces and never cuts a piece at an I-gap or R-block boundary; each
band is the restriction of a piece whose word is the band's strip word. Per block:
  W        distinct strip words of the bands (oracle cells; lf as analysis oracle), split by length
  dSS      distinct strip bigrams over W (= the CLB-check d_SS; checked)
  pre/suf  distinct prefixes / suffixes of length >= 2 of W words (prefix-trie / suffix-trie SLPs over W)
  nu       maximum matching between W words (length >= 2) and the bigrams they contain (Hopcroft-Karp)
  LB_match = |W2| + dSS - nu : lower bound on cats of any SLP (no free factors) having every W word as a node
             (every W word is a node created by one cat that owns one of its bigrams; owned bigrams of distinct
             nodes chosen from W words form a matching; every other bigram needs a further cat)
  W_bands  bands per strip word (how many I-gap/R-block tags one composed word serves)
Usage: words.py ID ...
"""
import json
import sys
from collections import defaultdict, deque

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402


def hopcroft_karp(adj, nl, nr):
    INF = 1 << 30
    matchL = [-1] * nl
    matchR = [-1] * nr
    dist = [0] * nl

    def bfs():
        q = deque()
        found = False
        for u in range(nl):
            if matchL[u] == -1:
                dist[u] = 0; q.append(u)
            else:
                dist[u] = INF
        while q:
            u = q.popleft()
            for v in adj[u]:
                w = matchR[v]
                if w == -1:
                    found = True
                elif dist[w] == INF:
                    dist[w] = dist[u] + 1; q.append(w)
        return found

    def dfs(u):
        stack = [(u, iter(adj[u]))]
        path = []
        while stack:
            uu, it = stack[-1]
            advanced = False
            for v in it:
                w = matchR[v]
                if w == -1:
                    # augment along the stack
                    path = [(s[0]) for s in stack]
                    vv = v
                    for node in reversed(path):
                        nxtv = matchL[node]
                        matchL[node] = vv; matchR[vv] = node
                        vv = nxtv
                    return True
                if dist[w] == dist[uu] + 1:
                    stack.append((w, iter(adj[w])))
                    advanced = True
                    break
            if not advanced:
                dist[uu] = INF
                stack.pop()
        return False

    res = 0
    while bfs():
        for u in range(nl):
            if matchL[u] == -1 and dfs(u):
                res += 1
    return res


def repair_slp(seqs):
    """Batched RePair over a set of words that must each end as one node. Each round picks, in decreasing
    non-overlapping count (>= 2), a set of pairs with pairwise disjoint symbols and replaces their occurrences
    left to right. Cats = rules + residual joins (distinct residual prefixes of length >= 2, a prefix trie)."""
    nxt_sym = 1 + max((max(s) for s in seqs if s), default=0)
    rules = 0
    rounds = 0
    while True:
        cnt = defaultdict(int)
        for s in seqs:
            prev = None
            for a, c in zip(s[:-1], s[1:]):
                key = (a, c)
                if a == c and prev == key:      # non-overlapping count for runs of one symbol
                    prev = None
                    continue
                cnt[key] += 1
                prev = key
        cand = sorted((v, k) for k, v in cnt.items() if v >= 2)
        if not cand:
            break
        rounds += 1
        used = set()
        chosen = {}
        for v, (a, c) in reversed(cand):
            if a in used or c in used:
                continue
            used.add(a); used.add(c)
            chosen[(a, c)] = None
        made = set()
        for idx, s in enumerate(seqs):
            out = []
            j = 0
            L = len(s)
            while j < L:
                if j + 1 < L and (s[j], s[j + 1]) in chosen:
                    key = (s[j], s[j + 1])
                    if chosen[key] is None:
                        chosen[key] = nxt_sym; nxt_sym += 1
                    out.append(chosen[key]); made.add(key)
                    j += 2
                else:
                    out.append(s[j]); j += 1
            seqs[idx] = out
        rules += len(made)
    resid = set()
    for s in seqs:
        for j in range(2, len(s) + 1):
            resid.add(tuple(s[:j]))
    return rules, len(resid), rounds


def analyse(i):
    b = B.load(i)
    n = b.n
    R = b.open_retained()
    psi = b.psi(); lf = b.lf()
    st, ln, by = b.runs()
    runidx = np.repeat(np.arange(len(st), dtype=np.int64), ln)
    thick = ~R
    cb = np.zeros(n, bool); cb[0] = True
    cb[1:] = (R[1:] != R[:-1]) | (thick[1:] & thick[:-1] & (runidx[1:] != runidx[:-1]))
    comp = (np.cumsum(cb) - 1).tolist()
    inJ = R[psi]
    J = np.flatnonzero(inJ)
    thl = thick.tolist(); lfl = lf.tolist()
    # cells: maximal runs of consecutive J positions with the same (word, translation); one chain per cell start
    words = []
    prev_key = None
    cell_words = []
    Jl = J.tolist()
    # compute chain per J position lazily only at potential cell starts: need key per position -> vectorised hash
    cur = J.copy(); h = np.zeros(len(J), np.uint64); L_ = np.zeros(len(J), np.int64)
    act = thick[cur]
    comp_np = np.asarray(comp, dtype=np.uint64)
    while act.any():
        idx = np.flatnonzero(act)
        h[idx] = h[idx] * np.uint64(1000003) + comp_np[cur[idx]] + np.uint64(1)
        L_[idx] += 1
        cur[idx] = lf[cur[idx]]
        act[idx] = thick[cur[idx]]
    t = cur - J
    same = np.zeros(len(J), bool)
    same[1:] = (J[1:] == J[:-1] + 1) & (h[1:] == h[:-1]) & (L_[1:] == L_[:-1]) & (t[1:] == t[:-1])
    starts = np.flatnonzero(~same)
    W = {}
    bands_per_word = defaultdict(int)
    for s in starts.tolist():
        y = Jl[s]
        seq = []
        while thl[y]:
            seq.append(comp[y]); y = lfl[y]
        seq = tuple(seq)
        bands_per_word[seq] += 1
    Wl = [w for w in bands_per_word if len(w) >= 2]
    W1 = sum(1 for w in bands_per_word if len(w) == 1)
    W0 = sum(1 for w in bands_per_word if len(w) == 0)
    big = {}
    adj = []
    pre = set(); suf = set()
    for w in Wl:
        row = []
        for a, c in zip(w[:-1], w[1:]):
            k = big.setdefault((a, c), len(big))
            row.append(k)
        adj.append(sorted(set(row)))
        for j in range(2, len(w) + 1):
            pre.add(w[:j]); suf.add(w[-j:])
    nu = hopcroft_karp(adj, len(Wl), len(big))
    # unitig SLP (upper bound on SLP(W), given W): compact the bigram graph G at vertices with in/out-degree != 1
    # and at word starts/ends; each unitig costs len-1 cats; compacted words are joined by a prefix trie
    indeg = defaultdict(int); outdeg = defaultdict(int)
    for (a, c) in big:
        outdeg[a] += 1; indeg[c] += 1
    wstart = set(); wend = set()
    for w in bands_per_word:
        if len(w) >= 1:
            wstart.add(w[0]); wend.add(w[-1])
    def brk_after(v):      # a unitig ends after v
        return outdeg[v] != 1 or v in wend
    def brk_before(v):     # a unitig starts at v
        return indeg[v] != 1 or v in wstart
    unitig_edges = set()   # internal edges kept inside unitigs
    for (a, c) in big:
        if not brk_after(a) and not brk_before(c):
            unitig_edges.add((a, c))
    cw_pre = set(); cbig = set(); csuf = set()
    nunit_words = []
    for w in Wl:
        seq = []
        cur = [w[0]]
        for a, c in zip(w[:-1], w[1:]):
            if (a, c) in unitig_edges:
                cur.append(c)
            else:
                seq.append(tuple(cur)); cur = [c]
        seq.append(tuple(cur))
        nunit_words.append(len(seq))
        for j in range(2, len(seq) + 1):
            cw_pre.add(tuple(seq[:j])); csuf.add(tuple(seq[-j:]))
        for u1, u2 in zip(seq[:-1], seq[1:]):
            cbig.add((u1, u2))
    unitig_cost = len(unitig_edges)          # sum over unitigs of (len - 1)
    rp_rules, rp_resid, rp_rounds = repair_slp([list(w) for w in Wl])
    cs = np.array(nunit_words) if nunit_words else np.zeros(1)
    lens = np.array([len(w) for w in Wl]) if Wl else np.zeros(1)
    bpw = np.array(list(bands_per_word.values()))
    nonlit = [v for w, v in bands_per_word.items() if len(w) >= 1]
    return dict(id=i, cells=int(len(starts)), W_total=len(bands_per_word), W0=W0, W1=W1, W2=len(Wl),
                dSS_words=len(big), prefixes_ge2=len(pre), suffixes_ge2=len(suf), nu=nu,
                LB_match=len(Wl) + len(big) - nu,
                W2_len_mean=round(float(lens.mean()), 2), W2_len_max=int(lens.max()),
                cells_per_nonlit_word=round(float(np.mean(nonlit)), 3) if nonlit else 0,
                cells_nonlit=int(sum(nonlit)),
                unitig_internal_edges=unitig_cost, compacted_bigrams=len(cbig),
                compacted_prefixes_ge2=len(cw_pre), compacted_suffixes_ge2=len(csuf),
                UB_unitig_prefix=unitig_cost + len(cw_pre), UB_unitig_suffix=unitig_cost + len(csuf),
                LB_check=unitig_cost + len(cbig),
                repair_rules=rp_rules, repair_residual_cats=rp_resid, UB_repair=rp_rules + rp_resid,
                repair_rounds=rp_rounds,
                unitigs_per_word_mean=round(float(cs.mean()), 2), unitigs_per_word_max=int(cs.max()))


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(analyse(int(a))), flush=True)
