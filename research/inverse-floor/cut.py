import csv,sys,itertools
rows=[{k:int(v)for k,v in r.items()}for r in csv.DictReader(open(sys.argv[1]),delimiter='\t')]
for u,m in itertools.product([2,4,8,16],[8,16,32]):
 d=[r for r in rows if r['u']==u and r['min']==m]
 assert len(d)==431
 s={k:sum(x[k]for x in d)for k in d[0]}
 if (u,m)==(2,8):print(*(f'{k}:{s[k]}'for k in 'n hubs distinct bytes whole'.split()))
 print(u,m,*(s[k]for k in 'cores sites pool border total weak bad'.split()),round(100*s['total']/s['n'],2),max(x['cores']for x in d))
