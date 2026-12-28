from mem3 import *
def made(q,l,tail,seed,level=3,cl2=1000,after=700,rows=824_310,claim=18002,small=small):
    d=phrases(rows,q,l,tail,seed); r=rle1(d); assert len(r)==rows
    A=stream(9,[lambda w: block(w,d,claim)]); B=stream(level,[lambda w: block(w,small,cl2)])
    want=(len(d)+len(small))//4+20
    k=max(8300,(want-len(A)-len(B)-after*14)//14+1)
    return A+e*k+B+e*after,d+small
if __name__=='__main__':
  for a in [dict(q=2,l=60,tail=5500,seed=1),dict(q=2,l=30,tail=3000,seed=1),dict(q=3,l=60,tail=5000,seed=1),dict(q=3,l=60,tail=5000,seed=1,level=2,cl2=700),dict(q=3,l=60,tail=5000,seed=1,level=1,cl2=500),dict(q=3,l=60,tail=5000,seed=1,level=4,cl2=1300),dict(q=3,l=60,tail=5000,seed=1,rows=824_286),dict(q=3,l=60,tail=5000,seed=1,rows=824_287),dict(q=3,l=60,tail=5000,seed=1,rows=824_288),dict(q=3,l=60,tail=5000,seed=1,rows=824_304)]:
    z,d=made(**a); p=F+'q.bz2'; open(p,'wb').write(z)
    import bz2; assert bz2.decompress(z)==d
    x,y=run(p); print(a,len(z),x,y,'%+.2f%%'%(100*y/x-100),flush=True)
    if a==dict(q=3,l=60,tail=5000,seed=1): open(F+'best1.bz2','wb').write(z)
