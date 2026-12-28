import csv,sys,json,math
R='/home/user/mibz2/target/cfe-wt4/research/explorations/compressed-front-end/join/results/'
F='/home/user/mibz2/target/cfe-fused/'
N=["none","huffman","front","constructor","wiring","edit","walk","finish","pool","inverse"]
def rd(p):
    t={}
    for r in csv.DictReader(open(p),delimiter='\t'):
        k=r['set/pair']; s,p=k.split('/')
        n=int(r['stage'])
        t.setdefault(s,{}).setdefault(p,{})[n]={a:int(b) for a,b in r.items() if a not in('set/pair','stage')}
    return t
def tot(e,c='cycles',lo=0): return sum(v[c] for k,v in e.items() if lo<=k<lo+100)
def mean(x): return sum(x)/len(x)
def sd(x): m=mean(x); return math.sqrt(sum((a-m)**2 for a in x)/(len(x)-1))
if __name__=='__main__':
    sets={'S1':R+'S/model.tsv','S3':R+'rc2/warm3/S/model.tsv','FUSED1':F+'meter/FUSED/model.tsv','ALONE1':F+'meter/ALONE/model.tsv','FUSED3':F+'meter3/FUSED/model.tsv','FB3':F+'meter3/FUSEDB/model.tsv','FL3':F+'meter3/FUSEDL/model.tsv','B3':R+'rc2/warm3/B/model.tsv','L3':R+'rc2/warm3/L/model.tsv','J1':R+'J1/model.tsv'}
    import os
    for n,p in (('FIN1',F+'meter/FIN/model.tsv'),('FINA1',F+'meter/FINA/model.tsv'),('FIN3',F+'meter3/FIN/model.tsv'),('FINB3',F+'meter3/FINB/model.tsv'),('FINL3',F+'meter3/FINL/model.tsv')):
        if os.path.exists(p): sets[n]=p
    D={k:rd(p) for k,p in sets.items()}
    for a,b in (('S1','FUSED1'),('S1','ALONE1'),('ALONE1','FUSED1'),('S3','FUSED3'),('S3','B3'),('FUSED3','FB3'),('S3','L3'),('FUSED3','FL3'),('S1','FIN1'),('S1','FINA1'),('FINA1','FIN1'),('S3','FIN3'),('FIN3','FINB3'),('FIN3','FINL3'),('FUSED1','FIN1'),('FUSED3','FIN3')):
        if a not in D or b not in D: continue
        for s in ('wikidata','h06'):
            ps=[p for p in D[a].get(s,{}) if p in D[b].get(s,{})]
            if not ps: continue
            g=lambda A,p:tot(D[A][s][p])/2e3
            d=[g(a,p)-g(b,p) for p in ps]
            st={N[n]:round(mean([(D[a][s][p].get(n,{'cycles':0})['cycles']-D[b][s][p].get(n,{'cycles':0})['cycles'])/2e3 for p in ps]),1) for n in range(10)}
            print(f"{a}-{b} {s} n={len(ps)} {mean([g(a,p) for p in ps]):.1f} {mean([g(b,p) for p in ps]):.1f} saved {mean(d):.1f} se {sd(d)/math.sqrt(len(d)):.1f} min {min(d):.1f} max {max(d):.1f}",st)
