import csv
data=[{k:int(v) for k,v in r.items()} for r in csv.DictReader(open('rank.csv'))]
for c in range(3):
    v=[a for a in data if a['context']==c]
    total=sum(a['bits'] for a in v)
    print('context',c,'total',total)
    for k in list(v[0])[6:]:
        print(k,max(a[k] for a in v),*[round(sum(a['bits'] for a in v if a[k]<=m)/total,6)for m in (8,12,14,15,16,17,24,32)])
