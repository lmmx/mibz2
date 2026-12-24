# which coordinates make Open's induced map have ~bands pieces? (block 1: bands 3204, final_nodes 3158)
import sys, numpy as np
sys.path.insert(0,'/home/user/mibz2/research/inversion-discovery/tools'); import blocks as B
sys.path.insert(0,'.'); import tourstats as TS
b=B.load(int(sys.argv[1]) if len(sys.argv)>1 else 1)
mask=b.open_retained(); H=TS.Hasher(b.T)
rows_t,t,lens=b.tour(mask)
lf=b.lf(); psi=b.psi()
nxt=np.roll(rows_t,-1)           # pi_R(x) for x=rows_t[j]
h1,h2=H.seg(t,lens); keys=np.stack([lens,h1,h2],1); _,inv=np.unique(keys,axis=0,return_inverse=True); inv=inv.ravel()
# last row of each word: psi^{k-1}(x) = LF(pi_R(x))
last=lf[nxt]
def pieces(dom_key, cod_key, label=True):
    # order domain elements by dom_key; codomain rank by cod_key among R
    o=np.argsort(dom_key,kind='stable')
    cod_sorted=np.sort(cod_key)
    g=np.searchsorted(cod_sorted, cod_key[o])
    c=g[1:]==g[:-1]+1
    if label: c&=inv[o][1:]==inv[o][:-1]
    return 1+int((~c).sum())
x=rows_t
print('row->row', pieces(x, nxt), 'unl', pieces(x,nxt,False))
print('LF(x)->row', pieces(lf[x], nxt), pieces(lf[x],nxt,False))
print('row->LF', pieces(x, lf[nxt]), pieces(x, lf[nxt],False))
print('LF->LF', pieces(lf[x], lf[nxt]), pieces(lf[x],lf[nxt],False))
print('psi(x)->row', pieces(psi[x], nxt), pieces(psi[x],nxt,False))
print('row->psi', pieces(x, psi[nxt]), pieces(x,psi[nxt],False))
# domain = first row after x (psi(x)), codomain = last row before return (LF(pi(x)))
print('psi(x)->LF(pi)', pieces(psi[x], last), pieces(psi[x], last, False))
