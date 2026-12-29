"""Re-fit the complete stage model family with a centred SVD, separate from analyze.py.

Use the archived rows. Match block identity, time unit and sampling statistic.
The standard errors below are ordinary least-squares diagnostics only. Related
blocks, resampling within a run and multiple models preclude a causal reading.
"""
from pathlib import Path
import csv,hashlib,io,json,sys,subprocess,tarfile
import numpy as np
A=Path(__file__).resolve().parent
CM=A.parent/'cost-map/results';D=A.parent/'distillate/results'
I=A/'inventory'
def rows(p):
    return csv.DictReader((l for l in p.open() if not l.startswith('#')),delimiter='\t')
def table(p):
    return {int(r['block']):r for r in rows(p) if r.get('is_open','1')=='1'}
def col(t,k):
    return np.array([float(t[i][k]) for i in block])
costs=table(CM/'block-costs.tsv')
times=table(CM/'stage-times-vm.tsv')
block=sorted(costs)
assert len(block)==233 and set(costs)==set(times)
predictors={k:col(costs,k) for k in costs[block[0]]}
predictors['rle1_extra']=predictors['rle1_extra_bytes']
chase={int(r['block']):r for r in rows(D/'footprint-233.tsv') if r['stage']=='chase'}
predictors['m*miss256']=predictors['m']*col(chase,'miss@256KiB')
p,=[r for r in rows(I/'bundles.tsv') if r['bundle']=='distillate-i9/run-20261218T105848Z.tar.gz']
raw=subprocess.check_output(['git','cat-file','blob',p['git_object']])
assert hashlib.sha256(raw).hexdigest()==p['sha256']
m3={}
with tarfile.open(fileobj=io.BytesIO(raw)) as t:
    for a in ('default-w1','jcc32-w1','default-w10','jcc32-w10'):
        obs=t.extractfile('run-20261218T105848Z/m3/'+a+'.tsv')
        fields=list(csv.reader(io.TextIOWrapper(obs),delimiter='\t'))
        by_block={int(x[0]):sorted(map(int,x[2:])) for x in fields[1:] if x}
        assert set(by_block)==set(costs)
        m3[a]=np.asarray([by_block[i] for i in block])/1000
        print('m3',a,m3[a].shape)
walk=table(D/'walktime-vm.tsv')
def yvals(stage):
    name=stage.split()[0]
    if name=='settled_walk':
        if 'VM' in stage:return col(walk,'min_us')
        a='jcc32-w1' if 'jcc32' in stage else 'default-w10' if '10T' in stage else 'default-w1'
        return m3[a][:,0 if 'min' in stage else m3[a].shape[1]//2]
    if name=='TOTAL':
        names='huffman_scan mtf_rle2 pass1 induction wiring chase_or_walk spelling rle1 crc'.split()
        return sum(col(times,n+'_med_us') for n in names)
    return col(times,name+'_med_us')
def fit(y,X):
    mx=X.mean(axis=0)
    B=X-mx
    weights,_,rank,_=np.linalg.lstsq(B,y-y.mean(),rcond=None)
    intercept=y.mean()-mx@weights
    beta=np.r_[intercept,weights]
    err=y-(X@weights+intercept)
    n=len(y)
    rmse=(err@err/n)**.5
    r2=1-err@err/np.sum((y-y.mean())**2)
    adj=1-(1-r2)*(n-1)/(n-rank-1)
    ivar=1/n+mx@np.linalg.pinv(B.T@B)@mx
    se=(ivar*(err@err)/(n-rank-1))**.5
    return beta,rank,r2,adj,rmse,se,err
def main():
    s=json.loads((CM/'analysis-summary.json').read_text())['stages']
    n=bad=0
    with (I/'regressions.tsv').open('w') as f:
        w=csv.writer(f,delimiter='\t',lineterminator='\n').writerow
        w('stage model n rank response_us intercept_us intercept_se_us r2 adjusted_r2 rmse_us slopes_ns max_absolute_beta_delta_us r2_delta result'.split())
        for stage,record in s.items():
            y=yvals(stage)
            if not np.isclose(record['mean_us'],y.mean()):print('mean differs',stage,record['mean_us'],y.mean())
            for name,m in record['models'].items():
                n+=1
                cols=[c for c in m['beta'] if c!='intercept']
                X=np.column_stack([predictors[c] for c in cols])
                beta,rank,r2,adj,rmse,se,err=fit(y,X)
                ref=np.array([m['beta'][k] for k in ['intercept',*cols]])
                same=(np.allclose(ref,beta,atol=1.e-6,rtol=1.e-4)
                    and np.allclose([m['r2'],m['adj_r2'],m['rmse_us']],[r2,adj,rmse],rtol=1.e-5,atol=1.e-7))
                if not same:
                    bad+=1
                    print('Review',stage,name,'max |beta| change',max(abs(ref-beta)),'R²',m['r2'],r2,'adjusted',m['adj_r2'],adj,'RMSE',m['rmse_us'],rmse)
                w([stage,name,len(y),rank,y.mean(),beta[0],se,r2,adj,rmse,' '.join(f'{k}={v*1000:.8g}' for k,v in zip(cols,beta[1:])),max(abs(ref-beta)),r2-m['r2'],'match' if same else 'review'])
    print(n,'models',bad,'outside numeric tolerance')
    if len(sys.argv)>1:
        observed=table(Path(sys.argv[1]))
        y=yvals('huffman_scan')
        X=predictors['huff_syms'][:,None]
        *_,residual=fit(y,X)
        print('Huffman residual association checks on original 233 rows')
        for k in ('wide','runs_of_selectors','packed_model','selectors','longest','bands_long'):
            z=col(observed,k) if k!='bands_long' else predictors['bands_long']
            r=np.corrcoef(z,residual)[0,1]
            r2=fit(y,np.column_stack((X,z)))[2]
            print(k,'correlation',r,'with added predictor R²',r2)
if __name__=='__main__':main()
