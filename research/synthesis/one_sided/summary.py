import collections, csv
a=collections.defaultdict(collections.Counter)
for x in csv.DictReader(open('oracle.csv')):
    y=a[int(x['k'])]
    for k,u in x.items():
        if k.startswith('max') or k=='longest': y[k]=max(y[k],int(u))
        elif k not in ('k','block'): y[k]+=int(u)
    y['blocks']+=1
print(a[0])
for k,y in a.items():
    print(k, *(y[w] for w in 'mixed stops groups switches minority longest max_group'.split()))
