"""Counterexample: P8's move pointer pidx(pos_s) (F-piece holding F-row pos_s) cannot be resolved online in
Pass 1's L-order sweep: the piece can be the image of a strip that appears LATER in L.
L = b^40 c a^40 (n = 81) is a primitive BWT (LF is one 81-cycle); strips (runs > 16): b-run at 0, a-run at 41."""
import numpy as np
L = np.frombuffer(b'b' * 40 + b'c' + b'a' * 40, np.uint8).astype(np.int64)
n = len(L)
C = np.concatenate(([0], np.cumsum(np.bincount(L, minlength=256))))
occ = np.zeros(256, np.int64); lf = np.empty(n, np.int64)
for i, c in enumerate(L):
    lf[i] = C[c] + occ[c]; occ[c] += 1
x, seen = 0, set()
while x not in seen:
    seen.add(x); x = lf[x]
print('LF single cycle:', len(seen) == n)
strips = [(0, 40, ord('b')), (41, 40, ord('a'))]
for pos, w, c in strips:
    f = C[c] + int((L[:pos] == c).sum())          # C[c] + rank_c(pos)
    print(f"strip {chr(c)} pos {pos} w {w}: image F-rows [{f},{f + w})")
pos_b = 0
holder = [s for s in strips if C[s[2]] + int((L[:s[0]] == s[2]).sum()) <= pos_b < C[s[2]] + int((L[:s[0]] == s[2]).sum()) + s[1]]
print(f"F-row {pos_b} (start of the b strip, swept first) lies in the image of strip at pos {holder[0][0]} "
      f"({chr(holder[0][2])}-run) -> later in L: {holder[0][0] > pos_b}")
