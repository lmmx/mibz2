import rows as Q, json, math, sys
rows_=[list(map(int,l.split())) for l in open('/home/user/mibz2/target/cfe/wikidata.blocks')]
h=[list(map(int,l.split())) for l in open('/home/user/mibz2/target/cfe/h06.blocks')]
full=[r for r in rows_ if r[5]>=65536]; fh=[r for r in h if r[5]>=65536]
R,F=Q.R,Q.F
def solve(A,y):
    n=len(A[0]);M=[[sum(a[i]*a[j] for a in A) for j in range(n)]+[sum(a[i]*b for a,b in zip(A,y))] for i in range(n)]
    for i in range(n):
        p=max(range(i,n),key=lambda k:abs(M[k][i]));M[i],M[p]=M[p],M[i]
        for k in range(n):
            if k!=i:
                f=M[k][i]/M[i][i];M[k]=[a-f*b for a,b in zip(M[k],M[i])]
    return [M[i][n]/M[i][i] for i in range(n)]
def fit(a,b,names,f):
    A=[];y=[]
    for s,p in names:
        T={'wikidata':rows_,'h06':h}[s]
        i,j=map(int,p.split('+'))
        A.append([u+v for u,v in zip(f(T[i]),f(T[j]))]); y.append((Q.tot(a[s][p])-Q.tot(b[s][p]))/1e3)
    c=solve(A,y); res=[yy-sum(u*v for u,v in zip(c,aa)) for aa,yy in zip(A,y)]
    return c,res
def ap(c,f,bl): return sum(sum(u*v for u,v in zip(c,f(r))) for r in bl)/len(bl)
fs={'lits':lambda r:[1,r[4]/1e3],'syms':lambda r:[1,r[3]/1e3],'lits+syms':lambda r:[1,r[3]/1e3,r[4]/1e3],'prop lits':lambda r:[r[4]/1e3],'prop syms':lambda r:[r[3]/1e3], 'l+s+sel':lambda r:[1,r[3]/1e3,r[4]/1e3,r[6]/1e3]}
def go(an,bn,A,B):
    print('==',an,bn)
    ws=[('wikidata',p) for p in A['wikidata'] if p in B['wikidata']]
    hs=[('h06',p) for p in A.get('h06',{}) if p in B.get('h06',{})]
    sm=[Q.tot(A['wikidata'][p])-Q.tot(B['wikidata'][p]) for _,p in ws]
    print(' plain mean',sum(sm)/2e3/len(sm))
    for n,f in fs.items():
        c,res=fit(A,B,ws,f)
        # leave one out
        loo=[ap(fit(A,B,[w for w in ws if w!=x],f)[0],f,full) for x in ws]
        print(f"  {n:10} coef {[round(x,3) for x in c]} file mean {ap(c,f,full):.1f} rms/pair {math.sqrt(sum(r*r for r in res)/len(res)):.1f} loo {min(loo):.1f}..{max(loo):.1f}", f"h06 predicted {ap(c,f,fh):.0f}")
S1=Q.rd(R+'S/model.tsv');F1=Q.rd(F+'meter/FUSED/model.tsv');A1=Q.rd(F+'meter/ALONE/model.tsv');S3=Q.rd(R+'rc2/warm3/S/model.tsv');F3=Q.rd(F+'meter3/FUSED/model.tsv')
go('S1','FUSED1',S1,F1);go('S3','FUSED3',S3,F3);go('S1','ALONE1',S1,A1);go('ALONE1','FUSED1',A1,F1)
import os,statistics
FN=Q.rd(F+'meter/FIN/model.tsv'); go('S1','FIN1',S1,FN)
f=fs['lits+syms']; c,_=fit(S1,FN,[('wikidata',p) for p in S1['wikidata']],f)
v=sorted(sum(a*b for a,b in zip(c,f(r))) for r in full)
print('predicted a block: median %.0f, mean %.0f, quartiles %.0f %.0f, under 600: %d of %d'%(statistics.median(v),sum(v)/len(v),v[58],v[174],sum(x<600 for x in v),len(v)))
ps=sorted((Q.tot(S1['wikidata'][p])-Q.tot(FN['wikidata'][p]))/2e3 for p in FN['wikidata']); print('pairs',[round(x) for x in ps],'median',round(statistics.median(ps)))
c,_=fit(S1,FN,[('h06',p) for p in FN['h06']],f); hf=fh; print('h06 file mean',ap(c,f,fh),len(fh),'sample',sum(Q.tot(S1['h06'][p])-Q.tot(FN['h06'][p]) for p in FN['h06'])/2e3/len(FN['h06']))
i='h06'; print('h06 lits', sum(r[4] for r in fh)/len(fh))
tot=sum(Q.tot(S1['wikidata'][p]) for p in FN['wikidata'])/2e3/15
# shipped per block at file mean
c2,_=fit(S1,{'wikidata':{p:{1:{'cycles':0}} for p in FN['wikidata']}},[('wikidata',p) for p in FN['wikidata']],f); print('shipped file mean',ap(c2,f,full))
A2=Q.rd(F+'meter/FINA/model.tsv'); go('FINA','FIN',A2,FN)
FN3=Q.rd(F+'meter3/FIN/model.tsv'); go('S3','FIN3',S3,FN3)
def fe(a,s,p): return {1:{'cycles':a[s][p][1]['cycles']+a[s][p][2]['cycles']}}
X={'wikidata':{p:fe(A2,'wikidata',p) for p in A2['wikidata']}};Y={'wikidata':{p:fe(FN,'wikidata',p) for p in FN['wikidata']}}
go('loop, front end only',' ',X,Y)
