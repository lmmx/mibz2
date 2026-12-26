"""Re-price the checkpoint's Cachegrind primitives (and the reconcile variants) under two conventions.

ckpt  = the checkpoint's formula (run_cg.py): issue Ir/4*0.2048 + Bcm*3.65
        + (L2mr-L3mr)*{1.33 MLP | 2.87 dep} + L3mr*{4.45 | 14.0} + L3mw*0.61
        (L2mr = misses of the 256 KiB LL run, i.e. accesses served by L3; D1 misses that hit L2 are free).
w2    = spi--check s2 convention (MODEL s2 prices by the level that serves the access):
        streams (count, merge, pass 3): (L2mr-L3mr)*0.61 (L3 hit, prefetched line) + L3mr*18.9 + L3mw*0.61;
        gathers (spell):  MLP: (D1mr-L2mr)*1.33 + (L2mr-L3mr)*4.45 + L3mr*27.9 + L3mw*0.61
                          dep: (D1mr-L2mr)*2.87 + (L2mr-L3mr)*14.0 + L3mr*87.8 + L3mw*0.61
x1 scale: r_x1 = 15.549 M runs; Lambda_x1 = 37.39 M B (checkpoint), 37.36 M B (W2: 153.1 KiB x 117 x 2.0371).
"""
import json, sys
R_X1 = 15.549e6
LAM_X1 = 37.39e6
rows = []
for f in sys.argv[1:]:
    rows += json.load(open(f))
seen = set()
print(f"{'fn':28s} {'unit':6s} {'Ir':>6s} {'Bcm':>6s} {'D1mr':>6s} {'L2mr':>6s} {'L3mr':>6s} {'L3mw':>6s} | {'ckpt MLP':>8s} {'ckpt dep':>8s} | {'w2 MLP':>7s} {'w2 dep':>7s} | x1 ms ckpt MLP/dep | x1 ms w2 MLP/dep")
for x in rows:
    if x['fn'] in seen: continue
    seen.add(x['fn'])
    iss = x['Ir'] / 4 * 0.2048
    bcm = x['Bcm'] * 3.65
    l2h = max(0.0, x['D1mr'] - x['L2mr']); l3h = max(0.0, x['L2mr'] - x['L3mr']); dr = x['L3mr']; wl = x['L3mw'] * 0.61
    c_m = iss + bcm + l3h * 1.33 + dr * 4.45 + wl
    c_d = iss + bcm + l3h * 2.87 + dr * 14.0 + wl
    if x['unit'] == 'r':
        w_m = w_d = iss + bcm + l3h * 0.61 + dr * 18.9 + wl
        sc = R_X1
    else:
        w_m = iss + bcm + l2h * 1.33 + l3h * 4.45 + dr * 27.9 + wl
        w_d = iss + bcm + l2h * 2.87 + l3h * 14.0 + dr * 87.8 + wl
        sc = LAM_X1
    print(f"{x['fn']:28s} {x['unit']:6s} {x['Ir']:6.2f} {x['Bcm']:6.3f} {x['D1mr']:6.3f} {x['L2mr']:6.3f} {x['L3mr']:6.3f} {x['L3mw']:6.3f} | {c_m:8.3f} {c_d:8.3f} | {w_m:7.3f} {w_d:7.3f} | {c_m*sc/1e6:7.1f} / {c_d*sc/1e6:7.1f} | {w_m*sc/1e6:7.1f} / {w_d*sc/1e6:7.1f}")
