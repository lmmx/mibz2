"""stepping model, width-threshold retained sets R(L) = rows of maximal L-runs of width <= L, plus p:
tour visits |R(L)| and psi gap steps from the last retained time <= t to each target time t
(targets: A = LZ77 phrase starts, B = classic-LZ77 literal positions). usage: python3 gaps2.py ID ..."""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound")
import lz  # noqa: E402
LS = (16, 64, 128, 192, 255, 320, 384, 512, 768, 1024, 2048, 4096)
for i in map(int, sys.argv[1:]):
    b = B.load(i)
    st, ln, by = b.runs()
    out, _ = lz.parse(b)
    tA = out["A"][0]
    tB = out["B"][0] + out["B"][1] - 1
    rec = dict(id=i, n=b.n, m=int(b.open_retained().sum()), zA=len(tA), zB=len(tB))
    for L in LS:
        mask = np.repeat(ln <= L, ln)
        mask[b.p] = True
        Rt = np.sort(b.sa[np.flatnonzero(mask)].astype(np.int64))
        for name, tt in (("A", tA), ("B", tB)):
            j = np.searchsorted(Rt, tt, side="right") - 1
            rec[f"{name}{L}"] = (int(mask.sum()), int((tt - Rt[j]).sum()))
    print(json.dumps(rec), flush=True)
