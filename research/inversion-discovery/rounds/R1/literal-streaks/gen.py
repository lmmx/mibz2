"""Generalised run-space removal census (literal-streaks R1): which thin runs (w >= W0) can leave the retained
set with a per-run translation rewire. Run-space only (runs + p); oracle psi only to check.
For thin run R=[s,s+w) byte c:
  LF(R) = F-rows [f, f+w), f = C[c] + occ_c(s)
  lf_exact: run at f has width w and starts at f;  lf_in: run_of(f) == run_of(f+w-1)
  psi(R): R must lie in one F-bucket b; occurrences q0..q0+w-1 of byte b (q0 = s - C[b]);
  psi_in: those occurrences in one run R+;  psi_exact: R+ starts at occ q0 and has width w.
Reports counts by class, by width, and tower-variant-B eligibility (top rows all literal with one F byte).
usage: gen.py W0 IDS
"""
import sys, json, collections
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np
W0 = int(sys.argv[1])
arg = sys.argv[2]
ids = B.ids() if arg == "all" else [int(x) for x in arg.split(",")]
LIMIT = 16

def analyse(b):
    n, p = b.n, b.p
    st, ln, by = b.runs(); r = len(st)
    Cfull = np.concatenate(([0], np.cumsum(np.bincount(b.L, minlength=256)))).astype(np.int64)
    C = Cfull[:256]
    order = np.lexsort((st, by)); w_s = ln[order]; by_s = by[order]
    cum = np.cumsum(w_s) - w_s
    g0 = np.searchsorted(by_s, by_s, side="left")
    occ = np.empty(r, np.int64); occ[order] = cum - cum[g0]
    f = C[by].astype(np.int64) + occ
    run_of = lambda rows: np.searchsorted(st, rows, side="right") - 1
    thin = ln <= LIMIT
    prun = int(run_of(np.array([p]))[0])
    cand = (ln >= W0) & thin
    # LF side
    a = run_of(f); z = run_of(f + ln - 1)
    lf_in = a == z
    lf_exact = lf_in & (st[a] == f) & (ln[a] == ln)
    # psi side: F-bucket of rows s and s+w-1
    bs = np.searchsorted(Cfull, st, side="right") - 1
    be = np.searchsorted(Cfull, st + ln - 1, side="right") - 1
    onebucket = bs == be
    q0 = st - Cfull[bs]
    key_runs = by_s.astype(np.int64) * (1 << 21) + (cum - cum[g0])      # sorted (byte, occ_start)
    run_ids_sorted = order
    kq = bs.astype(np.int64) * (1 << 21) + q0
    kz = bs.astype(np.int64) * (1 << 21) + q0 + ln - 1
    ia = np.searchsorted(key_runs, kq, side="right") - 1
    iz = np.searchsorted(key_runs, kz, side="right") - 1
    plus = run_ids_sorted[ia]
    psi_in = onebucket & (ia == iz)
    psi_exact = psi_in & (key_runs[ia] == kq) & (ln[plus] == ln)
    minus = a
    lit_in = thin[minus]           # predecessors retained (rows LF(R) in thin run) when lf_in
    lit_out = thin[plus]           # successors retained when psi_in
    notp = np.arange(r) != prun
    G = cand & notp & lf_in & psi_in & lit_in & lit_out
    o = dict(id=b.id, m=int(ln[thin].sum()) + (0 if thin[prun] else 1), r=r,
             cand_runs=int(cand.sum()), cand_rows=int(ln[cand].sum()),
             G_runs=int(G.sum()), G_rows=int(ln[G].sum()),
             G_exact_both_runs=int((G & lf_exact & psi_exact).sum()), G_exact_both_rows=int(ln[G & lf_exact & psi_exact].sum()),
             G_lfexact_only_rows=int(ln[G & lf_exact & ~psi_exact].sum()), G_psiexact_only_rows=int(ln[G & ~lf_exact & psi_exact].sum()),
             G_neither_rows=int(ln[G & ~lf_exact & ~psi_exact].sum()),
             lf_in_rows=int(ln[cand & lf_in].sum()), psi_in_rows=int(ln[cand & psi_in].sum()),
             G_rows_by_w=[int(ln[G & (ln == w)].sum()) for w in range(1, 17)],
             cand_runs_by_w=[int((cand & (ln == w)).sum()) for w in range(1, 17)])
    # check psi_in / plus against oracle psi on a sample
    psi = b.psi()
    sel = np.flatnonzero(cand & psi_in)[:2000]
    ok = 0
    for i in sel:
        rows = psi[st[i]:st[i] + ln[i]]
        ok += int((run_of(rows) == plus[i]).all() and (np.diff(rows) == 1).all())
    o["psi_in_check"] = [ok, int(len(sel))]
    lf = b.lf()
    sel = np.flatnonzero(cand & lf_in)[:2000]; ok = 0
    for i in sel:
        rows = lf[st[i]:st[i] + ln[i]]
        ok += int((run_of(rows) == minus[i]).all() and (np.diff(rows) == 1).all() and rows[0] == f[i])
    o["lf_in_check"] = [ok, int(len(sel))]
    return o

tot = collections.Counter(); gw = np.zeros(16, np.int64); cw = np.zeros(16, np.int64)
for i in ids:
    o = analyse(B.load(i)); print(json.dumps(o), flush=True)
    for k, v in o.items():
        if isinstance(v, int) and k != "id": tot[k] += v
    gw += np.array(o["G_rows_by_w"]); cw += np.array(o["cand_runs_by_w"])
tot = dict(tot); tot["G_rows_by_w"] = gw.tolist(); tot["cand_runs_by_w"] = cw.tolist()
print("TOTAL", json.dumps(tot))
print("G rows / m = %.4f" % (tot["G_rows"] / tot["m"]))
