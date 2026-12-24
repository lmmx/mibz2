"""Do 'equal word + Q-consecutive successor' bands ever differ from co-travel bands? (exhaustive small L, all p)"""
import sys, itertools, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/checks/post-p8-residual')
import p8ref as P
def coarse(L, p, lim):
    n = len(L); psi = np.argsort(L, kind='stable'); F = np.sort(L, kind='stable')
    st = np.flatnonzero(np.r_[True, L[1:] != L[:-1]]); ln = np.diff(np.r_[st, n])
    R = np.repeat(ln <= lim, ln); R[p] = True
    info = {}
    for x in np.flatnonzero(R).tolist():
        y = x; w = [int(F[x])]; y = int(psi[y])
        while not R[y]:
            w.append(int(F[y])); y = int(psi[y])
        info[x] = (bytes(w), y)
    Qr = {}
    for c in set(L.tolist()):
        for k, i in enumerate([i for i in np.flatnonzero(R).tolist() if L[i] == c]):
            Qr[i] = (c, k)
    cnt = 0
    for x in np.flatnonzero(R).tolist():
        if x + 1 < n and R[x + 1]:
            wa, sa = info[x]; wb, sb = info[x + 1]
            if wa == wb and Qr[sb][0] == Qr[sa][0] and Qr[sb][1] == Qr[sa][1] + 1:
                cnt += 1
    return cnt
diff = 0; cases = 0; ex = []
for sig, nmax in ((2, 11), (3, 7)):
    for n in range(2, nmax + 1):
        for tup in itertools.product(range(sig), repeat=n):
            L = np.array(tup, np.int64)
            for p in range(n):
                for lim in (1, 2):
                    cases += 1
                    nb_co = len(P.brute_bands(L, p, lim))
                    m = int((np.repeat(np.diff(np.r_[np.flatnonzero(np.r_[True, L[1:] != L[:-1]]), n]) <= lim,
                                       np.diff(np.r_[np.flatnonzero(np.r_[True, L[1:] != L[:-1]]), n])) | (np.arange(n) == p)).sum())
                    # co-travel bands = m - merged pairs (co-travel); coarse merged pairs:
                    merged_co = m - nb_co
                    merged_coarse = coarse(L, p, lim)
                    if merged_coarse != merged_co:
                        diff += 1
                        if len(ex) < 3: ex.append(dict(L=list(tup), p=p, lim=lim, co=merged_co, coarse=merged_coarse))
print(json.dumps(dict(cases=cases, differ=diff, examples=ex)))
