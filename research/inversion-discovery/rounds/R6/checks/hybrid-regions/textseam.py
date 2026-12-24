import sys; import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools'); import blocks as B
s=0
for bid in map(int, sys.argv[1:]):
    b=B.load(bid); st,ln,by=b.runs(); thick=np.repeat(ln>16, ln); thick[b.p]=False
    tt=np.empty(b.n,bool); tt[b.sa]=thick  # tt[time]=thick?
    s+=int((tt!=np.roll(tt,-1)).sum())
print(s)
