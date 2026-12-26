import sys
sys.path.insert(0,'/tmp/cfe/wave1/runs')
import mix
from fuse import *
for k,seq in ((5,(4,)),(6,(4,4,4,4,8)),(8,(8,4,8,4,8)),(10,(8,)),(12,(12,8,8,12,8))):
    for miss,pm,oh in ((0.06,0.0,0),(0.06,0.15,0),(0.06,0.15,3),(0.06,0.15,6)):
        r=[]
        for seed in (3,4,5):
            mix.rnd.seed(seed); p,nl,nk=fused(480//k,k,seq,miss,pm,None,oh); r.append(sim(p)/nl)
        c=sum(r)/3
        print(f"K {k:2} lookups {seq!s:18} table L2 {pm} spilled {oh}: lookups/literal {nk/nl:.3f} slots/lit {slots(p)/nl:6.2f} cycles/literal {c:6.2f} -> block {c*64.49:5.0f} k")
r=[];s=[];b=[]
for seed in (3,4,5):
    mix.rnd.seed(seed); f=Front(); p=sum((f.window(8,True,.06) for _ in range(60)),[]); r.append(sim(p)/480*64.49)
    mix.rnd.seed(seed); f=Front(); p=sum((f.window(1,False,.06) for _ in range(480)),[]); s.append(sim(p)/480*64.49)
    mix.rnd.seed(seed); q=sum((sched_batch(0.0) for _ in range(80)),[]); b.append(sim(q)/320*52.0)
print('apart: windowed',sum(r)/3,'shipped front',sum(s)/3,'scheduled Huffman',sum(b)/3)
