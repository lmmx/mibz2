from csv import DictReader
def rows(file):
    return [{k:int(x) for k,x in row.items()}for row in DictReader(open(file))]
def roll(a,prices,cols):
    for k in prices:
        z=[r for r in a if r['price']==k]
        print(k,*[sum(r[x] for r in z)for x in cols])
c=rows('run.csv')
f=rows('fringe.csv')
assert len(c)==len(f)
for x,y in zip(c,f):
    for key in set(x)&set(y):assert x[key]==y[key],(key,x,y)
print('independent mask agreement in',len(f),'stages')
d=rows('finish.csv')
p=[-16,8,16,32]
blocks={x['block'] for x in d if x['n']>=65536}
assert len(blocks)==233
f=[x for x in f if x['block'] in blocks]
d=[x for x in d if x['block'] in blocks]
for a,cols in [(f,'broken cuts visits splits pairs ignored exits entries whole tokens sidewords midwords'),(d,'edits forced sites v e terminals passes loops powers vertices arcs rimlabels corelabels rimbands zip lookup')]:
    print('price',cols)
    roll(a,p,cols.split())
