import json, sys
rs = [json.loads(l) for l in open(sys.argv[1] if len(sys.argv) > 1 else 'census1.jsonl')]
fit = {53, 101, 137, 165}
def agg(sel, name):
    R = [r for r in rs if sel(r)]
    S = lambda k: sum(r[k] for r in R)
    z = S('z_ge64')
    print(f"{name}: blocks {[r['id'] for r in R]} n {S('n'):,} m {S('m'):,} r {S('r'):,}")
    print(f"  phrases>=64 {z:,} bytes {S('bytes_ge64'):,} ({S('bytes_ge64')/S('n'):.3f} n) groups {S('groups'):,}; visits inside (groups) "
          f"{S('skip_short')+S('skip_long'):,} = {(S('skip_short')+S('skip_long'))/S('m'):.3f} m (long {S('skip_long'):,}); per-phrase sum {S('vin_sum'):,}")
    ev = S('end_valid')
    print(f"  end row isa[e]: run head {S('end_head')/ev:.3f}, run tail {S('end_tail')/ev:.3f}, head or tail {S('end_head_or_tail')/ev:.3f}, "
          f"retained {S('end_retained')/ev:.3f}; resume at a visit start {S('resume_at_visit_start')/ev:.3f}")
    print(f"  continuation rows isa[e], isa[q+len] (same L byte): consecutive c-occurrences {S('end_crank_adj')/ev:.3f} "
          f"(of which across a run boundary = head/tail {S('end_crank_adj_headtail')/ev:.3f}); c-rank distance <= 4 {S('end_crank_le4')/ev:.3f}")
    print(f"  Open lane split: source fully executed before target decision {S('ready_exec')/z:.3f} (visits {S('ready_exec_visits')/S('vin_sum'):.3f}); "
          f"in finished segments {S('ready_fin')/z:.3f} (visits {S('ready_fin_visits')/S('vin_sum'):.3f}); same segment & earlier {S('same_seg_earlier')/z:.3f}")
    print(f"  source distance <= 32 KiB {S('dist_le_32k')/z:.3f}, <= 256 KiB {S('dist_le_256k')/z:.3f}; median dist per block {[r['dist_med'] for r in R]}; "
          f"median segment length (visits) {[r['seg_len_med'] for r in R]}")
    hl = [sum(r['hist_len'][k] for r in R) for k in range(6)]
    hv = [sum(r['hist_vin'][k] for r in R) for k in range(9)]
    print(f"  length hist [64,128,256,512,1K,4K,inf): {hl} ({[round(x/z,3) for x in hl]})")
    print(f"  visits-inside hist [0,1,2,4,8,16,32,64,128,inf): {hv} ({[round(x/z,3) for x in hv]})")
    print(f"  mean length {S('bytes_ge64')/z:.1f} B, mean visits inside {S('vin_sum')/z:.2f}")
agg(lambda r: True, 'ALL8'); agg(lambda r: r['id'] in fit, 'FIT'); agg(lambda r: r['id'] not in fit, 'HELD')
