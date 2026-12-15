"""Check exact path probabilities, shared-gate correction, and the physical cut."""

from collections import Counter
from fractions import Fraction
from itertools import product
from random import Random

from family_test import Coefficients, Family, family_maps, private
from routing import Block, cycle_count, inverse


def routing_check(w, side):
    d = Block(w,side)
    worlds = [d.permutation(g) for g in range(1 << len(d.gates))]
    assert len({tuple(p) for p in worlds}) == len(worlds)
    counts = [Counter(p[i] for p in worlds) for i in range(d.n)]
    routes = {}
    for y,x in product(range(d.n),repeat=2):
        path = d.trace(y,x)
        routes[y,x] = path
        want = 0 if path is None else len(worlds) >> len(path)
        assert counts[y][x] == want
    rng = Random(304+w+side)
    for _ in range(100):
        p = rng.choice(worlds)
        n = rng.randrange(2,min(d.n,8)+1)
        yy = rng.sample(range(d.n),n)
        xx = [p[y] for y in yy] if rng.randrange(2) else rng.sample(range(d.n),n)
        joint = {}
        valid = True
        paths = []
        for y,x in zip(yy,xx,strict=True):
            path = routes[y,x]
            if path is None:
                valid = False
                break
            for k,bit in path.items():
                if k in joint and joint[k] != bit:
                    valid = False
                joint[k] = bit
            paths.append(path)
        matching = sum(all(v[y] == x for y,x in zip(yy,xx,strict=True)) for v in worlds)
        expected = (len(worlds) >> len(joint)) if valid else 0
        assert matching == expected
        if valid:
            for i,path in enumerate(paths):
                for prior in paths[:i]:
                    assert len(prior.keys() & path.keys()) <= 1
            overlap = sum(map(len,paths))-len(joint)
            canonical = Fraction(1,1 << sum(map(len,paths)))
            assert canonical * (1 << overlap) == Fraction(matching,len(worlds))
    comparator = inverse(worlds[-1])
    hist = Counter(cycle_count([comparator[x] for x in p]) for p in worlds)
    print(f"exact band width={w}, side={side}, worlds={len(worlds)}, arcs={d.n**2}, "
          f"joint-path checks=100, relative cycle range={min(hist)}..{max(hist)}")


def cycle_samples():
    rng = Random(268)
    for w in (5,7,9):
        d = Block(w,1)
        ref = inverse(d.permutation(rng.getrandbits(len(d.gates))))
        cs = sorted(cycle_count([ref[x] for x in d.permutation(rng.getrandbits(len(d.gates)))])
                    for _ in range(100))
        print(f"sample band width={w}, n={d.n}, relative cycles min/median/max="
              f"{cs[0]}/{cs[len(cs)//2]}/{cs[-1]}")


def controlled_map(m, switches):
    p = list(range(m))
    for r, enabled in enumerate(switches):
        if enabled:
            for y,x in enumerate(p):
                if (x >> (r-1)) & 1 == enabled-1:
                    p[y] ^= 1 << r
    return p


def views(f, maps):
    tape = f.owned("A",private(maps,"A"),{})
    at = 0
    forward = [bytearray(),bytearray()]
    both = [bytearray(),bytearray()]
    omit = f.steps.index(("f",2))  # this physical layer describes the inverse array
    for h,offset,group,_ in f.groups:
        count = len(group)
        name = f.names[h][group[0][0]]
        key = name if not offset else name[offset:]+f.prefix[(h+1)%f.s]
        side = int(key >= bytes((2,1)))
        part = tape[at:at+count]
        both[side].extend(part)
        if h != omit:
            forward[side].extend(part)
        at += count
    assert at == len(tape)
    return tuple(map(bytes,forward)),tuple(map(bytes,both))


def cut_test():
    b = 3
    model = Coefficients(b+2,2)
    f = Family(4 << b,2)
    seen = {}
    for translation,e,l in product((0,(1<<b)-1),range(2),range(2)):
        p = controlled_map(1 << b,[0,e,2*l])
        p = [p[y ^ translation] for y in range(1 << b)]
        seen[translation,e,l] = views(f,family_maps(model,p,0,0))
    for t,e,l in product((0,(1<<b)-1),range(2),range(2)):
        assert seen[t,e,l][0][0] == seen[t,e,1-l][0][0]
        assert seen[t,e,l][0][1] == seen[t,1-e,l][0][1]
    crossing = sum(seen[t,e,0][1][0] != seen[t,e,1][1][0]
                   for t in (0,(1<<b)-1) for e in range(2))
    assert crossing
    print(f"literal M=8 one-digit cut: forward halves separated in all 8 settings; "
          f"full early half changed with late private choice in {crossing}/4 comparisons")


if __name__ == "__main__":
    for w in (3,4):
        for s in (0,1):
            routing_check(w,s)
    cycle_samples()
    cut_test()
