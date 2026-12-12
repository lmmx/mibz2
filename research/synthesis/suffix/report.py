import csv,collections
a=collections.defaultdict(collections.Counter)
for x in csv.DictReader(open('sweep.csv')):
    if int(x['n'])>=500000:
        for k in [-1,int(x['level'])]:
            a[k].update({m:int(v)for m,v in x.items()if m not in ('n','level','block','maxword')})
            a[k]['num']+=1
for k,z in sorted(a.items()):print(k,*[z[m]for m in ['num','rev','size','runs','abc','step','forward','publish','terminal','distinct','rules','heads','zip','newruns','newabc']])
