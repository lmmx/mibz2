"""identifier-core R2: VM per-block spelling time vs visit classes (REJECT-ONLY evidence; VM timings cannot size savings).
y = spelling_med_us (research/cost-map/results/stage-times-vm.tsv @ 9792490c, VM, per block); regressors per block from the
captures: literal visits, inline visits (2-16 B), long visits (>16 B), bytes in long visits; OLS with and without intercept.
Question: is a literal visit's spelling cost comparable to an inline visit's (the model split charges every visit alike)?"""
import sys, csv, json
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np
vm = {int(r["block"]): r for r in csv.DictReader(open("stage-times-vm.tsv"), delimiter="\t")}
X = []; Y = []; Yc = []; ids = []
for i in B.ids():
    b = B.load(i); R = b.open_retained(); tr, tt, tl = b.tour(R)
    lit = int((tl == 1).sum()); inl = int(((tl >= 2) & (tl <= 16)).sum()); lg = int((tl > 16).sum()); lgb = int(tl[tl > 16].sum())
    X.append([lit, inl, lg, lgb]); Y.append(float(vm[i]["spelling_med_us"])); Yc.append(float(vm[i]["chase_or_walk_med_us"])); ids.append(i)
X = np.array(X, float); Y = np.array(Y); Yc = np.array(Yc)
names = ["literal visit", "inline visit", "long visit", "long byte"]
def ols(Xm, y, labels):
    coef, res, rk, sv = np.linalg.lstsq(Xm, y, rcond=None)
    pred = Xm @ coef; r2 = 1 - ((y - pred) ** 2).sum() / ((y - y.mean()) ** 2).sum()
    # standard errors
    dof = len(y) - Xm.shape[1]; s2 = ((y - pred) ** 2).sum() / dof
    cov = s2 * np.linalg.inv(Xm.T @ Xm); se = np.sqrt(np.diag(cov))
    return {l: (round(c * 1e3, 4), round(e * 1e3, 4)) for l, c, e in zip(labels, coef, se)}, round(r2, 4)
print("VM spelling stage, ns per unit (coef, s.e.):")
print(" no intercept :", ols(X, Y, names))
print(" + intercept  :", ols(np.column_stack([X, np.ones(len(Y))]), Y, names + ["per block (x1000 = us)"]))
lit_tot, inl_tot = X[:, 0].sum(), X[:, 1].sum()
print(f"totals: literal {lit_tot:,.0f} inline {inl_tot:,.0f} long {X[:,2].sum():,.0f} long bytes {X[:,3].sum():,.0f}; VM spelling sum {Y.sum()/1e3:.2f} ms")
print("corr(literal, inline) =", round(float(np.corrcoef(X[:, 0], X[:, 1])[0, 1]), 3), " corr(literal, long) =", round(float(np.corrcoef(X[:, 0], X[:, 2])[0, 1]), 3))
