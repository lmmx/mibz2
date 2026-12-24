"""what the long literal streaks are, and how P_1 pieces relate to thin runs (analysis only)"""
import sys, json, collections
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np
from census import runs_of_true
ids = [int(x) for x in sys.argv[1].split(",")]
hexset = np.zeros(256, bool)
for ch in b"0123456789abcdef": hexset[ch] = True
idset = np.zeros(256, bool)
for ch in b"0123456789abcdefABCDEF-$": idset[ch] = True
tot = collections.Counter(); ctx = collections.Counter(); lens = collections.Counter()
for i in ids:
    b = B.load(i); n = b.n
    mask = b.open_retained(); R = np.flatnonzero(mask); m = len(R)
    tr, tt, tl = b.tour(mask)
    lit = tl == 1
    s, l = runs_of_true(lit)
    st, ln, by = b.runs()
    runid = np.repeat(np.arange(len(st)), ln)
    thin_run = ln <= 16
    tot['m'] += m; tot['n'] += n; tot['runs'] += len(st); tot['thin_runs'] += int(thin_run.sum())
    for lo, hi, name in [(1, 31, 'short'), (32, 10**9, 'ge32')]:
        sel = (l >= lo) & (l <= hi)
        js = np.concatenate([np.arange(a, a + c) for a, c in zip(s[sel], l[sel])]) if sel.any() else np.zeros(0, int)
        tpos = tt[js]  # literal visit at time t carries byte T[t]
        tot[f'{name}_visits'] += len(js)
        tot[f'{name}_hex'] += int(hexset[b.T[tpos]].sum())
        tot[f'{name}_idchar'] += int(idset[b.T[tpos]].sum())
        # distinct L-runs containing these visits' rows
        tot[f'{name}_runs_touched'] += int(len(np.unique(runid[tr[js]])))
    sel = l >= 32
    for a, c in zip(s[sel], l[sel]):
        t0 = tt[a]
        ctx[bytes(b.T[max(0, t0 - 8):t0]).decode('latin1')] += 1
        bb = b.T[t0:t0 + c]
        tot['ge32_streaks'] += 1
        tot['ge32_streaks_pure_id'] += int((~idset[bb]).sum() <= 4)
        lens[int(c)] += 1
    # P1 pieces vs thin runs: for R-adjacent pairs with equal word, are the targets in one thin run?
    rank_of = np.full(n, -1, np.int64); rank_of[R] = np.arange(m)
    trk = rank_of[tr]; jof = np.empty(m, np.int64); jof[trk] = np.arange(m)
    ell = tl[jof]; psiR = trk[(jof + 1) % m]
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1])
    cons = psiR[1:] == psiR[:-1] + 1
    tx, ty = R[psiR[:-1]], R[psiR[1:]]
    same_run = runid[tx] == runid[ty]
    tot['pairs'] += m - 1
    tot['eqw'] += int(eqw.sum())
    tot['eqw_cons'] += int((eqw & cons).sum())
    tot['eqw_cons_same_run'] += int((eqw & cons & same_run).sum())
    tot['eqw_cons_diff_run'] += int((eqw & cons & ~same_run).sum())
    tot['eqw_same_run_not_cons'] += int((eqw & ~cons & same_run).sum())
    # retained rows per thin run: the number of R-adjacent pairs inside thin runs
    tot['pairs_inside_thin_runs'] += int((runid[R[1:]] == runid[R[:-1]]).sum())
print(json.dumps(tot))
print('ge32 idchar frac', tot['ge32_idchar'] / max(1, tot['ge32_visits']), 'pure-id streak frac', tot['ge32_streaks_pure_id'] / max(1, tot['ge32_streaks']))
print('ge32 hex frac', tot['ge32_hex'] / max(1, tot['ge32_visits']), 'short hex frac', tot['short_hex'] / max(1, tot['short_visits']))
print('top contexts before streaks >=32:', ctx.most_common(12))
print('streak length mode:', sorted(lens.items(), key=lambda kv: -kv[1])[:12])
