import sys,math,statistics as st
from collections import defaultdict
T={2:12.7,}
for f in sys.argv[1:]:
    d=defaultdict(dict)
    for l in open(f):
        r,a,ms,n=l.split(); d[a][int(r)]=float(ms)
    n=len(d['ctl']); t={12:2.201,16:2.131,20:2.093}[n]
    print(f,{a:round(st.median(v.values()),1) for a,v in d.items()})
    for a in('ctl2','once','cap30'):
        x=[math.log(d[a][r]/d['ctl'][r]) for r in range(n)]; m=st.mean(x); h=t*st.stdev(x)/n**.5
        print('  %-6s %.4f [%.4f, %.4f]  faster in %d of %d'%(a,math.exp(m),math.exp(m-h),math.exp(m+h),sum(v<0 for v in x),n))
