import csv,sys
rows=[{k:int(v)for k,v in r.items()} for r in csv.DictReader(open(sys.argv[1]),delimiter='\t')]
for m in [8,16,32]:
 d=[x for x in rows if x['min']==m]
 assert len(d)==431
 s={k:sum(x[k]for x in d)for k in d[0]}
 print(m,*(f'{k}={s[k]}'for k in 'n hubs adj prefix suffix joint holes'.split()))
 if m==8:print(*(f'{k}={s[k]}'for k in list(d[0])[9:]))
