import json,sys
from math import log,exp
from statistics import mean,stdev
S={'head','head48','base48'}; F={'base','basecopy','base32','head32'}
def go(files,S,F):
    d=[]
    for f in files:
        by={}
        for l in open(f):
            r=json.loads(l); by.setdefault(r['round'],{})[r['arm']]=log(r['wall'])
        for v in by.values():
            s=[v[a] for a in v if a in S]; q=[v[a] for a in v if a in F]
            if s and q: d.append(mean(s)-mean(q))
    d.sort(); n=len(d); k=n//10; t=d[k:n-k]; w=[min(max(x,d[k]),d[n-k-1]) for x in d]
    se=stdev(w)/(0.8*n**.5); m=mean(t)
    return f"n={n} {100*(exp(m)-1):+.2f}% [{100*(exp(m-1.96*se)-1):+.2f}, {100*(exp(m+1.96*se)-1):+.2f}]"
fs=sys.argv[1:]
print('new alignment over old, all builds   ',go(fs,S,F))
print('same, 0.5.41 code only               ',go(fs,{'base48'},{'base','basecopy','base32'}))
print('same, 0.5.42 code only               ',go(fs,{'head','head48'},{'head32'}) if any('head32' in open(f).read() for f in fs) else '')
print('0.5.42 over 0.5.41, both old alignment',go(fs,{'head32'},{'base','basecopy','base32'}) if any('head32' in open(f).read() for f in fs) else '')
print('0.5.42 over 0.5.41, both new alignment',go(fs,{'head','head48'},{'base48'}))
