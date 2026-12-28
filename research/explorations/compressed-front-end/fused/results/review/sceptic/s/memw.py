from mem4 import *
import statistics
B='/home/user/mibz2/target/cfe-fused/memory/bin/peaks-'
def many(W,M,gap):
    zs=[];ds=[]
    for i in range(W):
        d=phrases(824_310,3,60,5000,i); zs.append(stream(9,[lambda w: block(w,d,18002)])+e*gap); ds.append(d)
    b=stream(3,[lambda w: block(w,small,1000)])
    tot=sum(map(len,ds))
    for i in range(M): zs.append(b+e*700); ds.append(small)
    k=max(0,(tot//4+100-sum(map(len,zs)))//14+1)
    zs.insert(W,e*k)
    return b''.join(zs),b''.join(ds)
for W,M,gap in [(2,6,8300),(4,12,8300)]:
    z,d=many(W,M,gap); p=F+'w%d.bz2'%W; open(p,'wb').write(z)
    import bz2; assert bz2.decompress(z)==d
    R={x:[] for x in('stock','again','final')}
    for _ in range(31):
        for x in R: R[x].append(int(subprocess.run([B+x,str(W),'1',p],capture_output=True,text=True).stdout.split()[1]))
    m=statistics.median; s=R['stock']
    for x in('again','final'): print(W,x,'median %+.2f%% highest %+.2f%%'%(100*m(R[x])/m(s)-100,100*max(R[x])/max(s)-100),m(s),max(s),m(R[x]),max(R[x]),flush=True)
