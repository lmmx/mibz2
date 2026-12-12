from statistics import median
import csv,sys
r=[{k:int(v)for k,v in row.items()} for row in csv.DictReader(open(sys.argv[1]))]
assert len(r)==862
for i in (0,1):
    d=[x for x in r if x['k']==i]
    m=[x for x in d if x['m']>=100000]
    print(i,'have',sum(x['origins'] for x in d),'need',sum(x['now'] for x in d))
    print('change',sum(x['minlead']<x['original'] for x in d),'saved',sum(x['original']-x['minlead'] for x in d),'at lazy',sum(x['minlead']<=x['lazy']+2 for x in m))
    print(*[(k,median(x[k]for x in m)) for k in 'original minlead early ors at'.split()])
