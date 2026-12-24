"""Rule H census (literal-streaks R1): remove thin run R (W0 <= w <= 16, not p's run) when
  (a) LF(R) lies in one thin run R- (its rows are a contiguous retained D-interval), and
  (b) R's rows share one Open code: R in one F-bucket and every psi(R) row retained (all literal, same byte),
  (c) independence: R- not removed, unless LF(R) == R- exactly (exact link: chains compose uniformly).
The kept predecessor rows LF(R_first) of each removal chain are rewired: link' = code(word) | dest(top row),
word = [L(R_1st), ..., L(R_top), F(R_top)] (uniform), dest = Open's link of the matching top row.
Run-space quantities only (runs, p); oracle sa/T used to check every rewired row's word and destination.
usage: hchains.py W0 IDS [--check]
"""
import sys, json, collections
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np
W0 = int(sys.argv[1]); arg = sys.argv[2]; check = "--check" in sys.argv
ids = B.ids() if arg == "all" else (B.split()[0] if arg == "fit" else (B.split()[1] if arg == "held" else [int(x) for x in arg.split(",")]))
LIMIT = 16

def analyse(b, W0, check):
    n, p = b.n, b.p
    st, ln, by = b.runs(); r = len(st)
    Cfull = np.concatenate(([0], np.cumsum(np.bincount(b.L, minlength=256)))).astype(np.int64)
    order = np.lexsort((st, by)); w_s = ln[order]; by_s = by[order]
    cum = np.cumsum(w_s) - w_s; g0 = np.searchsorted(by_s, by_s, side="left")
    occs = cum - cum[g0]
    occ = np.empty(r, np.int64); occ[order] = occs
    f = Cfull[by] + occ
    run_of = lambda rows: np.searchsorted(st, rows, side="right") - 1
    thin = ln <= LIMIT
    prun = int(run_of(np.array([p]))[0])
    cand = (ln >= W0) & thin & (np.arange(r) != prun)
    a = run_of(f); z = run_of(f + ln - 1)
    lf_in = (a == z) & thin[a]
    lf_exact = lf_in & (st[a] == f) & (ln[a] == ln)
    bs = np.searchsorted(Cfull, st, side="right") - 1
    be = np.searchsorted(Cfull, st + ln - 1, side="right") - 1
    onebucket = bs == be
    key_runs = by_s.astype(np.int64) * (1 << 21) + occs
    q0 = st - Cfull[bs]
    ia = np.searchsorted(key_runs, bs.astype(np.int64) * (1 << 21) + q0, side="right") - 1
    iz = np.searchsorted(key_runs, bs.astype(np.int64) * (1 << 21) + q0 + ln - 1, side="right") - 1
    thick_sorted = (~thin[order]).astype(np.int64)
    tp = np.concatenate(([0], np.cumsum(thick_sorted)))
    psi_all_thin = onebucket & ((tp[iz + 1] - tp[ia]) == 0)
    H = cand & lf_in & psi_all_thin
    # independence rule (c)
    removed = H & (~H[a] | lf_exact)
    # chains: a removed run R hangs below a (its LF side); a kept predecessor run a=R- with removed R
    # chain bottom = removed R whose R- is kept; walk upward via exact links (nxt) through removed runs
    nxt = np.full(r, -1, np.int64)
    ex = np.flatnonzero(lf_exact & removed)
    nxt[a[ex]] = ex                      # nxt[R-] = R when LF(R) == R- exactly and R removed
    bottoms = np.flatnonzero(removed & ~(removed[a] & lf_exact))   # first removed run above a kept R-
    rm_rows = int(ln[removed].sum())
    chains = len(bottoms); rewired = 0; wlen = []; words_ok = words_bad = 0; dest_ok = dest_bad = 0
    if check:
        sa = b.sa.astype(np.int64); T = b.T; psi = b.psi(); keep = b.open_retained()
        newkeep = keep.copy()
        for i in np.flatnonzero(removed): newkeep[st[i]:st[i] + ln[i]] = False
    for R1 in bottoms:
        seq = [R1]; x = R1
        while nxt[x] >= 0:
            x = nxt[x]; seq.append(x)
        top = seq[-1]
        k = int(ln[R1]); rewired += k
        word = list(by[np.array(seq)]) + [int(np.searchsorted(Cfull, st[top], side="right") - 1)]
        wlen.append(len(word))
        if check:
            for t in range(k):
                x0 = f[R1] + t                     # kept predecessor row in R-
                # its destination: psi of the matching top row
                y_top = st[top] + t
                dest = psi[y_top]
                s0, s1 = sa[x0], sa[dest]
                if s1 < s0: s1 += n
                ref = T[np.arange(s0, s1) % n]
                words_ok += int(len(ref) == len(word) and (ref == np.array(word, np.uint8)).all())
                words_bad += int(not (len(ref) == len(word) and (ref == np.array(word, np.uint8)).all()))
                # dest must be the first retained row after x0 in the new retained set
                y = psi[x0]; steps = 1
                while not newkeep[y]:
                    y = psi[y]; steps += 1
                dest_ok += int(y == dest and steps == len(word)); dest_bad += int(not (y == dest and steps == len(word)))
    wlen = np.array(wlen, np.int64)
    o = dict(id=b.id, m=int(ln[thin].sum()) + (0 if thin[prun] else 1), r=r, cand_runs=int(cand.sum()),
             H_runs=int(H.sum()), H_rows=int(ln[H].sum()), removed_runs=int(removed.sum()), rm_rows=rm_rows,
             chains=chains, rewired_rows=rewired, exact_links_removed=int(len(ex)),
             word_le16=int((wlen <= 16).sum()), word_gt16=int((wlen > 16).sum()),
             rewired_long=int(ln[bottoms][wlen > 16].sum()) if len(wlen) else 0,
             distinct_words=0, rm_rows_by_w=[int(ln[removed & (ln == w)].sum()) for w in range(1, 17)],
             wlen_hist=[int(v) for v in np.bincount(np.minimum(wlen, 64), minlength=65)] if len(wlen) else [])
    if check:
        o.update(words_ok=words_ok, words_bad=words_bad, dest_ok=dest_ok, dest_bad=dest_bad,
                 p_kept=bool(newkeep[p]), new_m=int(newkeep.sum()))
    return o

if __name__ == "__main__":
    tot = collections.Counter(); rw = np.zeros(16, np.int64); wh = np.zeros(65, np.int64)
    for i in ids:
        o = analyse(B.load(i), W0, check); print(json.dumps(o), flush=True)
        for k, v in o.items():
            if isinstance(v, (int, bool)) and not isinstance(v, bool) and k != "id": tot[k] += v
        rw += np.array(o["rm_rows_by_w"])
        if o["wlen_hist"]: wh += np.array(o["wlen_hist"])
    tot = dict(tot); tot["rm_rows_by_w"] = rw.tolist(); tot["wlen_hist"] = wh.tolist()
    print("TOTAL", json.dumps(tot))
    print("removed rows / m = %.4f ; chains = %d ; rewired = %d" % (tot["rm_rows"] / tot["m"], tot["chains"], tot["rewired_rows"]))
