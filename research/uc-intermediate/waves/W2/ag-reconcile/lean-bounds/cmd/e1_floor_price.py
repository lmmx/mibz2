"""Reconcile re-pricing of the checkpoint's floor-probe Cachegrind runs (own parser; independent of cg_parse.py).
Prices per run (ns):
  CKPT  : checkpoint formula  Ir/4*0.2048 + Bcm*3.65 + (D1m - LLm)*1.33 + LLm*4.45   (reads and writes alike)
  W2S   : W2 spi--check stream convention: Ir/4*0.2048 + Bcm*3.65 + (D1m-LLm)*0 (prefetched) + LLm*0.61 (L3-hit line, streams)
  IB    : issue + mispredict only
x1 ms = ns * 15.549 M runs (W2 x1 r)."""
import re, sys
O = "/tmp/claude-0/s/999598212557/scratchpad/lb-cg"
R = 1_596_718; RX1 = 15.549e6
jobs = [("read","kernel_read_floor"),("scatter","kernel_f_scatter"),("seqrow","kernel_seq_psi_row"),
        ("sample","kernel_sample_lookup"),("u64","kernel_packed_u64_scatter"),("single","kernel_packed_single_in"),
        ("lfst","kernel_lfst_seq"),("lfst","kernel_byte_hist_only")]
def parse(path, fn):
    ev=None; cur=False; tot=None
    for line in open(path):
        if line.startswith("events:"):
            ev=line.split()[1:]; tot=[0]*len(ev)
        elif line.startswith("fn="):
            cur = fn in line
        elif cur and line[:1].isdigit():
            p=line.split()
            if len(p)==len(ev)+1:
                for i in range(len(ev)): tot[i]+=int(p[i+1])
    return dict(zip(ev,tot))
print(f"{'kernel':28s} {'Ir/r':>6s} {'D1mr':>6s} {'D1mw':>6s} {'LLmr':>6s} {'LLmw':>6s} {'Bcm':>7s} | {'IB ns':>6s} {'CKPT ns':>7s} {'W2S ns':>6s} | {'IB ms':>6s} {'CKPT ms':>7s} {'W2S ms':>6s}")
res={}
for mode, fn in jobs:
    d=parse(f"{O}/cg-l2-{mode}.out", fn)
    g=lambda k: d.get(k,0)/R
    ir,d1r,d1w,llr,llw,bcm=g("Ir"),g("D1mr"),g("D1mw"),g("DLmr"),g("DLmw"),g("Bcm")
    ib=ir/4*0.2048+bcm*3.65
    ck=ib+max(0,d1r+d1w-llr-llw)*1.33+(llr+llw)*4.45
    w2=ib+(llr+llw)*0.61
    res[fn]=(ib,ck,w2)
    print(f"{fn:28s} {ir:6.2f} {d1r:6.3f} {d1w:6.3f} {llr:6.3f} {llw:6.3f} {bcm:7.4f} | {ib:6.2f} {ck:7.2f} {w2:6.2f} | {ib*RX1/1e6:6.1f} {ck*RX1/1e6:7.1f} {w2*RX1/1e6:6.1f}")
s=[sum(res[k][i] for k in ("kernel_lfst_seq","kernel_packed_u64_scatter")) for i in range(3)]
print(f"\nlfst_seq + packed_u64_scatter (checkpoint's '51.1 ms' sum): IB {s[0]*RX1/1e6:.1f}  CKPT {s[1]*RX1/1e6:.1f}  W2S {s[2]*RX1/1e6:.1f} ms x1")
s=[sum(res[k][i] for k in ("kernel_packed_u64_scatter","kernel_seq_psi_row")) for i in range(3)]
print(f"packed_u64_scatter + seq_psi_row (a non-redundant psi-at-run-start pipeline, still no target run id): IB {s[0]*RX1/1e6:.1f}  CKPT {s[1]*RX1/1e6:.1f}  W2S {s[2]*RX1/1e6:.1f} ms x1")
