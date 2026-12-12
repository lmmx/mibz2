import sys,csv
r=[{k:int(v) for k,v in l.items()} for l in csv.DictReader(open(sys.argv[1]))]
print(len(r),'books',sum(x['miss'] for x in r),'exceptions')
for k in 'keys b ht mi half cut sum top t1 t2 t3 t4 t5 t6 t7'.split():
    s=sorted((l[k],l['bits']) for l in r)
    def med(q):
        left=q*sum(b for _,b in s)
        for n,b in s:
            left-=b
            if left<=0:return n
    print(k,med(.5),med(.95),max(n for n,b in s),*[sum(n>v for n,b in s) for v in (32,128,256)])
print('best',max(min(x[k] for k in 'ht mi half cut'.split()) for x in r))
