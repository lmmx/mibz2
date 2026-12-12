import csv,statistics as st,sys
read=lambda f:[{k:int(v) for k,v in x.items()}for x in csv.DictReader(open(f))]
x=read('records.csv');y=read('use.csv')
for i,v in enumerate(y):
 rows=[r for r in x if r['block']==i]
 assert len(rows)==v['depth'] and sum(r['events']for r in rows)==v['events'] and sum(r['width']for r in rows)==v['n']
 assert sum(r['depth']*r['events']for r in rows)==v['cost']
print('level, cumulative events, represented width')
for k in [1,2,3,4,8,16,32,37]:
 a=[r for r in x if r['depth']<=k];print(k,*[sum(int(r[j])for r in a)for j in ('events','width')])
print(*[k+'='+str(sum(s[k]for s in y)) for k in 'seams spill bulk zero one long deep octets rotate cost'.split()])
print('max',*[max(s[k]for s in y)for k in 'm maxq depth'.split()])
p=read(sys.argv[1])
print('arm ms ratio/narrow')
b=[]
for arm in range(5):
 t=[sum(r['ns']for r in p if r['arm']==arm and r['trial']==j)/1e6 for j in range(1,11)]
 assert len([r for r in p if r['arm']==arm])==11*431
 b.append(t)
for arm,a in enumerate(b):
 print(arm,'%.3f'%st.median(a),'%.4f'%st.median(x/y for x,y in zip(a,b[1])))
