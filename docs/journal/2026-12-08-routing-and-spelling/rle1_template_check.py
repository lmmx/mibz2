"""20:00Z: bzip2 RLE1 decoding of an encoded token W = bV under every entering state collapses to at most five templates:
reset (also any previous literal != b with no count pending), previous literal b with streak 1, 2, 3, and count pending
for x, whose output is x^b followed by the reset output of V (with V's reset exit state)."""

import random, itertools


def dec(word, state):
    last, streak = state
    out = []
    for c in word:
        if streak == 4:
            out += [last] * c
            last, streak = None, 0
        elif c == last:
            out.append(c)
            streak += 1
        else:
            out.append(c)
            last, streak = c, 1
    return tuple(out), (last, streak)


rng = random.Random(1)
checked = 0
bad = 0
for trial in range(20000):
    L = rng.randint(1, 9)
    alph = rng.choice([2, 3, 4])
    W = [rng.randrange(alph) for _ in range(L)]
    b = W[0]
    states = (
        [(None, 0)]
        + [(y, k) for y in range(alph) for k in (1, 2, 3)]
        + [(x, 4) for x in range(alph)]
    )
    outs = {}
    for s in states:
        o, e = dec(W, s)
        last, streak = s
        if streak == 4:
            cls = ("pending",)
            exp_o = tuple([last] * b) + dec(W[1:], (None, 0))[0]
            exp_e = dec(W[1:], (None, 0))[1] if len(W) > 1 else (None, 0)
        elif last == b:
            cls = ("streak", streak)
            exp_o = exp_e = None
        else:
            cls = ("reset",)
            exp_o, exp_e = dec(W, (None, 0))
        if exp_o is not None and (o, e) != (exp_o, exp_e):
            bad += 1
        outs.setdefault(cls, set()).add((o if cls[0] != "pending" else o[b:], e))
        checked += 1
    if any(len(v) > 1 for v in outs.values()) or len(outs) > 5:
        bad += 1
print(f"{checked} word/entry pairs: violations of the five-template classification {bad}")
