"""20:45Z: virtual-root frontier Phi_t(L) = sum_V h(l_V)(b_t(V) + m_t(V) - 1), h(x) = x [x >= L]. A fresh binary rule
W -> AB replacing mu disjoint occurrences changes Phi by exactly (mu - 1)[h(a+b) - h(a) - h(b)]. Checked by direct
recomputation on random contraction sequences; also LF of `212200` is the single cycle (0,3,5,1,2,4)."""

import random, sys, collections

sys.path.insert(0, "/home/claude/mibz2/docs/journal/2026-12-08-routing-and-spelling")
from rauzy_pieces import lf_of


def phi(seq, rules, length, L):
    b = collections.Counter()
    m = collections.Counter(seq)
    for x, y in rules.values():
        b[x] += 1
        b[y] += 1
    h = lambda v: length[v] if length[v] >= L else 0
    return sum(h(v) * (b[v] + m[v] - 1) for v in set(b) | set(m))


rng = random.Random(4)
checks = bad = 0
for _ in range(400):
    seq = [rng.randrange(3) for _ in range(rng.randint(10, 60))]
    length = {s: 1 for s in range(3)}
    rules = {}
    nxt = 3
    L = rng.randint(2, 8)
    while len(seq) > 1:
        pairs = collections.Counter(zip(seq, seq[1:]))
        (A, B) = rng.choice(list(pairs))
        out = []
        i = 0
        mu = 0
        while i < len(seq):
            if i + 1 < len(seq) and seq[i] == A and seq[i + 1] == B and rng.random() < 0.9:
                out.append(nxt)
                i += 2
                mu += 1
            else:
                out.append(seq[i])
                i += 1
        if mu == 0:
            continue
        before = phi(seq, rules, length, L)
        rules[nxt] = (A, B)
        length[nxt] = length[A] + length[B]
        after = phi(out, rules, length, L)
        h = lambda x: x if x >= L else 0
        pred = (mu - 1) * (h(length[A] + length[B]) - h(length[A]) - h(length[B]))
        checks += 1
        bad += (after - before) != pred
        seq = out
        nxt += 1
print(f"{checks} binary contractions: Delta Phi = (mu-1)[h(a+b)-h(a)-h(b)] violated {bad} times")
lf = lf_of(tuple("212200"))
x = 0
cyc = [0]
while lf[x] != 0:
    x = lf[x]
    cyc.append(x)
print("212200 LF cycle:", cyc)
