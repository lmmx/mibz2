"""Exact-width tower census (literal-streaks R1). Analysis on captures; sa/T used ONLY as oracle checks.

Mechanism quantities computed from runs + primary only (charged):
  runs (s, w, c); LF start f = C[c] + occ_c(s) (pass-1 per-byte counter);
  exact(R) <=> the L-run starting at row f has width exactly w  (LF(R) = R' exactly, same width);
  prv[i] = j iff LF(R_i) = R_j exactly (text order: R_j then R_i); nxt = inverse.
  Tower = maximal nxt-chain R_e -> R_2 -> ... -> R_top of thin runs of equal width k (W0 <= k <= 16).
  Variant A (keep entry and top): remove middle runs (prv and nxt defined), entry word = L-bytes of the runs
  above the entry, link entry[t] -> top[t]. The run containing p is never removed (chain split there).
Oracle checks (sa, T): removed rows are Open literal visits; entry word == T[sa[x] .. sa[top row]).
usage: towers.py W0 ID[,ID...] [--check]
"""
import sys, json, collections
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np

W0 = int(sys.argv[1])
ids = [int(x) for x in sys.argv[2].split(",")] if sys.argv[2] not in ("all", "fit", "held") else (
    B.ids() if sys.argv[2] == "all" else (B.split()[0] if sys.argv[2] == "fit" else B.split()[1]))
check = "--check" in sys.argv
LIMIT = 16

def tower_census(b, W0, check=False):
    n, p = b.n, b.p
    st, ln, by = b.runs()
    r = len(st)
    C = b.C()
    # occ_c(s): rows of byte c before s = cumulative width of previous runs of byte c (pass-1 counter)
    order = np.lexsort((st, by))              # runs grouped by byte, row order inside
    w_sorted = ln[order]
    by_sorted = by[order]
    cum = np.cumsum(w_sorted) - w_sorted      # exclusive cumsum over all
    # subtract the start of each byte group
    grp_start = np.searchsorted(by_sorted, by_sorted, side="left")
    cum_grp0 = cum[grp_start]
    occ = np.empty(r, np.int64); occ[order] = cum - cum_grp0
    f = C[by].astype(np.int64) + occ          # LF of run start
    # exact test: the run starting at row f has width w (thin, W0 <= w <= LIMIT)
    j = np.searchsorted(st, f)
    jj = np.minimum(j, r - 1)
    cand = (ln >= W0) & (ln <= LIMIT)
    exact = cand & (st[jj] == f) & (ln[jj] == ln)
    # the run containing p is never removed and never chains: treat it as a chain breaker on both sides
    prun = int(np.searchsorted(st, p, side="right") - 1)
    prv = np.full(r, -1, np.int64); prv[exact] = jj[exact]
    nxt = np.full(r, -1, np.int64); nxt[prv[exact]] = np.flatnonzero(exact)
    # break chains at p's run: p's run keeps its rows (it is retained anyway); we cut its outgoing/incoming
    # chain links so it acts as an entry (if it has nxt) and as a top (if it has prv).
    # Variant A removes middles = runs with prv>=0 and nxt>=0, except p's run.
    middle = (prv >= 0) & (nxt >= 0)
    middle[prun] = False
    # chains: entry runs = nxt>=0 and (prv<0 or run is p's run (cut))
    # we need to cut at p's run: if p's run is a middle, its chain splits into [.. p's run] and [p's run ..].
    is_entry = (nxt >= 0) & ((prv < 0) | (np.arange(r) == prun))
    is_top = (prv >= 0) & ((nxt < 0) | (np.arange(r) == prun))
    # walk chains from entries (python loop over towers; ~thousands per block)
    entries = np.flatnonzero(is_entry)
    tow_k = []; tow_h = []; tow_rm = []
    rm_rows = 0
    words_ok = 0; words_bad = 0
    if check:
        sa = b.sa.astype(np.int64)
        T = b.T
    for e in entries:
        k = int(ln[e]); h = 0; x = e; seq = []
        while True:
            y = nxt[x]
            if y < 0:
                break
            seq.append(y); h += 1
            if y == prun:   # chain cut at p's run (p's run is a top)
                break
            x = y
        # seq = runs above the entry, last one is the top (kept); middles = seq[:-1]
        nmid = len(seq) - 1
        tow_k.append(k); tow_h.append(len(seq)); tow_rm.append(k * nmid)
        rm_rows += k * nmid
        if check and len(seq) >= 1:
            top = seq[-1]
            word = by[np.array(seq)]                    # L-bytes of the runs above the entry
            for t in range(k):
                x0 = st[e] + t; y0 = st[top] + t
                s0, s1 = sa[x0], sa[y0]
                if s1 < s0: s1 += n
                ref = T[np.arange(s0, s1) % n]
                if len(ref) == len(word) and (ref == word).all(): words_ok += 1
                else: words_bad += 1
    tow_k = np.array(tow_k, np.int64); tow_h = np.array(tow_h, np.int64); tow_rm = np.array(tow_rm, np.int64)
    out = dict(id=b.id, n=n, r=r, thin_runs=int((ln <= LIMIT).sum()),
               m=int(ln[ln <= LIMIT].sum()) + (0 if ln[prun] <= LIMIT else 1),
               tested_runs=int(cand.sum()), exact_links=int(exact.sum()),
               towers=int(len(entries)), middles=int(middle.sum()), rm_rows=int(rm_rows),
               entry_rows=int(tow_k.sum()) if len(tow_k) else 0,
               top_rows=int(tow_k.sum()) if len(tow_k) else 0,
               word_le16=int((tow_h <= 16).sum()), word_gt16=int((tow_h > 16).sum()),
               entry_rows_long=int(tow_k[tow_h > 16].sum()) if len(tow_k) else 0,
               entry_rows_inline=int(tow_k[(tow_h <= 16) & (tow_h >= 2)].sum()) if len(tow_k) else 0,
               chain_steps=int(tow_h.sum()) if len(tow_h) else 0,
               rm_by_k=[int(tow_rm[tow_k == k].sum()) for k in range(1, 17)],
               towers_by_k=[int((tow_k == k).sum()) for k in range(1, 17)],
               h_hist=[int(x) for x in np.bincount(np.minimum(tow_h, 64), minlength=65)[1:]] if len(tow_h) else [],
               words_ok=words_ok, words_bad=words_bad)
    if check:
        # removed rows are literal visits in Open (psi successor retained), oracle check via psi
        keep = b.open_retained()
        rowsrm = np.concatenate([np.arange(st[i], st[i] + ln[i]) for i in np.flatnonzero(middle)]) if middle.any() else np.zeros(0, np.int64)
        psi = b.psi()
        out["rm_literal_ok"] = int(keep[psi[rowsrm]].sum()); out["rm_total"] = int(len(rowsrm))
        out["rm_contains_p"] = int((rowsrm == p).sum())
    return out

if __name__ == "__main__":
    tot = collections.Counter(); rmk = np.zeros(16, np.int64); twk = np.zeros(16, np.int64); hh = np.zeros(64, np.int64)
    for i in ids:
        b = B.load(i)
        o = tower_census(b, W0, check)
        print(json.dumps(o), flush=True)
        for k, v in o.items():
            if isinstance(v, int) and k != "id": tot[k] += v
        rmk += np.array(o["rm_by_k"]); twk += np.array(o["towers_by_k"])
        if o["h_hist"]: hh += np.array(o["h_hist"])
    tot = dict(tot); tot["rm_by_k"] = rmk.tolist(); tot["towers_by_k"] = twk.tolist(); tot["h_hist"] = hh.tolist()
    print("TOTAL", json.dumps(tot))
    print("removed rows / m = %.4f ; towers/block = %.1f ; rm per tower = %.2f" % (
        tot["rm_rows"] / tot["m"], tot["towers"] / len(ids), tot["rm_rows"] / max(1, tot["towers"])))
