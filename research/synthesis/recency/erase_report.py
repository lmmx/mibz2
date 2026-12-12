import csv,collections
z=collections.defaultdict(lambda: collections.Counter())
first=collections.defaultdict(lambda: collections.Counter())
for x in csv.DictReader(open('erase.csv')):
    if not x.get('residual') or int(x['n'])<500000:continue
    if x['mode']=='0':continue
    k=int(x['mode']),int(x['k'])
    a=z[k];i=int(x['pass'])
    first[k][i]+=int(x['events'])
    a['work']+=int(x['events'])
    a['peak']=max(a['peak'],i+1)
    a['rounds']+=1
    if i==0:a['obs']+=int(x['events'])
for k,a in sorted(z.items()):print(k,round(a['work']/a['obs'],4),a['work'],a['rounds'],a['peak'],[first[k][i] for i in range(min(9,len(first[k])))])
