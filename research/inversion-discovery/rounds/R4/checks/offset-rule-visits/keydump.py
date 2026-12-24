"""dump the a0/a1 keys of S_A rows (LZ77 variant-A phrase starts; R1 lz.py) per block, for pooled-key tests.
Analysis only (sa/isa oracles).  usage: python3 keydump.py IDS  -> keys/k_ID.npz"""
import sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/offset-rule-visits")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound")
import common as C
import lz
from defs import keys
for i in map(int, sys.argv[1:]):
    b = C.B.load(i)
    out, _ = lz.parse(b)
    isa = b.isa()
    SA = isa[out["A"][0]]
    K0, K1, _ = keys(b)
    np.savez(f"/home/user/mibz2/research/inversion-discovery/rounds/R4/checks/offset-rule-visits/keys/k_{i}.npz",
             K0=np.unique(K0[SA]).view(np.uint64).reshape(-1, 2), K1=np.unique(K1[SA]).view(np.uint64).reshape(-1, 2))
    print(i, len(SA), flush=True)
