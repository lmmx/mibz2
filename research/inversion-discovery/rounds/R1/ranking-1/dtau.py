"""Distinct cyclic tau-grams D_tau per block (T is an analysis oracle here), to size the label part of an
L2-gated Psi^tau walk (kempa-lz check's 236 KiB counted cuts + destinations only)."""
import sys, json
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
for i in [int(x) for x in sys.argv[1:]]:
    b = B.load(i); T = np.asarray(b.T, dtype=np.uint64); n = len(T)
    out = dict(id=i, n=n)
    g = np.zeros(n, np.uint64)
    for tau in range(1, 5):
        g = (g << np.uint64(8)) | np.roll(T, -(tau - 1))
        if tau >= 2:
            u = np.unique(g)
            # front coding of the sorted distinct tau-grams: bytes after the shared prefix with predecessor
            a = u[1:] ^ u[:-1]
            lz = np.zeros(len(a), np.int64)
            for byte in range(tau):
                sh = np.uint64(8 * (tau - 1 - byte))
                nz = ((a >> sh) & np.uint64(255)) != 0
                lz += np.cumprod(~nz.reshape(-1, 1), axis=1)[:, 0] if False else 0
            # suffix bytes = tau - shared prefix bytes
            shared = np.zeros(len(a), np.int64); alive = np.ones(len(a), bool)
            for byte in range(tau):
                sh = np.uint64(8 * (tau - 1 - byte))
                eq = ((a >> sh) & np.uint64(255)) == 0
                alive &= eq; shared += alive
            fc_bytes = int((tau - shared).sum()) + len(u)   # suffix bytes + 1 length byte each (crude)
            out[f"D{tau}"] = int(len(u)); out[f"fc{tau}_KiB"] = round(fc_bytes / 1024, 1)
    print(json.dumps(out), flush=True)
