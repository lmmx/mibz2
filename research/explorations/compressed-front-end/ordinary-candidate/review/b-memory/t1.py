import chain3, model, made, sys
# the layout of chain3 for two workers in the model
from chain3 import sizes, tc
def layout(w, L, n0, steps, INIT=8.0, OFF=2.2, GAP=1.0):
    z = sizes(steps, n0); k = len(z)
    reals = sorted((x[1] for x in z if x[1] > 9), reverse=True); cols = [x[1] for x in z if x[1] <= 9]
    q = reals.pop(0) if k % 2 else reals.pop(1)
    tb = sum(map(tc, reals)) + 0.15 * len(cols)
    f = [("b", q, tb + INIT + L - tc(q))] + [("s", tb + INIT + OFF + 0.2 * j) for j in range(w - 2)] + [("b", x, 0) for x in reals] + [("c", x) for x in cols] + [("l", n0, 0)]
    prev = n0
    for c, _ in z:
        if prev == n0: f += [("s", INIT + 2 * L + 1.0)] + [("s", L + GAP) for j in range(w - 2)]
        else: f += [("s", L + GAP) for j in range(w - 2)] + [("s", 2 * L + 1.0 - tc(prev))]
        f += [("l", c, 0)]; prev = c
    return f
if __name__ == "__main__":
    b = layout(2, 12, 655370, "7 r 8 r r".split()); print(model.ratio(b, 2), model.ratio(b, 2, (1, 2, 3), .1))
    d, left = made.file(b); open("files/m2.bz2", "wb").write(d); print(len(d), left)
    b = layout(4, 8, 655370, "7 r 8 r r".split()); print(model.ratio(b, 4), model.ratio(b, 4, (1, 2, 3), .1))
