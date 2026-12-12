import sys,csv
rows=[{k:int(v) for k,v in line.items()} for line in csv.DictReader(open(sys.argv[1]))]
def stats(x,key):
    p=sorted((u[key],u['bits']) for u in x)
    n=sum(a for _,a in p)
    def pick(m):
        left=m*n
        for k,size in p:
            left-=size
            if left<=0:return k
        return p[-1][0]
    return '/'.join(str(pick(m)) for m in (0.5,0.95,1))
print('method books bits words exceptions exception_bits mask k all raw states keys rank F6 forced')
for i in range(5):
    r=[x for x in rows if x[f'use{i}']]
    print(i,len(r),*[sum(x[k] for x in r) for k in ('bits','words','miss','missbits')],*[stats(r,k) for k in ('mask','k','all','raw','states','keys','rank','f6','over')])
    if i==0:
        for k,n in [('k',16),('keys',256),('keys',128),('all',16)]:
            bad=[x for x in r if x[k]>n]
            print('limit',k,n,'books',len(bad),'bits',sum(x['bits'] for x in bad))
        for k in ['keys','states']:print('high',k,max(r,key=lambda x:x[k]))
