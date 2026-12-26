"""Attribution of SPI(',') forward events: by landing-run class/byte and by F-bucket of the row (TRAIN, E0)."""
import sys, json
import numpy as np
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import frontier as FR
B = FR.B
ids = list(map(int, sys.argv[2:])); sep = sys.argv[1]
agg_land = np.zeros(256); agg_land_thin = np.zeros(256); agg_F = np.zeros(256); agg_rows_F = np.zeros(256)
thin_rows_by = np.zeros(256); thin_runs_by = np.zeros(256)
tot = 0; totr = 0
for i in ids:
    assert i < 117
    b = B.load(i, 'x1'); c = FR.Ctx(b)
    X = np.isin(c.L, [ord(ch) for ch in sep]); X[b.p] = True
    n, sa, H, psi = c.n, c.sa, c.H, c.psi
    xr = np.flatnonzero(X); V = len(xr); rank = np.full(n, -1); rank[xr] = np.arange(V)
    xt = sa[xr]; o = np.argsort(xt); trows, tt = xr[o], xt[o]
    idx = np.searchsorted(tt, sa, side='right') - 1; k = sa - tt[idx]; orank = rank[trows[idx]]
    h = H(tt[idx], k); J = c.runid[psi]; land = X[psi]
    cont = np.zeros(n, bool)
    cont[1:] = (k[1:] == k[:-1]) & (h[1:] == h[:-1]) & (orank[1:] == orank[:-1] + 1) & (J[1:] == J[:-1]) & (land[1:] == land[:-1])
    head = ~cont
    lb = c.by[J]; thin = c.ln[J] <= 16
    agg_land += np.bincount(lb[head], minlength=256)
    agg_land_thin += np.bincount(lb[head & thin], minlength=256)
    F = np.sort(c.L, kind='stable')
    agg_F += np.bincount(F[head], minlength=256); agg_rows_F += np.bincount(F, minlength=256)
    tr = c.ln <= 16
    thin_runs_by += np.bincount(c.by[tr], minlength=256); thin_rows_by += np.bincount(c.by[tr], weights=c.ln[tr], minlength=256)
    tot += head.sum(); totr += c.r
print('blocks', len(ids), 'E_fwd/r', round(tot / totr, 3))
def name(x): return repr(chr(x)) if 32 <= x < 127 else hex(x)
print('top landing bytes (events, thin-landing events, thin runs of that byte, thin rows, thin-land events per thin run)')
for x in np.argsort(-agg_land)[:24]:
    print(f'  {name(x):6s} {agg_land[x]/tot:6.3f} {agg_land_thin[x]/tot:6.3f}  thinruns {thin_runs_by[x]/totr:6.3f} thinrows {thin_rows_by[x]/totr:6.3f}  ev/thinrun {agg_land_thin[x]/max(thin_runs_by[x],1):5.2f}')
print('top F-buckets (events share, rows share, events per row)')
for x in np.argsort(-agg_F)[:20]:
    print(f'  {name(x):6s} {agg_F[x]/tot:6.3f} rows {agg_rows_F[x]/agg_rows_F.sum():6.3f}  ev/row {agg_F[x]/agg_rows_F[x]:6.3f}')
