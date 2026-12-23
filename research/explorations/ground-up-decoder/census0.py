import bz, numpy as np, sys
data=open('/home/user/mibz2/corpora/wikidata.bz2','rb').read()
bl=bz.find_blocks(data)
sizes=[(bl[i+1] if i+1<len(bl) else len(data)*8)-b for i,b in enumerate(bl)]
big=[i for i,s in enumerate(sizes) if s>8*30000]
sample=big[::23][:10]
tot=dict(n=0,r=0,thick=0,thickrows=0,m=0)
for i in sample:
    b=bz.decode_block(data,bl[i]); L=b['L']; n=len(L)
    ch=np.flatnonzero(L[1:]!=L[:-1])+1
    st=np.concatenate(([0],ch)); ln=np.diff(np.concatenate((st,[n])))
    thick=ln>16
    tot['n']+=n; tot['r']+=len(ln); tot['thick']+=thick.sum(); tot['thickrows']+=ln[thick].sum(); tot['m']+=ln[~thick].sum()
    print(i,n,len(ln),thick.sum(),ln[~thick].sum()/n, len(b['tokens']))
print({k:v for k,v in tot.items()}, tot['m']/tot['n'], tot['r']/tot['n'])
