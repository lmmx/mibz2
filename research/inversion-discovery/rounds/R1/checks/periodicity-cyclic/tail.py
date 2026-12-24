# Check: bound the q>512 tandem tail rigorously. A tandem of period d>512 at i gives rotations i, i+d
# with lcp >= d > 512, so T-position i has a neighbour-lcp >= 513 (max of lcp at its row and next row).
import sys; sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/tools'); import blocks as B
import numpy as np
for i in [int(x) for x in sys.argv[1:]]:
    b=B.load(i); lcp=b.lcp.astype(np.int64); n=b.n
    nb=np.maximum(lcp, np.concatenate((lcp[1:],[0])))
    big=nb>=513
    print(i, n, 'rows with neighbour lcp>=513:', int(big.sum()), 'max lcp', int(lcp.max()))
