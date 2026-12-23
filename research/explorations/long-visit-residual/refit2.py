import numpy as np, glob, itertools
res=np.load('/tmp/claude-0/s/981742047983/scratchpad/work/feat_wd.npy',allow_pickle=True)
R=glob.glob('/tmp/claude-0/s/981742047983/scratchpad/m3/x/run-*/m3/')[0]
rows=[l.rstrip('\n').split('\t') for l in open('/home/user/mibz2/research/cost-map/results/block-costs.tsv')]
hdr=rows[0]; bc=[dict(zip(hdr,map(float,r))) for r in rows[1:]]; opn=[b for b in bc if b['is_open']==1]
F={}
def col(k,fn):
    F[k]=np.array([fn(r,b) for r,b in zip(res,opn)],float)
col('m',lambda r,b:b['m']); col('rle1',lambda r,b:b['rle1_runs'])
col('long',lambda r,b:(r['lens']>16).sum())
col('longB',lambda r,b:r['lens'][r['lens']>16].sum())
col('inl',lambda r,b:((r['lens']>1)&(r['lens']<=16)).sum())
col('inlB',lambda r,b:r['lens'][(r['lens']>1)&(r['lens']<=16)].sum())
col('lit',lambda r,b:(r['lens']==1).sum())
def trans(r,b):
    c=(r['lens']>16).astype(np.int8); return (c[1:]!=c[:-1]).sum()
col('trans',trans)
col('dist',lambda r,b:r['nlong_distinct'])
for lo,hi,nm in [(17,32,'L17'),(33,64,'L33'),(65,128,'L65'),(129,256,'L129'),(257,10**9,'L257')]:
    col(nm,lambda r,b,lo=lo,hi=hi:((r['lens']>=lo)&(r['lens']<=hi)).sum())
def load(name):
    t=[l.rstrip('\n').split('\t') for l in open(R+name)][1:]
    return np.array([[float(x) for x in r[2:]] for r in t])
def fit(names,y,show=True):
    X=np.column_stack([np.ones(len(y))]+[F[k] for k in names]); c=np.linalg.lstsq(X,y,rcond=None)[0]
    pred=X@c; ss=((y-pred)**2).sum(); s2=ss/(len(y)-X.shape[1]); se=np.sqrt(np.diag(s2*np.linalg.inv(X.T@X)))
    # leave-one-out rmse
    H=X@np.linalg.inv(X.T@X)@X.T; loo=np.sqrt((((y-pred)/(1-np.diag(H)))**2).mean())
    if show: print('  '+' '.join('%s=%.2f±%.2f'%(k,ci*1e3,s*1e3) for k,ci,s in zip(['icpt']+names,c,se))+'  [ns/unit; icpt ns] R2=%.4f loo=%.1fus'%(1-ss/((y-y.mean())**2).sum(),loo))
    return c,se
print('corr matrix (m,long,longB,trans,inl,dist):')
ks=['m','long','longB','trans','inl','dist']; print(np.round(np.corrcoef([F[k] for k in ks]),3))
for name in ['default-w1.tsv','jcc32-w1.tsv','default-w10.tsv']:
    y=load(name).min(1)/1e3
    print(name)
    fit(['m','long','rle1'],y)
    fit(['m','long','rle1','longB'],y)
    fit(['m','long','rle1','trans'],y)
    fit(['m','long','rle1','longB','trans'],y)
    fit(['m','inl','lit','long','rle1','longB','trans'],y)
    fit(['m','rle1','L17','L33','L65','L129','L257'],y)
