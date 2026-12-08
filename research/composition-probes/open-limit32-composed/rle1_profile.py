import bz2, sys
data = bz2.decompress(open(sys.argv[1],'rb').read())
# bzip2 RLE1 encode (runs of 4..255 -> 4 bytes + count byte (len-4))
enc = bytearray(); runs=[]  # (pos in enc, extra)
i=0; n=len(data)
while i<n:
    c=data[i]; j=i
    while j<n and j-i<255 and data[j]==c: j+=1
    L=j-i
    if L>=4:
        runs.append((len(enc), L-4)); enc += bytes([c])*4 + bytes([L-4])
    else:
        enc += data[i:j]
    i=j
BS=899981
import collections
tot=collections.Counter()
nb=0; shifted=0
ri=0
for b0 in range(0,len(enc),BS):
    b1=min(len(enc),b0+BS); nblk=b1-b0
    rs=[]
    while ri<len(runs) and runs[ri][0]<b1:
        p,e=runs[ri]
        if p+5<=b1: rs.append((p-b0,e))
        ri+=1
    nb+=1
    if not rs: continue
    g=0; sh=0; first=rs[0][0]
    lit_moved_cur=0; lit_moved_min=0
    prev_end=first; gprev=0
    gs=[]
    for (p,e) in rs:
        lit = p-prev_end
        if gprev!=0: lit_moved_min+=lit
        g+=e-1; sh=max(sh,g); gs.append(g)
        prev_end=p+5; gprev=g
    tail=nblk-prev_end
    if gprev!=0: lit_moved_min+=tail
    # current algorithm
    if sh>0:
        shifted+=1
        cur = (nblk-first) + (nblk-first - 5*len(rs))  # shift move + compaction of all literals after first
    else:
        cur = lit_moved_min
    tot['n']+=nblk; tot['cur']+=cur; tot['min']+=lit_moved_min; tot['outplace']+=nblk-5*len(rs)
    tot['runs']+=len(rs); tot['shift']+=sh; tot['grown']+=g
    tot['fill']+=sum(4+e for _,e in rs)
print('blocks',nb,'shift>0 blocks',shifted)
for k,v in tot.items(): print(k, v)
