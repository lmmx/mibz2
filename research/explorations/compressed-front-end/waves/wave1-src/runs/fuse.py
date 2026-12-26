import sys
sys.path.insert(0,'/tmp/cfe/wave1/runs')
import mix
from mix import *
def spill(regs):   # to the frame
    return [(1,[(STA,1,(),None),(STD,5,(r,),'M'+r)]) for r in regs]
def fill(regs): return [ld(r,'M'+r,lat=5) for r in regs]
HU=['buf','live','in','o','t0','t1']; FR=['low','q','w','after']
def fused(iters,k,seq,miss,pmiss,hot,oh):
    """seq: lookups per window, cycled; oh: registers spilled and refilled an iteration (each side)"""
    f=Front(); out=[]; nl=0; nk=0
    for i in range(iters):
        n=seq[i%len(seq)]
        if n:
            out+=fill(HU[:oh]); out+=sched_batch(pmiss,n); out+=spill(HU[:oh]); nk+=n
            out+=[alu('bk','o'),alu(None,'bk',p=P06)]
        out+=fill(FR[:min(oh,2)])
        out+=f.window(k,True,miss); nl+=k
        out+=spill(FR[:min(oh,2)])
    return out,nl,nk
if __name__=='__main__':
    # a block: 64,490 literals, 52,000 lookups = 0.806 lookups a literal
    for k,seq in ((8,(8,4,8,4,8)),(8,(8,8,4,8,4)),(12,(8,12,8,12,8)),(16,(12,12,16,12)),(8,(4,4,8,8,8)),(5,(4,))):
        for miss in (0,0.06):
            for pm in (0.0,0.3):
                for oh in (0,6):
                    mix.rnd.seed(3)
                    p,nl,nk=fused(60,k,seq,miss,pm,None,oh)
                    c=sim(p)
                    print(f"K {k:2} lookups {seq!s:18} miss/lit {miss:4} table L2 {pm} spilled {oh}: lookups/literal {nk/nl:.3f} slots/lit {slots(p)/nl:6.2f} cycles/literal {c/nl:6.2f}  -> block of 64,490 literals {c/nl*64.49:6.0f} k")
    # apart
    for miss in (0,0.06):
        mix.rnd.seed(3); f=Front(); p=sum((f.window(8,True,miss) for _ in range(60)),[]); a=sim(p)/480*64.49
        mix.rnd.seed(3); f=Front(); p=sum((f.window(1,False,miss) for _ in range(480)),[]); s=sim(p)/480*64.49
        q=sum((sched_batch(0.0) for _ in range(80)),[]); b=sim(q)/320*52.0
        q=sum((shipped_batch(0.0) for _ in range(80)),[]); d=sim(q)/320*51.3
        print(f"apart, miss {miss}: windowed front {a:.0f} k, shipped front {s:.0f} k; scheduled Huffman {b:.0f} k, shipped batches {d:.0f} k")
