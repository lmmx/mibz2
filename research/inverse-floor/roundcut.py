import struct
import hashlib
from pathlib import Path
root=Path("../../target/floor")
solution=bytearray((root/"pricecut.bin").read_bytes())
assert len(solution)==332363
stream=memoryview((root/"sandwich.bin").read_bytes())
matrix=[]
at=0
for i in range(431):
    block,m,lo,hi,fine,coarse,*_=struct.unpack_from("<9I",stream)
    stream=stream[36:]
    assert block==i and lo+m==hi
    terms=list(struct.iter_unpack("<3Ii",stream[:16*m]));stream=stream[16*m:]
    matrix.append((at,lo,fine,terms))
    at+=m
assert not stream and at==len(solution)

def score(a,lo,fine,t):
    m=solution[a:a+len(t)]
    assert all(x<=1 for x in m)
    for x,(_,child,right,bias) in enumerate(t):
        if child:assert not m[x] or m[child-1]
        if right:fine+=m[x]^m[right-1]
        fine+=bias*m[x]
    return lo+sum(m),fine

def check():
    moved,cuts=map(sum,zip(*(score(*a) for a in matrix)))
    print(moved,cuts)
    return moved,cuts

def close(budget):
    for i,(at,_,_,t) in enumerate(matrix):
        neighbors=[[] for _ in t]
        for x,(_,_,j,_) in enumerate(t):
            if j:
                neighbors[x].append(j-1)
                neighbors[j-1].append(x)
        for x in range(len(t)):
            y=x;add=[];delta=0
            while not solution[at+y] and len(add)<budget:
                add.append(y);solution[at+y]=1
                delta+=t[y][3]+sum(1-2*solution[at+j] for j in neighbors[y])
                if t[y][1]==0:break
                y=t[y][1]-1
            else:
                if not solution[at+y]:delta=1
            if delta<0:
                print(i,len(add),[t[j][0] for j in add],delta)
                return True
            for j in add:solution[at+j]=0
    return False
m,c=check()
assert m==1840644 and c==1482240
print("path found",close(1840650-m))
m,c=check()
print("witness",hashlib.sha256(solution).hexdigest())
(root/"rounded.bin").write_bytes(solution)
assert (m,c)==(1840650,1482239)
