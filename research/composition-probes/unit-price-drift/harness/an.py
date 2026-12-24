"""Per-unit stage prices of each lap file, against the first."""

import sys,numpy as np
S=['huff','mtf','inj','pass1','econ','elim','seal','wire','len','chase','emit','wcap','gap']
C=['syms','recs','m','strips','steps','bands','lens','out']
U={'huff':'syms','mtf':'recs','inj':'recs','pass1':'recs','econ':'strips','elim':'steps','seal':'bands','wire':'m','len':'bands','chase':'m','emit':'m','wcap':'recs'}
D={}
for f in sys.argv[1:]:
    z=np.loadtxt(f,dtype=np.int64); a=z[z[:,0]==0][:,1:]; a=a[(a[:,16]>0)&(a[:,21]>800000)]; D[f]=a
fs=list(D); A=D[fs[0]]
g=2.1  # tsc GHz
print('blocks',{f:len(D[f]) for f in fs}); 
print('counts/n',{c:[round(D[f][:,14+i].sum()/D[f][:,21].sum(),5) for f in fs] for i,c in enumerate(C)})
print('stage unit | per file: ns/unit, share% | unit-price ratio to first')
for i,s in enumerate(S):
    r=[]
    for f in fs:
        a=D[f]; t=a[:,i].sum()/g; u=a[:,14+C.index(U.get(s,'out'))].sum(); r.append((t/u,100*a[:,i].sum()/a[:,:13].sum(),t/a[:,21].sum()))
    print(f"{s:6}{U.get(s,'out'):7}"+' | '.join(f"{x:8.3f} {y:5.1f}% {z:6.4f}ns/B" for x,y,z in r)+' | '+' '.join(f"{x[0]/r[0][0]:.3f}" for x in r))
print('total ns/B',[round(D[f][:,:13].sum()/g/D[f][:,21].sum(),4) for f in fs])
