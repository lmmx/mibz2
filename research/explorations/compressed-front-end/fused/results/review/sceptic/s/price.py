import numpy as np, statistics as st
W='/home/user/mibz2/target/'; J=W+'cfe-wt4/research/explorations/compressed-front-end/join/results/'
def rd(p):
    d={}
    for x in open(p).read().splitlines()[1:]:
        f=x.split('\t'); d.setdefault(f[0],{})[f[1]]=[float(v) for v in f[2:]]
    return d
S=rd(J+'S/model.tsv'); S3=rd(J+'rc2/warm3/S/model.tsv')
F=rd(W+'cfe-fused/meter/FIN/model.tsv'); F3=rd(W+'cfe-fused/meter3/FIN/model.tsv'); A=rd(W+'cfe-fused/meter/FINA/model.tsv')
P=rd(W+'cfe-fused/meter/FUSED/model.tsv')
B={s:[list(map(int,l.split())) for l in open(W+f'cfe-join-meter/lists/{s}.blocks')] for s in('wikidata','h06')}
stages='12345678'
def tot(d,p,of=stages): return sum(d[p][k][0] for k in of if k in d[p])
def diffs(a,b,s,of=stages):
    ps=[p for p in a if p.startswith(s+'/') and p in b]
    return ps,np.array([(tot(a,p,of)-tot(b,p,of))/2e3 for p in ps])
def X(s,ps,cols): return np.array([np.mean([[B[s][int(v)][c] for c in cols] for v in p.split('/')[1].split('+')],0) for p in ps])
def fits(s,ps,y):
    full=np.array([[r[4],r[3]] for r in B[s] if r[5]>=65536],float); out=[]
    x=X(s,ps,[4,3])
    for c in ([0],[1],[0,1]):
        k,*_=np.linalg.lstsq(np.c_[np.ones(len(y)),x[:,c]],y,rcond=None); pred=k[0]+full[:,c]@k[1:]
        out.append((pred.mean(),st.median(pred),(pred<600).sum(),len(pred)))
    return out
for n,a,b in(('S-FIN 1w',S,F),('S-FIN 3w',S3,F3),('S-FUSED 1w',S,P),('FINA-FIN',A,F)):
    for s in('wikidata','h06'):
        ps,y=diffs(a,b,s)
        if len(y)==0: continue
        print(n,s,len(y),'mean %.1f median %.1f min %.0f max %.0f'%(y.mean(),np.median(y),y.min(),y.max()),'pairs',sorted(round(v) for v in y) if s=='wikidata' else '')
        print('   fits lits/syms/both (mean, median, <600, n):',[tuple(round(float(v),1) for v in f) for f in fits(s,ps,y)])
        print('   stages new-old:',{k:round(-float(np.mean([a[p][k][0]-b[p][k][0] for p in ps if k in a[p] and k in b[p]]))/2e3,1) for k in stages}, 'wiring misp', round(float(np.mean([b[p]['4'][3]-a[p]['4'][3] for p in ps]))/2e3,2),'instr',round(float(np.mean([b[p]['4'][1]-a[p]['4'][1] for p in ps]))/2e3,1))
    if n=='FINA-FIN':
        ps,y=diffs(a,b,'wikidata','12'); print('   stages 1,2 only',y.mean(),[round(float(f[0]),1) for f in fits('wikidata',ps,y)])
print([ (i,r) for i,r in enumerate(B['wikidata']) if r[5]>=65536 and r[4]>140000][:20])
print('tree digest in FIN source', open(W+'cfe-fused/meter/FIN/source.txt').readline())
t=0.0185
for k in(740,730,721,719): print(k,'ms',k*t,'half %.3f 3q %.3f all %.3f'%tuple(1-q*k*t/125.77 for q in(.5,.75,1)))
