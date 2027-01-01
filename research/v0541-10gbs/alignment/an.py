import json,sys
from math import log,exp
from statistics import mean,stdev,median
R=[json.loads(l) for l in open(sys.argv[1])]
ref=sys.argv[2]; key=sys.argv[3] if len(sys.argv)>3 else 'cpu'
assert len({r['hash'] for r in R})==1
by={}
for r in R: by.setdefault(r['arm'],{})[r['round']]=r[key]
for a in by:
    d=sorted(log(by[a][i]/by[ref][i]) for i in by[a] if i in by[ref])
    n=len(d); t=d[n//10:n-n//10]
    # 10% trimmed mean, winsorised se
    w=[min(max(x,d[n//10]),d[n-n//10-1]) for x in d]
    se=(stdev(w)/(0.8*n**.5)) if n>1 and a!=ref else 0
    m=mean(t)
    print(f"{a:9s} n={n} {100*(exp(m)-1):+.2f}% [{100*(exp(m-1.96*se)-1):+.2f}, {100*(exp(m+1.96*se)-1):+.2f}]  median {median(by[a].values()):.4f}")
