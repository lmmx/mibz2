import sys,csv,statistics as st
groups={}
for r in csv.DictReader(open(sys.argv[1])):
    groups.setdefault(r['route'],{}).setdefault(int(r['round']),{})[r['arm']]=r
for route,R in groups.items():
    assert len(R)==10
    for a in ['open','tour','flat','edit','joined']:
        y=[v[a] for v in R.values()]
        print(route,a,'wall ms / ticks / HWM KiB',*(round(st.median(float(v[k]) for v in y),3) for k in ['ms','ticks','hwm']))
    for a,b in [('tour','open'),('edit','open'),('flat','open'),('joined','open'),('flat','tour'),('edit','tour'),('joined','tour'),('joined','flat'),('joined','edit')]:
        def ratios(k):return [float(v[a][k])/float(v[b][k]) for v in R.values()]
        z=ratios('ms')
        print(route,a+'/'+b,'wall %.4f range %.4f..%.4f faster %d/10 ticks %.4f hwm %.4f'%(st.median(z),min(z),max(z),sum(x<1 for x in z),st.median(ratios('ticks')),st.median(ratios('hwm'))))
