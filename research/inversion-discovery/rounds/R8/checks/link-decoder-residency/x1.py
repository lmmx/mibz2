import sys, json, numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools'); import blocks as B
exec(open('lib.py').read().replace('from collections','import heapq\nfrom collections'), globals())
import heapq
from collections import OrderedDict
rows_out=[]
for i in (7,30,229,248,165,40,278,389):
    b=B.load(i); keep=b.open_retained(); m=int(keep.sum()); rows,_,_=b.tour(keep)
    dseq=(np.cumsum(keep)-1)[rows]; s=interleave(dseq,4)
    d=dict(block=i,m=m)
    for e in (2,1):
        ln=(s*e//64).astype(np.int64)
        d[f'f1_e{e}']=opt(ln,512)/m; d[f'f2_e{e}']=opt(ln,4096)/m
    rows_out.append(d); print(json.dumps(d),flush=True)
M=np.array([int(l.split('\t')[6]) for l in open('/home/user/mibz2/research/cost-map/results/block-costs.tsv').read().splitlines()[1:] if l.split('\t')[1]=='1'])
ms=np.array([d['m'] for d in rows_out]); o=np.argsort(ms)
room=28.92-10.09-3.56
for e in (2,1):
    f1=np.interp(M,ms[o],np.array([rows_out[k][f'f1_e{e}'] for k in o])); f2=np.interp(M,ms[o],np.array([rows_out[k][f'f2_e{e}'] for k in o]))
    F1=(f1*M).sum()/M.sum(); F2=(f2*M).sum()/M.sum()
    for p1 in (0.450,0.5025):
        for s,lab in ((2.316,'CAL'),(1.0,'per-probe')):
            a,c=F1/s,F2/s
            ns=(1-a)*p1+(a-c)*1.33+c*4.45; ns0=(1-a)*p1+a*1.33
            print(f"e{e}B K4 OPT x1 f1 {F1:.3f} f2 {F2:.3f} p1 {p1} {lab}: body {ns*M.sum()/1e6:.2f} ms (f2=0: {ns0*M.sum()/1e6:.2f}) vs room {room:.2f} -> margin {room-ns*M.sum()/1e6:+.2f} (f2=0 {room-ns0*M.sum()/1e6:+.2f})")
