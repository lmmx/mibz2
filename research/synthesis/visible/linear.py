"""Lower bounds and candidate upper bounds, per reduced block."""
from pathlib import Path
import sys
import warnings
from scipy import optimize, sparse
import numpy as np


def read(path):
    with path.open() as handle:
        k, base = map(int, next(handle).split())
        rows = [list(map(int, next(handle).split())) for _ in range(k)]
        pos = np.asarray([i for i, c in rows], dtype=np.int64)
        c = np.asarray([c for i, c in rows], dtype=np.int64)
        w, indices, indptr = [], [], [0]
        for line in handle:
            cost, *points = map(int, line.split())
            assert list(sorted(set(points),reverse=True)) == points
            w.append(cost)
            indices.extend(points)
            indptr.append(len(indices))
    a = sparse.csc_matrix((np.ones(len(indices), dtype=np.int64), indices, indptr), shape=(k,len(w)))
    return base, pos, c, a, np.asarray(w, dtype=np.int64)


def solve(c,a,w):
    if not len(w):
        return np.zeros(len(c)), np.zeros(0)
    with warnings.catch_warnings():
        warnings.filterwarnings("ignore", category=optimize.OptimizeWarning, message="Unrecognized options.*")
        result = optimize.linprog(-np.ones(len(w)), A_ub=a, b_ub=c,
            bounds=np.column_stack([np.zeros(len(w)),w]), method='highs', options={'threads':1})
    if not result.success:
        raise ValueError(result.message)
    return -result.ineqlin.marginals, result.x


def test(folder,i):
    base, pos, c, a, w = read(folder / f"{i:03d}.paths")
    x,y=solve(c,a,w)
    chosen=(x>=.5).astype(np.int64)
    cost=base + c@chosen + w@(a.T@chosen==0)
    low=base + y.sum()
    frac=(x>1e-6)&(x<1-1e-6)
    print(i,len(pos),len(w),base,int(sum(frac)),int(sum(np.abs(y-y.round())>1e-6)),round(low,4),cost,round(cost-low,4),sep=',',flush=True)


if __name__=='__main__':
    print("block,m,paths,base,fractional,dualfrac,lower,rounded,gap")
    for b in range(int(sys.argv[2]) if len(sys.argv)>2 else 431):
        test(Path(sys.argv[1]),b)
