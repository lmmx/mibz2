"""Refit the i9 m3 settled-walk per-block times with the extra regressors the 3-term fit cannot see."""
import numpy as np, glob, sys
R=glob.glob('/tmp/claude-0/s/981742047983/scratchpad/m3/x/run-*/m3/')[0]
rows=[l.rstrip('\n').split('\t') for l in open('/home/user/mibz2/research/cost-map/results/block-costs.tsv')]
hdr=rows[0]; bc=[dict(zip(hdr,map(float,r))) for r in rows[1:]]
opn=[b for b in bc if b['is_open']==1]
def load(name):
    t=[l.rstrip('\n').split('\t') for l in open(R+name)][1:]
    return np.array([[float(x) for x in r[2:]] for r in t]), [r[1] for r in t]
for name in ['default-w1.tsv','default-w10.tsv','jcc32-w1.tsv']:
    T,crc=load(name); assert len(T)==len(opn)==233,(len(T),len(opn))
    tmin=T.min(1)/1e3   # us per block
    f=lambda k: np.array([b[k] for b in opn])
    n=f('n'); m=f('m'); lg=f('long_spells'); r1=f('rle1_runs')
    def fit(cols,names,y):
        X=np.column_stack([np.ones(len(y))]+cols); c,res,_,_=np.linalg.lstsq(X,y,rcond=None)
        pred=X@c; ss=((y-pred)**2).sum(); r2=1-ss/((y-y.mean())**2).sum()
        # se
        s2=ss/(len(y)-X.shape[1]); se=np.sqrt(np.diag(s2*np.linalg.inv(X.T@X)))
        return ' '.join('%s=%.3f±%.3f'%(nm,ci,s) for nm,ci,s in zip(['icpt']+names,c,se))+'  R2=%.4f rmse=%.1fus'%(r2,np.sqrt(s2))
    print(name)
    print(' 3-term ',fit([m,lg,r1],['m','long','rle1'],tmin))
    print(' +n     ',fit([m,lg,r1,n],['m','long','rle1','n'],tmin))
    print(' corr(m,long)=%.3f corr(n,m)=%.3f  n range %d..%d'%(np.corrcoef(m,lg)[0,1],np.corrcoef(n,m)[0,1],n.min(),n.max()))
