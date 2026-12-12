import csv,sys,statistics as st
from collections import defaultdict
d={}
for row in csv.DictReader(open('units.csv')):
    d.setdefault("sum",[]).append(row)
for k,x in d.items():
    cols=[v for v in x[0] if v not in ['i','arm']]
    print(k,len(x),*(v+' '+str(sum(int(r[v]) for r in x)) for v in cols))
allr=defaultdict(lambda:defaultdict(dict))
for r in csv.DictReader(open(sys.argv[1])):
    if int(r['round'])==0:continue
    assert r['bytes']=='838800784' and r['blocks']=='1724' and r['fold']=='2207528678264994632'
    allr[int(r['workers'])][int(r['round'])][r['arm']]=r
for w,g in allr.items():
    for a in ['codes','edits','cursor','pair','pair_fused','units','units_fused','32x64','bytes']:
        ms=[float(y[a]['ms']) for y in g.values()]
        wait=[float(y[a]['wait']) for y in g.values()]
        by=[]
        for ref in ['codes','edits','cursor','pair','units','bytes']:
            z=[float(y[a]['ms'])/float(y[ref]['ms']) for y in g.values()]
            by.append('vs%s %.4f [%d/%d]'%(ref,st.median(z),sum(x<1 for x in z),len(z)))
        print(w,a,'%.3f (%.2f-%.2f) wait %.2f'%(st.median(ms),min(ms),max(ms),st.median(wait)),*by)
