"""Check independent product switches directly on small full ternary de Bruijn graphs."""

from itertools import permutations, product

from verify import binary_parts, crc, dense

WITNESSES = [
    (2, [(3,1,7),(5,2,8)], '402240344', '110011011'),
    (3, [(9,15,25),(17,20,18),(11,12,5),(10,3,4)],
     '231321055014244010352333344', '201201111111011111012200211'),
]


def local(base, x, y, other):
    out = list(base)
    if y:
        out[1], out[2] = out[2], out[1]
    if x:
        a = base[0]
        assert abs(a-other) == 1
        out = [other if o == a else a if o == other else o for o in out]
    return out


def check(k, gates, codes, near):
    size = 3**k
    perms = list(permutations(range(3)))
    base = [perms[int(t)] for t in codes]
    m = len(gates)
    all_bits = list(product(range(2),repeat=m))
    firsts, rests, values = {}, {}, {}
    for x,y in product(all_bits,repeat=2):
        table = base.copy()
        for i,(p,a,b) in enumerate(gates):
            assert p//(size//3) == 1
            for v,u,w in ((p,x[i],y[i]),(a,x[i],0),(b,0,y[i])):
                table[v] = local(base[v],u,w,int(near[v]))
        context = incoming = 0
        seen = set()
        for _ in range(3*size):
            assert (context,incoming) not in seen
            seen.add((context,incoming))
            out = table[context][incoming]
            incoming,context = context//(size//3), (3*context+out)%size
        assert (context,incoming) == (0,0)
        heights = bytes(1+p.index(out) for p in table for out in range(3))
        xs, first, rest = binary_parts(heights)
        assert first == firsts.setdefault(x,first) and rest == rests.setdefault(y,rest)
        result = dense(xs+first+rest)
        assert result is not None and bytes(result[0]) == heights
        values[x,y] = crc(int(h>t) for h,t in zip(heights,sorted(heights)))

    zero = (0,)*m
    def mixed(x,y):
        return values[x,y]^values[x,zero]^values[zero,y]^values[zero,zero]
    coeff = []
    for i in range(m):
        unit = tuple(int(j==i) for j in range(m))
        coeff.append(mixed(unit,unit))
    assert all(coeff)
    for x,y in product(all_bits,repeat=2):
        want = 0
        for i in range(m):
            if x[i] and y[i]:
                want ^= coeff[i]
        assert mixed(x,y) == want
    print(f'order {k}, {size} contexts, {m} independent products, '
          f'{4**m} primitive worlds, {3*size} retained, {9*size} binary rows, '
          'mixed CRC coefficients '+','.join(f'{v:08x}' for v in coeff))


if __name__ == '__main__':
    for spec in WITNESSES:
        check(*spec)
