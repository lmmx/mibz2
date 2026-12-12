import csv,sys
from statistics import median
entries={}
for r in csv.DictReader(open(sys.argv[1]),delimiter='\t'):
    m,i=int(r['mode']),int(r['round'])
    assert int(r['h'])==16 and int(r['ordered'])==26571866 and int(r['blocks'])==431
    assert int(r['bytes'])==209700196 and int(r['fold'])==9775254206421024466
    x=entries[m,i]={k:float(v) for k,v in r.items()}
    x['emit']=x['produce']+x['trim']
    x['pair']=x['emit']+x['order']
names=['T','dest128','id128','list128','dest32','dest512','u32','range128']
print('name median min max construct order prep produce vs_T_production vs_T_order_and_production wall/T wins')
for k,name in enumerate(names,1):
    def seq(col):return [entries[k,i][col] for i in range(1,8)]
    def rel(col):return [x/entries[1,i][col] for i,x in enumerate(seq(col),1)]
    t=seq('ms')
    print(name,*[round(q,4) for q in (median(t),min(t),max(t),*[median(seq(col))for col in ['open','order','trim','produce']],*[median(rel(col))for col in ['emit','pair','ms']],sum(v<1 for v in rel('ms')))])
