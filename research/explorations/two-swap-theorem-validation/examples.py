"""The two concrete examples quoted in gaporder.md, checked from definitions."""
from smallcheck import bwt, cycles, inventory, necklaces, intervals, swap

# Sharpness: 001101 and 001011 share their pairs; columns 110010 and 101100; distance four; only two.
w1, w2 = (0, 0, 1, 1, 0, 1), (0, 0, 1, 0, 1, 1)
assert inventory(w1, 2) == inventory(w2, 2)
L1, L2 = bwt(w1)[0], bwt(w2)[0]
assert ''.join(map(str, L1)) == '110010' and ''.join(map(str, L2)) == '101100'
assert sum(a != b for a, b in zip(L1, L2)) == 4
cls = [w for w in necklaces(2, 6) if inventory(w, 2) == inventory(w1, 2)]
assert sorted(cls) == sorted([w1, w2]), cls
# Also: the same two at k=3 with all six windows distinct.
assert inventory(w1, 3) == inventory(w2, 3) and len(set(inventory(w1, 3))) == 6
print('sharpness example: pairs equal, columns', L1, L2, 'distance 4, class', cls)

# Scope: column 010111010 at d=3 has an isolated constant cycle and every descent joins the
# other two cycles; no single-lap message has its inventory.
col = tuple(int(c) for c in '010111010')
assert cycles(col) == 3
n = len(col)
order = sorted(range(n), key=lambda i: (col[i], i))
LF = [0] * n
for f, i in enumerate(order):
    LF[i] = f
F = [col[i] for i in order]
cyc, seen = [], set()
for i in range(n):
    if i not in seen:
        c, j = [], i
        while j not in seen:
            seen.add(j); c.append(j); j = LF[j]
        cyc.append(c)
# The words on each cycle (read forward via F along Psi = LF^-1)
Psi = [0] * n
for i in range(n):
    Psi[LF[i]] = i
words = []
for c in cyc:
    r = c[0]; s = []
    for _ in range(len(c)):
        s.append(F[r]); r = Psi[r]
    words.append(tuple(s))
print('cycles of 010111010:', words)
assert any(len(set(wd)) == 1 for wd in words), 'no constant cycle'
# future of each rank to depth d=3, then intervals and descents
d = 3
def fut(r, m):
    s = []
    for _ in range(m):
        s.append(F[r]); r = Psi[r]
    return tuple(s)
cid = {}
for k, c in enumerate(cyc):
    for r in c: cid[r] = k
const = [k for k, wd in enumerate(words) if len(set(wd)) == 1][0]
pairs = set()
descents = []
for r in range(n - 1):
    if fut(r, d) == fut(r + 1, d) and col[r] != col[r + 1] and cid[r] != cid[r + 1]:
        pairs.add(frozenset((cid[r], cid[r + 1])))
        descents.append(r)
print('descents at d=3 (lower rank):', descents, 'pairs', [sorted(p) for p in pairs], 'constant cycle', const)
assert len(descents) == 2
assert pairs and all(const not in p for p in pairs) and len(pairs) == 1
# No primitive necklace of length 9 has this k=4 inventory
inv = tuple(sorted(sum((tuple(((wd * 6)[i:i + 4]) for i in range(len(wd))) for wd in words), ())))
assert all(len(x) == 4 for x in inv) and len(inv) == 9
assert not [w for w in necklaces(2, 9) if inventory(w, 4) == inv]
print('scope example: three cycles, isolated constant cycle, one descent pair, no single-lap realization')
