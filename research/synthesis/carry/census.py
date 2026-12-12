import sys,csv
v=[{k:int(z)for k,z in r.items()}for r in csv.DictReader(open(sys.argv[1]))]
ks=list(v[0])[4:]
print('h max/weighted median',*ks[:9])
for h in range(5,13):
 w=[r for r in v if r['h']==h]
 m=sum(r['paid']for r in w)
 assert len(w)==1606 and m==93636008
 def quant(k):
    t=0
    for x in sorted(w,key=lambda z:z[k]):
        t+=x['paid']
        if t*2>=m:return x[k]
 print(h,*(f'{max(r[k]for r in w)}/{quant(k)}'for k in ks[:9]))
 print(' matching',*(sum(r[a]==r[b]for r in w)for a,b in [('countOffset','widthEnd'),('countOffset','all'),('addBoth','widthEndOffset'),('addBoth','clockOnly'),('widthOnly','widthEnd')]))
 print(' shared context',*(max(r[k]for r in w)for k in ks[9:]))
