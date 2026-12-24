"""Expected walked paths w(g) when walkers arrive at a co-travelling group of g paths in uniformly random
order and each walked path claims only its immediate neighbours (pairwise lazy claim, the R4 M3 kernel:
twin/twinR counters only). A path is walked iff no earlier-arriving neighbour was walked = random greedy
maximal independent set on the path graph P_g. Exact by enumeration for g <= 9, Monte Carlo above."""
import itertools, random, json
def walked(order, g):
    W = [False] * g
    for v in order:
        if not ((v > 0 and W[v - 1]) or (v < g - 1 and W[v + 1])):
            W[v] = True
    return sum(W)
res = {}
for g in range(1, 17):
    if g <= 8:
        tot = 0; cnt = 0
        for o in itertools.permutations(range(g)):
            tot += walked(o, g); cnt += 1
        w = tot / cnt
    else:
        rnd = random.Random(g); S = 200000; tot = 0
        for _ in range(S):
            o = list(range(g)); rnd.shuffle(o); tot += walked(o, g)
        w = tot / S
    skipped = g - w
    res[g] = dict(w=w, skipped=skipped, ratio_vs_strandsum=(skipped / (g - 1)) if g > 1 else 0.0)
print(json.dumps(res, indent=0))
