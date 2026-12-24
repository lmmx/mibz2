"""Checker: is the candidate's derived 503,341 the image-gap count?  Tests init_nodes = strips + domain gaps + image gaps
(image gaps = maximal runs of R-blocks in F order, NOT cut at buckets).  usage: gaps_check.py ID..."""
import csv, json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/checks/forward-band-sim")
import blocks as B, ftk
rows = {int(r[0]): r for r in csv.reader(open('/home/user/mibz2/research/cost-map/results/block-costs.tsv'), delimiter='\t') if r[0] != 'block'}
for a in sys.argv[1:]:
    b = B.load(int(a)); n = b.n; L = b.L
    head = np.ones(n, bool); head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head); ln = np.diff(np.append(st, n)); ch = L[st]
    pieces = ftk.split_pieces(st.tolist(), ln.tolist(), ch.tolist(), b.p, ftk.LIMIT)
    T = ftk.build(n, pieces)
    pt = list(T.ptype)
    rblocks = sum(1 for x in pt if x != 1)
    img_gaps = sum(1 for i, x in enumerate(pt) if x != 1 and (i == 0 or pt[i - 1] == 1))
    init = int(rows[int(a)][8])
    print(json.dumps(dict(block=int(a), strips=T.S if hasattr(T, 'S') else None, roots=len(T.roots), rblocks=rblocks,
                          image_gaps=img_gaps, init_nodes=init,
                          strips_plus_roots_plus_imggaps=sum(1 for x in pt if x == 1) + len(T.roots) + img_gaps)))
