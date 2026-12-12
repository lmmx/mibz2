import csv,sys,itertools
rows=[{k:int(v)for k,v in r.items()} for r in csv.DictReader(open(sys.argv[1]),delimiter='\t')]
print('q k left right literal pool counts calls origins ops raw_pct min_pct index_pct')
for q,k in itertools.product([0,1,4,99],[2,4,8,16,32]):
 d=[r for r in rows if r['q']==q and r['k']==k]
 assert len(d)==431
 s={k:sum(r[k] for r in d) for k in d[0]}
 print(q,k,*[round(s[x]/1e6,2) for x in ['prefix','suffix','literal','pool']],round((s['left']+s['right'])/1e6,3),round((s['left_calls']+s['right_calls'])/1e6,3),round(s['runs']/1e6,2),round(s['ops']/1e6,2),*[round(s[x]*100/s['n'],3) for x in ('pool','min_payload','indexed')])
