"""Check (ANALYSIS ONLY): oracle-SELECTIVE thin-group excision ceiling (changed premise vs width-uniform LIMIT).
Per thin group (2<=w<=16, l>=2): rem_g = Open-retained rows in G_1..G_l (own, not union); then select groups with
3.38*rem_g > C_g and count union of retained rows of selected groups. C_g = construct+seal 23.4 ns + s*steps,
steps per strip 3.34 (LIMIT 4 vs 16: 3.54M steps/1.06M strips), s in {0, 5.5, 11.0}."""
import sys; sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/rounds/R1/lyndon-cycle-splitting')
import numpy as np, blocks as B
from e4_thin_excision_ceiling import chains, union_rows
tot={}; M=0
for i in [int(x) for x in sys.argv[1:]]:
    b=B.load(i); st,ln,_=b.runs(); ret=b.open_retained(); m=int(ret.sum()); M+=m
    idx,ell,w,tun,marks=chains(b,(ln>=2)&(ln<=16))
    rem=np.zeros(len(idx),np.int64)
    for g,l0,ww in marks:
        tot_=int(ww.sum()); base=np.repeat(l0,ww); off=np.arange(tot_)-np.repeat(np.cumsum(ww)-ww,ww)
        np.add.at(rem, np.repeat(g,ww), ret[base+off].astype(np.int64))
    ok=ell>=2
    for s in (0.0,5.5,11.0):
        C=23.4+s*3.34
        keep=ok&(3.38*rem>C)
        U=union_rows(b.n,marks,keep); r=int((U&ret).sum())
        net=3.38*r-C*int(keep.sum())
        tot.setdefault(s,[0,0,0.0]); t=tot[s]; t[0]+=int(keep.sum()); t[1]+=r; t[2]+=net
    print(i,m,'groups',int(ok.sum()),'rem_g sum',int(rem[ok].sum()),'p50',int(np.median(rem[ok])),'p90',int(np.percentile(rem[ok],90)),flush=True)
for s,(g,r,net) in tot.items():
    scale=26567581/M
    print(f"s={s}: selected {g} groups, union removed {r} = {r/M:.4f} m, net {net/1e6:.3f} ms(8blk) -> x233 {net*scale/1e6:.2f} ms")
