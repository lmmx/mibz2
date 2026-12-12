"""Generate a fractional disjointness certificate, then check it exactly."""
import sys
import os
from subprocess import Popen, PIPE

import numpy as np
from scipy.optimize._highspy._core import _Highs as Highs, HighsStatus, HighsModelStatus


class Screen:
    def __init__(self, mode=0, limit=16,binary=False):
        self.p=Popen(['../../target/bargain','../../target/floor/attributes.bin',str(mode),str(limit)]+(['binary'] if binary else []),text=True,stdin=PIPE,stdout=PIPE)
        self.size,self.keys=self.row()
        self.which=[self.row() for i in range(self.size)]
        self.limit=limit
    def row(self):return list(map(int,self.p.stdout.readline().split()))
    def answer(self,t,quote,extra=''):
        nz=np.flatnonzero(quote>0)
        self.p.stdin.write(f"{t} {len(nz)} "+' '.join(f"{i} {quote[i]:.12g}" for i in nz)+f" {extra}\n")
        self.p.stdin.flush()
    def ask(self,quote,maximum=1000,strength=1):
        self.answer(strength+1,quote,maximum)
        n,v=self.p.stdout.readline().split()
        a=[]
        for i in range(int(n)):
            r=self.row()
            j=r.index(-1)
            assert len(r)-j-1 in (self.limit,2*self.limit)
            a.append((r[:j],r[j+1:]))
        return float(v),a
    def check(self,quote):
        self.answer(0,quote)
        return self.row()
    def close(self):
        self.p.stdin.write('-1\n');self.p.stdin.close()
        assert self.p.wait()==0


def solver(n):
    h=Highs()
    for key,value in [('output_flag',False),('threads',1),('presolve','off'),('solver','simplex')]:
        assert h.setOptionValue(key,value)==HighsStatus.kOk
    assert h.addCols(n,np.ones(n),np.zeros(n),np.full(n,h.getInfinity()),0,[],[],[])==HighsStatus.kOk
    return h


def insert(h,rows):
    cols=np.asarray([x for r,_ in rows for x in r],np.int32)
    off=np.cumsum([0]+[len(r) for r,_ in rows],dtype=np.int32)
    m=len(rows)
    return h.addRows(m,np.ones(m),np.full(m,h.getInfinity()),len(cols),off,cols,np.ones(len(cols)))==HighsStatus.kOk


def price(h,screen,rows,file):
    sol=h.getSolution()
    y=np.rint(np.maximum(0.,np.asarray(sol.row_dual))*10**7).astype(np.int64)
    assert len(y)==len(rows)
    weight=np.zeros(screen.size,np.int64)
    with open(file+'.lb','w') as f:
        for j in np.flatnonzero(y):
            v,w=rows[j]
            weight[v]+=y[j]
            print(y[j],*w,file=f)
    if y.sum()==0:return 0
    return (int(y.sum())-1)//int(max(weight))+1


def main(mode,limit,file,rounds=60,cuts=512):
    rpc=Screen(mode,limit)
    h=solver(rpc.size)
    q=np.zeros(rpc.size);rows=[]
    print('mode',mode,'limit',limit,rpc.size,'keys',rpc.keys,flush=True)
    for i in range(rounds):
        worst,a=rpc.ask(q,cuts,1)
        if not a:
            worst,a=rpc.ask(q,cuts,0)
            if not a:
                print('done',worst,flush=True)
                break
        rows.extend(a)
        assert insert(h,a)
        assert h.run()==HighsStatus.kOk and h.getModelStatus()==HighsModelStatus.kOptimal
        q=np.clip(np.array(h.getSolution().col_value),0,1)
        fr=((q>1e-6)&(q<1-1e-6)).sum()
        if i%4==0 or not fr:bound=price(h,rpc,rows,file)
        print(i,len(rows),worst,h.getObjectiveValue(),fr,bound,round(h.getRunTime(),4),flush=True)
        if (not fr or i%8==0) and os.path.exists(file+'.stop'):break
    print('verified',price(h,rpc,rows,file),'integral projection',rpc.check(q))
    with open(file+'.point','w') as f:
        for x in np.flatnonzero(q>1e-7):
            print(x,*rpc.which[x],q[x],file=f)
    with open(file+'.cuts','w') as f:
        for a,b in rows:print(*a,-1,*b,file=f)
    rpc.close()

if __name__=='__main__':
    main(int(sys.argv[1]),int(sys.argv[2]),sys.argv[3],*map(int,sys.argv[4:]))
