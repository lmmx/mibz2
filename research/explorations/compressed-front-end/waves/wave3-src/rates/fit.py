import numpy as np,sys
def counts(f):
    D={}
    for l in open(f'count-{f}.txt'):
        c=l.split()
        if c[0]=='B':
            # name block taken bit max_len symbols looks idle ends odd odd17 quads lit d32 d64 d96 inner chunk strips rows kept
            k=int(c[2]); v=dict(taken=c[3],sym=int(c[6]),looks=int(c[7]),ends=int(c[9]),odd=int(c[10]),quads=int(c[12]),lit=int(c[13]),deep=int(c[14])+int(c[15])+int(c[16]),carry=int(c[17])+int(c[18]),strips=int(c[19]))
            D[k]=v
    return D
def sims(fn):
    S={}
    for l in open(fn):
        c=l.split()
        if len(c)>3 and c[2]=='SUM': S.setdefault(c[3],{})[int(c[1])]=[float(x) for x in c[4:9]]
    return S
F=['quads','ends','lit','strips']
def X(v): return [1]+[v[k] for k in F]
def fit(name,C,S,idx=0):
    ks=sorted(k for k in S if k in C); A=np.array([X(C[k]) for k in ks],float); y=np.array([S[k][idx] for k in ks])
    sc=A.max(0); w=np.linalg.lstsq(A/sc,y,rcond=None)[0]/sc
    loo=[]
    for i in range(len(ks)):
        m=np.arange(len(ks))!=i
        ww=np.linalg.lstsq(A[m]/sc,y[m],rcond=None)[0]/sc; loo.append(A[i]@ww-y[i])
    allk=[k for k in C if C[k]['taken']=='true']; P=np.array([X(C[k]) for k in allk],float)@w
    return y,P,np.sqrt(np.mean(np.square(loo))),w,ks
if __name__=='__main__':
    for f,fn in [a.split(':') for a in sys.argv[1:]]:
        C=counts(f); S=sims(fn); base=None
        n=[k for k in C if C[k]['taken']=='true']
        print(fn,'blocks simulated',len(next(iter(S.values()))),'of',len(n))
        for m,s in S.items():
            y,P,loo,w,ks=fit(m,C,s)
            if len(ks)<8: 
                print(f'{m:44s} mean of sample {y.mean()/1e3:7.1f} [{y.min()/1e3:.0f} {y.max()/1e3:.0f}]'); continue
            if base is None: base=(y,P)
            sl=np.mean([v[1] for v in s.values()])/1e3; mi=np.mean([v[2] for v in s.values()]); l1=np.mean([v[3] for v in s.values()])
            d=(y-base[0])/1e3
            print(f'{m:44s} sample {y.mean()/1e3:7.1f} file {P.mean()/1e3:7.1f} [5% {np.percentile(P,5)/1e3:.0f} 50% {np.percentile(P,50)/1e3:.0f} 95% {np.percentile(P,95)/1e3:.0f}] loo {loo/1e3:4.1f} | less {d.mean():7.1f} [{d.min():.0f} {d.max():.0f}] file {(P.mean()-base[1].mean())/1e3:7.1f} | slots {sl:.0f} misp {mi:.0f} l1 {l1:.0f}')
