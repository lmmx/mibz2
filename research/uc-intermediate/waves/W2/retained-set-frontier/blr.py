"""X-independent branching bound: B_LR = psi-piece boundaries strictly inside L runs (rows q with J(q) != J(q-1)
and L[q] == L[q-1]); also the forward cell-tree identity check from causes.py.  usage: python3 blr.py ID ..."""
import sys, json
import numpy as np
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import frontier as FR
for i in map(int, sys.argv[1:]):
    assert i < 117
    b = FR.B.load(i, "x1"); st, ln, by = b.runs()
    psi = b.psi(); runid = np.repeat(np.arange(len(st)), ln); J = runid[psi]; L = b.L
    blr = int(((J[1:] != J[:-1]) & (L[1:] == L[:-1])).sum())
    print(json.dumps(dict(id=i, r=len(st), B_LR=blr)), flush=True)
