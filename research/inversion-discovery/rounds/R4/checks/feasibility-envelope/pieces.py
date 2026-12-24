"""psi/LF interval-exchange piece counts vs r (bucket-boundary merges), and table sizes at 4/6/8 B per piece.
A piece of psi (F order) = maximal j-interval with psi[j+1] = psi[j] + 1. Usage: python3 pieces.py ID ..."""
import sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
for bid in map(int, sys.argv[1:]):
    b = B.load(bid)
    psi = b.psi()
    pieces = 1 + int((np.diff(psi) != 1).sum())
    lf = b.lf()
    lf_pieces = 1 + int((np.diff(lf) != 1).sum())
    st, ln, _ = b.runs()
    r = len(st)
    print(f"block {bid}: r {r}, psi pieces {pieces}, LF pieces {lf_pieces}, r - pieces {r - pieces}; "
          f"KiB at 4/6/8 B: {pieces*4/1024:.0f}/{pieces*6/1024:.0f}/{pieces*8/1024:.0f}")
