"""Replay a split-key schedule and matching conditional packing certificate."""
from collections import Counter, defaultdict
from fractions import Fraction
import sys
from math import lcm
from hashlib import sha256
from pathlib import Path

import numpy as np


def normalize(stem,save):
    with open(stem+'.proof') as f:
        p=int(next(f))
        rows=[list(map(int,line.split())) for line in f]
    with open(stem+'.point') as f:
        pivot=next(list(map(int,r[1:3])) for r in map(str.split,f) if int(r[0])==p)
    with open(save+'.lb','w') as f:
        print(*pivot,file=f)
        for b in (0,1):
            q=[(Fraction(a,10**7).limit_denominator(1024),v) for z,a,*v in rows if z==b]
            scale=lcm(*(x.denominator for x,_ in q))
            for x,v in q:print(b,int(x*scale),*v,file=f)
    with open(stem+'.ub') as f,open(save+'.ub','w') as out:
        for i,w,n,s in map(str.split,f):print(w,n,file=out)


def load(mode):
    path=Path('../../target/floor/attributes.bin')
    assert sha256(path.read_bytes()).hexdigest()=='43c336bf899ee8e877221561ce9af6dadcb9a5489de995eca70ad85ac0604fdf'
    words=np.fromfile(path,dtype='<u4')
    U,A=[],[]
    p=0
    for i in range(431):
        for m in range(3):
            x,y,v=map(int,words[p:p+3])
            assert (x,y)==(i,m);p+=3
            a=words[p:p+6*v].reshape(-1,6);p+=6*v
            l=int(words[p]);p+=1
            e=words[p:p+2*l].reshape(-1,2);p+=2*l
            if m==mode or mode==3:
                A.extend((e+len(U)).tolist())
                U.extend(map(tuple,a[:,[0,2]].tolist()))
    assert p==len(words)
    return U,A


def check(stem,U,A,L):
    for i,j in A:assert U[i][0]>U[j][0] and U[i][1]<=U[j][1]
    print('nodes edges',len(U),len(A))
    with open(stem+'.ub') as f:
        S={tuple(map(int,row.split())) for row in f}
    adj=[[]for _ in U]
    for i,j in A:adj[i].append(j)
    by=defaultdict(list)
    for i,x in enumerate(U):by[x].append(i)
    earliest=[1]*len(U)
    masks={}
    edits=0
    for key in sorted(by,reverse=True):
        a=by[key]
        common=max(earliest[i] for i in a)
        if key not in S:
            for i in a:earliest[i]=common
        freq=Counter(earliest[i] for i in a)
        masks[key]=len(freq);edits+=len(a)-max(freq.values())
        for i in a:
            for j in adj[i]:earliest[j]=max(earliest[j],earliest[i]+1)
    assert all(earliest[i]<earliest[j] for i,j in A)
    assert max(earliest)<=L and S=={k for k in by if masks[k]>1}
    print('upper',len(S),max(earliest),'hist',sorted(Counter(masks.values()).items()),'changed',edits)
    tot,count=[0,0],[0,0]
    paid=[Counter(),Counter()]
    with open(stem+'.lb') as f:
        pivot=tuple(map(int,next(f).split()))
        for s in f:
            b,price,*ids=map(int,s.split())
            assert len(ids)==L and price>0 and all(0<=i<len(A) for i in ids)
            path=[A[x] for x in ids]
            need=set()
            for (_,x),(y,_) in zip(path,path[1:]):
                assert U[x]==U[y]
                if x!=y:need.add(U[x])
            assert need and S&need
            if b:assert pivot not in need
            need.discard(pivot)
            assert need
            tot[b]+=price;count[b]+=1
            for k in need:paid[b][k]+=price
    print('pivot',pivot)
    for b in (0,1):
        cap=max(paid[b].values());bound=b+(tot[b]+cap-1)//cap
        print('branch',b,'witnesses',count[b],'weight',tot[b],'load',cap,'bound',bound)
        assert bound==len(S)


if __name__=='__main__':
    if len(sys.argv)>1:normalize(sys.argv[1],'keys16')
    check('keys16',*load(0),16)
