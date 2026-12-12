"""Checked logical resize ledger for D and the registered 3acd4f7f local emulator.
Usage: python3 initialization.py ../../target/floor/truth.bin
"""
import csv,re,sys,struct
from pathlib import Path
from collections import deque
here=Path(__file__).resolve().parent
data=[]
with open(sys.argv[1],'rb') as f:
    for x in csv.DictReader(open(here/'scars.tsv'),delimiter='\t'):
        marker=struct.unpack('<I',f.read(4))[0]
        n=int(x['n']);raw=f.read(n)
        assert marker<n and len(raw)==n
        total=peak=cnt=0
        for h in re.finditer(rb'(.)\1\1\1(.)',raw,re.S):
            total+=h[2][0]-1
            peak=max(peak,total)
            cnt+=1
        assert cnt==int(x['edits']) and n+total==int(x['end'])
        data.append((n,total,peak))
    assert not f.read() and len(data)==431
data*=4
def groups(batch):
    i=0
    while i<len(data):
        j=i+1;n=data[i][0]
        while batch and j<len(data) and n<450000:
            n+=data[j][0]
            j+=1
        yield data[i:j]
        i=j
def replay(w,batch,direct=True,retain=False,clear=False,width=32):
    # st[r] preserves the channel order, also across a partial final rotation.
    st=[deque([0,0]) for _ in range(w)] if w else [deque([0])]
    tmp=[0]*max(1,w)
    blocks=list(groups(batch))
    for turn in range(16):
        grow=shrink=fresh=0
        for j,G in enumerate(blocks):
            i=j%len(st)
            b=st[i].popleft()
            if (clear and len(G)!=1) or not direct:
                shrink+=b;b=0
            d=0
            for n,delta,peak in G:
                if not direct:
                    # Unrle appends true data; the initialized temporary has its
                    # independent size and only a 32-byte overrun allowance.
                    t=tmp[i];fresh+=max(n+32-t,0);tmp[i]=n
                    b+=n+delta
                    continue
                start=d+n+width
                end=start+peak
                d+=n+delta
                if retain:
                    grow+=max(0,end-b)
                    b=max(b,end)
                else:
                    grow+=max(0,start-b)+peak
                    shrink+=max(0,b-start)+end-d
                    b=d
            st[i].append(b)
        yield turn,len(blocks),grow,shrink,fresh
def audit():
    seen=set()
    for line in open(here/'retained.log'):
        if not line.startswith('usage '):continue
        m,w,n,up,down,*_=map(int,line.split()[1:])
        q=list(replay(w,m<6,True,m%2,False,4127 if 2<=m<6 else 32))[-1]
        assert q[1:4]==(n,up,down),(line,q)
        seen.add((w,m))
    assert len(seen)==16
audit()
print('arm\tworkers\tturn\tgroups\toutput_init\ttemp_init')
for key,w,group,direct in [('R',9,0,0),('B',9,0,0),('I',9,0,0),('G',9,1,0),('C',9,0,1),('P',9,1,1),('F',5,1,1),('S',7,1,1)]:
    for turn,n,up,down,tmp in replay(w,group,direct,False,True):
        if turn<=12:print(key,w,turn,n,up,tmp,sep='\t')
