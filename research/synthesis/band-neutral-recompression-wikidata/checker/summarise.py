import json, math, statistics as st, sys
cw = [json.loads(l) for l in open(sys.argv[1])]
rec = {(c['n'], c['runs']): c for c in cw}
for f in sys.argv[2:]:
    B = [json.loads(l) for l in open(f)]
    n = sum(b['n'] for b in B); r = sum(b['r'] for b in B)
    steps = sum(rec[(b['n'], b['r'])]['reducing_then_largest_cell'][0] for b in B)
    floor = sum(rec[(b['n'], b['r'])]['floor'] for b in B)
    Rl = [b['R'] / math.log2(b['n']) for b in B]; R = [b['R'] for b in B]
    print(f"== {f}: blocks {len(B)} n {n} r {r} capped {sum(b['capped'] for b in B)} recorded steps {steps} floor {floor}")
    print(f" R min/med/max {min(R)}/{st.median(R)}/{max(R)}; R/log2n min/med/max {min(Rl):.1f}/{st.median(Rl):.1f}/{max(Rl):.1f}; blocks R<=4l {sum(x<=4 for x in Rl)}, R>16l {sum(x>16 for x in Rl)}")
    print(f" block rounds total {sum(b['block_rounds'] for b in B)}, blocks with any {sum(b['block_rounds']>0 for b in B)}; fallbacks {sum(b['fallback'] for b in B)}")
    md = [b['max_d'] / b['d0'] for b in B]; mr = [b['max_d'] / b['r'] for b in B]
    print(f" d0/r min/max {min(b['d0']/b['r'] for b in B):.4f}/{max(b['d0']/b['r'] for b in B):.4f}; max d/d0 max {max(md):.4f}, blocks above d0 {sum(b['rounds_above_d0']>0 for b in B)}; max d/r max {max(mr):.4f}")
    sd = [b['sum_d'] / b['r'] for b in B]
    print(f" sum d/r min/med/max {min(sd):.1f}/{st.median(sd):.1f}/{max(sd):.1f}; pooled {sum(b['sum_d'] for b in B)/r:.1f}")
    P = sum(b['prods'] for b in B); r2 = sum(b['r2m1'] for b in B)
    print(f" prods {P} = {P/r:.3f} r; power {sum(b['power_prods'] for b in B)} cells {sum(b['cell_prods'] for b in B)}; sum(r2-1) {r2} = {r2/r:.3f} r; prods/(r2-1) {P/r2:.3f}; prods/recorded steps {P/steps:.3f}")
    mu = [b['min_mu'] for b in B if b['pair_rounds']]; mm = [b['median_mu'] for b in B if b['pair_rounds']]
    if mu: print(f" min mu min/med {min(mu):.6f}/{st.median(mu):.6f}; median mu min/med/max {min(mm):.5f}/{st.median(mm):.5f}/{max(mm):.5f}")
    print(f" min removed frac min/med {min(b['min_removed_frac'] for b in B):.6f}/{st.median(b['min_removed_frac'] for b in B):.6f}")
