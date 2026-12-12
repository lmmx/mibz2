import csv,sys
r=[{k:int(v) for k,v in x.items()}for x in csv.DictReader(open(sys.argv[1]))]
for mode in (0,1):
 a=[x for x in r if x['mode']==mode]
 assert all(x['after']-x['peak']-x['mix']-1==x['arcs']-x['groups'] for x in a)
 assert all(x['mass']==x['pm']+x['mm']+1 for x in a)
 final=[x for x in a if x['stop']]
 print('mode',mode,'levels',len(a),'max pass',max(x['k']+1 for x in a),'finished',len(final),'single',sum(x['mass']==1 for x in final))
 sums=lambda r,fields:[sum(x[k]for x in r)for k in fields.split()]
 print('visits including unchanged final test',*sums(a,'arcs groups ties merge fork mix peak after paths split'))
 print('cumulative joins, final arcs, mass, bytes',*sums(final,'joins after mass bytes'))
 s={};take=[]
 print('k blocks after mass peak pm mix mm bytes joins height')
 for x in a:
    s.setdefault(x['id'],[]).append(x)
 assert len(s)==431
 for p in s.values():assert p[-1]['stop'] and p[-1]['k']==len(p)-1
 for k in (0,1,2,3,4,5,6,7,8,11,15,31):
    x=[v[min(k,len(v)-1)]for v in s.values()]
    take=[v for v in x if v['k']==k]
    if not take:break
    print(k+1,len(take),*sums(x,'after mass peak pm mix mm bytes joins'),max(v['height'] for v in take))
