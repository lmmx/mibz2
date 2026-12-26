"""s7 bodies of the retained-set frontier (x1 ms), from out/train.price.json and the TRAIN jsonl.
constructor = fixed (index + sort + seal) + E_ch x c_event + dictionary (copy-on-branch: nodes x a + Lambda x b)
  central: c_event 2.85, (a, b) = (0.5, 0.05) ns;  lo: 2.0, (0.3, 0.03), fixed lo;  hi: 3.5 (comp: 5.7, two lookups), W1 B1 (1.0, 1.1), fixed hi
net central = removed - consumer - constructor
net lo = removed_lo - consumer_hi - 1.3 x constructor_hi ;  net hi = removed_hi - consumer_lo - constructor_lo
usage: python3 bodies.py out/train.price.json out/train-c*.jsonl"""
import json, sys, collections
P = json.load(open(sys.argv[1])); pf = {x['fam']: x for x in P['families']}
F = collections.defaultdict(lambda: collections.defaultdict(float))
for p in sys.argv[2:]:
    for l in open(p):
        r = json.loads(l)
        for k, v in r.items():
            if isinstance(v, (int, float)): F[r['fam']][k] += v
S = 26_567_581 / F['open']['V']
bodies = [('RSF-1', 'sep:,[', 3.5), ('RSF-1b', 'sep:,', 3.5), ('RSF-2', 'comp:,', 5.7),
          ('RSF-3', 'hyb:,/w>=8', 3.5), ('RSF-3b', 'hyb:,/all', 3.5), ('RSF-4', 'cap:,/64', 3.5), ('RSF-5', 'heads', 3.5)]
for key, f, chi in bodies:
    x = pf[f]; d = F[f]
    nodes = d['nodes_fwd'] * S / 1e6; lam = d['Lam'] * S / 1e6; E = x['E_ch_x1']
    dic = (nodes * 0.5 + lam * 0.05, nodes * 0.3 + lam * 0.03, nodes * 1.0 + lam * 1.1)
    fx = x['fixed']; cons = x['consumer']; rem = x['removed']
    cc = fx[0] + E * 2.85 + dic[0]; clo = fx[1] + E * 2.0 + dic[1]; chi_ = fx[2] + E * chi + dic[2]
    nc = rem[0] - cons[0] - cc; nlo = rem[1] - cons[2] - 1.3 * chi_; nhi = rem[2] - cons[1] - clo
    print(f"{key:7s} {f:11s} E_ch {E:6.2f} M  fixed {fx[0]:6.2f}  cells {E*2.85:6.2f}  dict {dic[0]:5.2f} [{dic[1]:.2f},{dic[2]:.2f}]"
          f"  constructor {cc:7.2f} [{clo:.2f}, {chi_:.2f}]  consumer {cons[0]:6.2f}  removed {rem[0]:6.2f}"
          f"  net {nc:8.2f} [{nlo:.2f}, {nhi:.2f}]  net@K-T16 2.0 {rem[0]-cons[0]-(fx[0]+E*2.0+dic[0]):7.2f}")
