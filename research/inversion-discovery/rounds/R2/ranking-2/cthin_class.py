"""RANKING-2 skeptical re-credit of R1 lyndon C-thin (checker's greedy4 selection, s=5.5 arm, oracle selection).
Reports the word-class mix (literal / inline / long by forward return-word length) of the visits the greedy
oracle set removes, so the per-visit credit can be re-priced at the class prices instead of the 3.38 ns average.
Analysis oracle only (sa via B.tour). Usage: python3 cthin_class.py PC VV KC ids..."""
import sys; sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/rounds/R1/lyndon-cycle-splitting')
import numpy as np, blocks as B
from e4_thin_excision_ceiling import chains
PC=float(sys.argv[1]); VV=float(sys.argv[2]); KC=float(sys.argv[3]); s=5.5
tot=dict(lit=0.0,inl=0.0,lng=0.0,removed=0.0,groups=0,M=0,lsum=0.0,wsum=0.0)
for i in [int(x) for x in sys.argv[4:]]:
    b=B.load(i); st,ln,_=b.runs(); ret=b.open_retained(); tot['M']+=int(ret.sum())
    rows_t,t_t,lens=b.tour(ret); wl=np.zeros(b.n,np.int64); wl[rows_t]=lens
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
    C0=23.4+s*3.34; cov=np.zeros(b.n,bool)
    for gi in order:
        C=C0+PC*ell[gi]+KC*(w[gi]-1)
        if VV*rem[gi]*fr[gi]<=C: continue
        rr=R[bnd[gi]:bnd[gi+1]]; new=rr[~cov[rr]]
        if VV*len(new)*fr[gi]>C:
            cov[new]=True; f=fr[gi]; L_=wl[new]
            tot['lit']+=f*np.sum(L_==1); tot['inl']+=f*np.sum((L_>=2)&(L_<=16)); tot['lng']+=f*np.sum(L_>16)
            tot['removed']+=f*len(new); tot['groups']+=1; tot['lsum']+=ell[gi]; tot['wsum']+=w[gi]
    print(i, 'removed so far', round(tot['removed']), flush=True)
r=tot['removed']
print(f"removed {r:.0f} visits ({r/tot['M']:.4f} m) in {tot['groups']} groups; literal {tot['lit']/r:.3f} inline {tot['inl']/r:.3f} long {tot['lng']/r:.3f}")
print(f"chain steps per removed visit {tot['lsum']/r:.3f}; copies (w-1) per removed visit {(tot['wsum']-tot['groups'])/r:.4f}")
