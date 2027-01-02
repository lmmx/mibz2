"""How often the frozen rule calls an exactly level change a primary LOSS, pooled and with each layout."""
import sys,random,math
from pathlib import Path
H=Path(__file__).resolve().parent; sys.path[:0]=[str(H/'i9'),str(H.parents[2]/'bench')]
import score,primary_tradeoff as pt
from statistics import fmean,stdev
r=random.Random(5)
def iv(c,h=score.T95):
    m=fmean(c);d=h*stdev(c)/math.sqrt(6);return math.exp(m),math.exp(m-d),math.exp(m+d)
n=20000;bad={'pooled':0,'any':0}
for _ in range(n):
    V={'pooled':[],'D':[],'J':[]}
    for s in('wikidata','text'):
        for t in(1,4,10):
            d=[r.gauss(0,.005) for _ in range(6)];j=[r.gauss(0,.005) for _ in range(6)]
            for v,c in(('D',d),('J',j),('pooled',[(a+b)/2 for a,b in zip(d,j)])): V[v].append(dict(zip(('corpus','threads','point','lo','hi'),(s,t,*iv(c)))))
    o={v:pt.assess(c)[0]=='owner' for v,c in V.items()}
    bad['pooled']+=o['pooled'];bad['any']+=any(o.values())
print({k:v/n for k,v in bad.items()})
