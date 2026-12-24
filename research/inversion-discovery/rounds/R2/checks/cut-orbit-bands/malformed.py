#!/usr/bin/env python3
"""Malformed-input counterexample for the nested-chain precompute (checker). L = a^17 b, p = 17, LIMIT 16.
Run gcd = 1, so the R1 Q1 contract does not reduce it; psi is the identity (18 fixed points: malformed).
The only strip is the a-run [0,17) and LF maps it onto itself: a nested self-loop. The tower itself terminates
(one root {17} -> one literal band), and bzip2's reference walk is b^18; but cob_cost.py's chain loop (copied
below, verbatim logic) never exits, and the candidate's guard (floor widths > n - m) cannot fire."""
import numpy as np
import sys
sys.path.insert(0, '.')
import exh

L = [ord('a')] * 17 + [ord('b')]
p, n = 17, 18
bands, comps, roots, m, floors, info = exh.tower(L, p, 16)
orc, psi, F, R, Rrows, Iorder = exh.first_return_oracle(L, p, 16)
ref = exh.reference_walk(psi, F, p, n)
out, W = exh.decode_from_bands(bands, L, Rrows, Iorder, p, n)
print('tower terminates; bands', [(b[0], b[1], b[2], bytes(b[4])) for b in bands], 'decode == reference walk:', out == ref, bytes(ref))
bC, *_ , infoC = exh.tower(L, p, 16, chains=True)
print('guarded chain precompute detects nested cycle:', infoC['nested_cycle'])
# cob_cost.py chain loop logic on this block (components: strip [0,17) nested in itself; R-block [17,18))
nested_c = np.array([True, False]); first_c = np.array([0, -1])
par = np.where(nested_c, first_c, -1)
chain = nested_c.astype(np.int64)
cur = par.copy()
it = 0
while True:
    act = (cur >= 0) & nested_c[np.maximum(cur, 0)]
    if not act.any():
        break
    chain[act] += 1
    cur = np.where(act, par[np.maximum(cur, 0)], -1)
    it += 1
    if it >= 100000:
        print('cob_cost.py chain loop: still running after', it, 'iterations (chain length', int(chain[0]), ') -> does not terminate')
        break
