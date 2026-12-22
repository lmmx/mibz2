"""Decompose the marginal LONG visit from probe output (per-run shares; the VM drifts between runs)."""
import sys, glob, numpy as np, collections
def load(f):
    d = collections.defaultdict(dict)
    for l in open(f):
        if l.startswith('B\t'):
            _, bi, st, ns, codes, vis, out = l.rstrip().split('\t'); d[st][int(bi)] = (int(ns), int(codes), int(vis), int(out))
    return d
def tot(d, st): return sum(v[0] for v in d[st].values())
def row(d):
    T = {k: tot(d, k) / 1e6 for k in d}
    L = sum(v[2] for v in d['real'].values()); S = sum(v[1] for v in d['short'].values())
    M = (T['real'] - T['short']) * 1e6 / L; ts = T['short'] * 1e6 / S
    r = dict(M_ns=M, ts_ns=ts, M_over_ts=M / ts, real_ms=T['real'])
    for k, lab in [('long', 'C'), ('sorted', 'B_sorted'), ('per', 'B_per'), ('hot', 'S_hot'), ('clamp16', 'Y_clamp16'), ('fix64', 'Y_fix64'), ('per64', 'per64'), ('sorted64', 'sorted64')]:
        if k == 'long': r['C/M'] = (T['long'] * 1e6 / L) / M
        elif k in ('per64', 'sorted64'): r[lab + '_left/M'] = ((T[k] - T['short']) * 1e6 / L) / M
        else: r[lab + '/M'] = ((T['real'] - T[k]) * 1e6 / L) / M
    r['sh_head16/sh_head'] = T['sh16_head'] / T['sh_head']
    return r
if __name__ == '__main__':
  for tag in sys.argv[1:]:
      fs = sorted(glob.glob(f'/tmp/claude-0/s/981742047983/scratchpad/res/w_{tag}_*.tsv'))
      rs = [row(load(f)) for f in fs]
      print('==', tag, len(rs), 'runs')
      for k in rs[0]:
          v = np.array([r[k] for r in rs]); print(f'  {k:18s} median {np.median(v):8.3f}  min {v.min():8.3f}  max {v.max():8.3f}')
