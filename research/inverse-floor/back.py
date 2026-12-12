import sys,csv,statistics as st
from collections import defaultdict
rows=defaultdict(dict)
with open(sys.argv[1] if len(sys.argv)>1 else 'back.tsv') as src:
    for r in csv.DictReader(src,delimiter='\t'):
        row={k:float(v) for k,v in r.items()}
        assert int(r['fold'])==9775254206421024466 and row['bytes']==209700196
        row['acq']=row['first']+row['induce']+row['wire']
        row['evolve']=row['acq']+row['order']+row['produce']
        row['acq_order']=row['acq']+row['order']
        rows[int(r['mode'])][int(r['round'])]=row
base=int(sys.argv[2]) if len(sys.argv)>2 else 0
def show(k):
    print('mode',k,'runs',len(rows[k]))
    for f in ('first','induce','wire','acq','order','acq_order','produce','evolve','ms'):
        d=rows[k]
        x=[q[f] for q in d.values()]
        ratios=sorted(r[f]/rows[base][j][f] for j,r in d.items())
        n=len(ratios);g=max(0,n//4-1)
        print(f"{f:<10} {st.median(x):7.3f} {st.median(ratios):7.4f} [{ratios[g]:.4f},{ratios[-g-1]:.4f}] wins {sum(x<1 for x in ratios)}")
    d=rows[k][1]
    print('declines,short,edge,live,alloc',*(int(d[f]) for f in ('declines','short_m','max_edge_bytes','resident','allocated')))
for k in sorted(rows):show(k)
