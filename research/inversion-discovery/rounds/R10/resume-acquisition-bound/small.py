"""R10 resume-acquisition-bound, exhaustive small columns: exact adaptive probe complexity of the resume in model
RS-mem, against the block-sensitivity bound and the walk.

Model RS-mem (resume-acquisition-bound.md): the decoder is GIVEN, free, the text prefix T[0, t+l), the copy (s, t, l)
including its maximality (LPF(t) = l), n, the byte counts, and the rows x_u at every phrase start and literal
position u <= t plus x_s. It may probe the run table:
  rank probe  y      -> (start, end, byte, occ_byte(start)) of the maximal L run holding row y
  select probe (c,k) -> (start, end, occ_c(start)) of the maximal L run holding the k-th c of L
Completions = every primitive word T' of length n with the same prefix, byte counts, the same given rows and the same
phrase (LPF'(t) = l). The resume x_{t+l} must be determined.
  D  = exact minimax decision-tree depth (adaptive) over the completions;
  C  = certificate complexity at the true word (fewest probes whose answers fix the resume);
  bs = exact block sensitivity at the true word (most pairwise disjoint probe sets each flipping to a completion
       with another resume), so bs <= C <= D;
  walk = distinct L runs on the path x_{t+1..t+l} (select probes with a run cache: an upper bound on D).
Instances: copy phrases with t + l <= HALF (default n // 2, so the unknown future is at least half the word), words
visited in a seeded random order, at most maxinst instances.
usage: python3 small.py SIGMA N [maxinst] [HALF] > small_SIGMA_N.json
"""
from __future__ import annotations

import itertools
import json
import sys
from collections import defaultdict
from functools import lru_cache


def rotations_sa(T):
    n = len(T)
    return sorted(range(n), key=lambda i: T[i:] + T[:i])


def primitive(T):
    n = len(T)
    for d in range(1, n):
        if n % d == 0 and T[:d] * (n // d) == T:
            return False
    return True


def lpf_src(T):
    """linear LPF and an earliest-in-text source (overlap allowed)"""
    n = len(T)
    L = [0] * n
    S = [-1] * n
    for t in range(n):
        best, bs = 0, -1
        for s in range(t):
            k = 0
            while t + k < n and T[s + k] == T[t + k]:
                k += 1
            if k > best:
                best, bs = k, s
        L[t], S[t] = best, bs
    return L, S


def analyse_word(T):
    n = len(T)
    sa = rotations_sa(T)
    isa = [0] * n
    for i, a in enumerate(sa):
        isa[a] = i
    Lc = [T[(a - 1) % n] for a in sa]
    # maximal runs
    start = [0] * n
    end = [0] * n
    i = 0
    while i < n:
        j = i
        while j + 1 < n and Lc[j + 1] == Lc[i]:
            j += 1
        for k in range(i, j + 1):
            start[k], end[k] = i, j
        i = j + 1
    occ_before = []
    cnt = defaultdict(int)
    for k in range(n):
        occ_before.append(cnt[Lc[k]])
        cnt[Lc[k]] += 1
    rank_ans = [(start[y], end[y], Lc[y], occ_before[start[y]]) for y in range(n)]
    sel_ans = {}
    seen = defaultdict(int)
    for y in range(n):
        c = Lc[y]
        sel_ans[(c, seen[c])] = (start[y], end[y], occ_before[start[y]])
        seen[c] += 1
    LPF, SRC = lpf_src(T)
    # greedy parse
    phrases = []
    t = 0
    while t < n:
        if LPF[t] == 0:
            phrases.append((t, 1, -1)); t += 1
        else:
            phrases.append((t, LPF[t], SRC[t])); t += LPF[t]
    return dict(T=T, isa=isa, L=Lc, rank=rank_ans, sel=sel_ans, LPF=LPF, phrases=phrases, runs=start)


def main(sigma, n, maxinst, half):
    alpha = "abcd"[:sigma]
    words = {}
    for tup in itertools.product(alpha, repeat=n):
        T = "".join(tup)
        if len(set(T)) < 2 or not primitive(T):
            continue
        words[T] = analyse_word(T)
    by_prefix = defaultdict(list)
    for T in words:
        for m in range(1, n):
            by_prefix[T[:m]].append(T)
    probes = [("r", y) for y in range(n)]
    probes += [("s", (c, k)) for c in alpha for k in range(n)]
    res = defaultdict(lambda: dict(inst=0, D=0, C=0, bs=0, walk=0, Dmax=0, D_ge2=0, D_gt_bs=0, walk_gt_D=0, D0=0))
    ninst = 0
    import random
    order = list(words)
    random.Random(1010).shuffle(order)
    for T in order:
        w = words[T]
        known_t = []
        for (t, l, s) in w["phrases"]:
            if s >= 0 and t + l < n and t + l <= half:
                ninst += 1
                if maxinst and ninst > maxinst:
                    break
                facts_rows = [(u, w["isa"][u]) for u in known_t + [t, s]]
                comps = []
                for T2 in by_prefix[T[:t + l]]:
                    if sorted(T2) != sorted(T):
                        continue
                    w2 = words[T2]
                    if w2["LPF"][t] != l:
                        continue
                    if any(w2["isa"][u] != x for (u, x) in facts_rows):
                        continue
                    comps.append(w2)
                assert any(c["T"] == T for c in comps)
                resume = [c["isa"][t + l] for c in comps]
                ans = []
                for (kind, a) in probes:
                    if kind == "r":
                        ans.append([c["rank"][a] for c in comps])
                    else:
                        ans.append([c["sel"].get(a) for c in comps])
                me = [c["T"] for c in comps].index(T)

                @lru_cache(maxsize=None)
                def D(S):
                    vals = set(resume[i] for i in S)
                    if len(vals) <= 1:
                        return 0
                    best = 99
                    for pi in range(len(probes)):
                        groups = defaultdict(list)
                        for i in S:
                            groups[ans[pi][i]].append(i)
                        if len(groups) == 1:
                            continue
                        worst = 0
                        for g in groups.values():
                            v = D(frozenset(g))
                            if v > worst:
                                worst = v
                            if 1 + worst >= best:
                                break
                        if 1 + worst < best:
                            best = 1 + worst
                        if best == 1:
                            break
                    return best
                Dv = D(frozenset(range(len(comps))))
                # certificate complexity at the true word
                diff = [frozenset(pi for pi in range(len(probes)) if ans[pi][j] != ans[pi][me])
                        for j in range(len(comps)) if resume[j] != resume[me]]
                Cv = 0
                if diff:
                    Cv = None
                    for k in range(1, 6):
                        for Sset in itertools.combinations(range(len(probes)), k):
                            ss = set(Sset)
                            if all(ss & d for d in diff):
                                Cv = k; break
                        if Cv:
                            break
                    if Cv is None:
                        Cv = 6
                # exact block sensitivity (max packing of pairwise disjoint flip sets)
                ds = sorted(set(diff), key=len)
                best_bs = [0]

                def pack(i, used, cntp):
                    if cntp + (len(ds) - i) <= best_bs[0]:
                        return
                    if i == len(ds):
                        best_bs[0] = max(best_bs[0], cntp); return
                    if not (ds[i] & used):
                        pack(i + 1, used | ds[i], cntp + 1)
                    pack(i + 1, used, cntp)
                pack(0, frozenset(), 0)
                bsv = best_bs[0]
                walk = len(set(w["runs"][w["isa"][t + d]] for d in range(1, l + 1)))
                rr = res[l]
                rr["inst"] += 1; rr["D"] += Dv; rr["C"] += Cv; rr["bs"] += bsv; rr["walk"] += walk
                rr["Dmax"] = max(rr["Dmax"], Dv); rr["D_ge2"] += int(Dv >= 2); rr["D_gt_bs"] += int(Dv > bsv)
                rr["walk_gt_D"] += int(walk > Dv); rr["D0"] += int(Dv == 0)
                assert bsv <= Cv <= Dv or Cv == 6, (T, t, l, bsv, Cv, Dv)
            if s < 0 or True:
                known_t.append(t)
        if maxinst and ninst > maxinst:
            break
    out = dict(sigma=sigma, n=n, words=len(words), instances=sum(v["inst"] for v in res.values()),
               by_l={l: v for l, v in sorted(res.items())})
    print(json.dumps(out))


if __name__ == "__main__":
    nn = int(sys.argv[2])
    main(int(sys.argv[1]), nn, int(sys.argv[3]) if len(sys.argv) > 3 else 0,
         int(sys.argv[4]) if len(sys.argv) > 4 else nn // 2)
