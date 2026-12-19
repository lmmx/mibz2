import itertools
meas={'huff':{'A':1.0,'V1':.9859,'V2':.9966,'V3':.9979,'V4':1.0042,'V5':.9923,'V6':1.0061},
 'mtf':{'A':1.0,'V0':.9900,'V1':1.0810,'V3':1.0065,'V3b':1.0023,'V4':1.1016,'V13':1.0390,'V1234':1.1629}}
import re
pred={}
for l in open('research/explorations/core-projector/oos/PREDICTIONS.txt'):
    if l.startswith('#'):
        k=re.search(r'oos/(\w+)-(\w+)\.tsv',l); key=(k[1],k[2]); pred[key]={}
    else:
        a,c,r,_,cl=l.split(); pred[key][a]=(float(r),int(cl))
def spear(x,y):
    ks=list(x); rx={k:i for i,k in enumerate(sorted(ks,key=x.get))}; ry={k:i for i,k in enumerate(sorted(ks,key=y.get))}
    n=len(ks); return 1-6*sum((rx[k]-ry[k])**2 for k in ks)/(n*(n*n-1))
for (kern,cpu),p in sorted(pred.items()):
    m=meas[kern]; best=min(m,key=m.get)
    inv=[(a,b) for a,b in itertools.permutations(p,2) if p[a][1]<p[b][1] and m[a]>m[b]]
    mae=sum(abs(p[a][0]-m[a]) for a in p)/len(p)
    print(f"{kern}-{cpu}: best measured {best} in predicted class {p[best][1]}; class-separated pairs inverted: {inv or 'none'}; spearman {spear({a:p[a][0] for a in p},m):+.2f}; mean |ratio error| {mae:.3f}; predicted spread {max(v[0] for v in p.values())/min(v[0] for v in p.values())-1:.1%}, measured {max(m.values())/min(m.values())-1:.1%}")
