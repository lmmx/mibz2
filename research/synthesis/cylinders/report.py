import csv
import statistics as st
from collections import defaultdict
a=defaultdict(dict)
with open('paid.csv') as f:
 for kind,name,r,val,*tail in csv.reader(f):
    if kind=='paid':
        a[name][int(r)]=float(val)
print('arm N median_ms ratio_to_10-3-0 min max wins')
for k in sorted(a):
    z=[v/a['10-3-0'][j] for j,v in a[k].items()]
    print(k,len(z),'%.4f %.4f %.4f %.4f'%(st.median(a[k].values()),st.median(z),min(z),max(z)),sum(x<1 for x in z))
