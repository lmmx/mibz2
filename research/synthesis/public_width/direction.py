import csv,statistics as st
rows=list(csv.DictReader(open('direction.csv')))
assert len(rows)==18
def sample(arm,key):return [float(x[key]) for x in rows if x['arm']==arm]
for arm in ('tour','broad','reverse'):
 print(arm,*(round(st.median(sample(arm,k)),3)for k in ('ms','ticks','hwm')))
for arm,base in [('broad','tour'),('reverse','tour'),('reverse','broad')]:
 def rats(k):return [x/y for x,y in zip(sample(arm,k),sample(base,k))]
 z=rats('ms')
 print(arm+'/'+base,'wall %.4f range %.4f..%.4f faster %d/6 ticks %.4f hwm %.4f'%(st.median(z),min(z),max(z),sum(x<1 for x in z),st.median(rats('ticks')),st.median(rats('hwm'))))
