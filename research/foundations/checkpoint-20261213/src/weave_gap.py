from weave import *


def path(g, X, Y):
    for x in pairs(X):
        for s in pairs(g[x]):
            yz = Y & ~(g[s] | g[x])
            if not yz:
                continue
            for t in pairs(g[s] & ~g[x] & ~(1 << x)):
                if g[t] & yz:
                    y = next(pairs(g[t] & yz))
                    assert g[x] >> s & 1 and g[s] >> t & 1 and g[t] >> y & 1
                    assert not ((g[x] >> t | g[x] >> y | g[s] >> y) & 1)
                    return x, s, t, y


def grow(a, t, l):
    l = sorted(l, key=int.bit_count, reverse=True)
    first, *rest = l
    pcs = [q for q in rest] + [1 << j for j in pairs(t)]
    wit = []
    while pcs:
        h = []
        for u in pcs:
            z = path(a.g, u, first)
            if z:
                T = sum(1 << j for j in z)
                assert a.check(T, *a.trial(T))
                wit.append(z)
                if u in rest:
                    first |= u
            else:
                h.append(u)
        if len(h) == len(pcs):
            break
        pcs = h
    return first, pcs, wit


def gap(cap):
    s = Counter()
    for a in instances(cap):
        for cc, v, t, l in a.survey():
            if t or len(l) > 1:
                first, pcs, wit = grow(a, t, l)
                s["wit"] += len(wit)
                if pcs:
                    s["bad"] += len(pcs)
                    s["large"] += sum(p.bit_count() > 1 for p in pcs)
                    if s["bad"] <= 20:
                        print(
                            "gap",
                            a.k,
                            len(l),
                            t.bit_count(),
                            first.bit_count(),
                            [(i, a.b[i], a.g[i].bit_count()) for i in pairs(sum(pcs))],
                        )
    print(cap, s)


if __name__ == "__main__":
    gap(96)
    gap(0)
