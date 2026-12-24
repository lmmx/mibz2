"""Greedy achievable selection of thin groups (oracle selection, acquisition of chains FREE, only
construct+seal 23.4 ns/group + s*3.34 steps charged): accept groups in decreasing rem_g if VV*new_rows > C."""
import sys; sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/rounds/R1/lyndon-cycle-splitting')
import numpy as np, blocks as B
from e4_thin_excision_ceiling import chains
PC=float(sys.argv[1]); VV=float(sys.argv[2]); KC=float(sys.argv[3]); L={0.0:0,5.5:0,11.0:0}; NW=dict(L); M=0; res={s:[0,0,0.0] for s in (0.0,5.5,11.0)}
for i in [int(x) for x in sys.argv[4:]]:
    b=B.load(i); st,ln,_=b.runs(); ret=b.open_retained(); M+=int(ret.sum())
    idx,ell,w,tun,marks=chains(b,(ln>=2)&(ln<=16))
    G=[];R=[]
    for g,l0,ww in marks:
        tot_=int(ww.sum()); base=np.repeat(l0,ww); off=np.arange(tot_)-np.repeat(np.cumsum(ww)-ww,ww)
        rows=base+off; keep=ret[rows]; G.append(np.repeat(g,ww)[keep]); R.append(rows[keep])
    G=np.concatenate(G); R=np.concatenate(R); ok=ell>=2
    sel=ok[G]; G=G[sel]; R=R[sel]
    o=np.argsort(G,kind='stable'); G=G[o]; R=R[o]
    bnd=np.searchsorted(G,np.arange(len(idx)+1))
    rem=np.diff(bnd); fr=(w-1)/w
    order=np.argsort(-(VV*rem*fr-PC*ell),kind='stable')
    for s in res:
        L0=PC*L[s]; NW0=NW[s]
        C0=23.4+s*3.34;  cov=np.zeros(b.n,bool); ng=0; nr=0
        for gi in order:
            C=C0+PC*ell[gi]+KC*(w[gi]-1)
            if VV*rem[gi]*fr[gi]<=C: continue
            rr=R[bnd[gi]:bnd[gi+1]]; new=rr[~cov[rr]]
            if VV*len(new)*fr[gi]>C:
                cov[new]=True; ng+=1; nr+=len(new)*fr[gi]; L[s]+=ell[gi]; NW[s]+=w[gi]
        NWb=NW[s]-NW0
        res[s][0]+=ng; res[s][1]+=nr; res[s][2]+=VV*nr-C0*ng-PC*L[s]+L0-KC*(NW[s]-NW0)
    print(i,[round(res[s][2]/1e6,3) for s in res],flush=True)
sc=26567581/M
for s,(g,r,net) in res.items():
    print(f"s={s}: greedy groups {g}, removed {r} = {r/M:.4f} m, net (chain charged) {net/1e6:.3f} ms(8blk) -> x233 {net*sc/1e6:.2f} ms (bar 8.05); sum l selected {L[s]} ({L[s]/r:.2f} steps/removed visit), sum w {NW[s]}")
