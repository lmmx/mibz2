"""Verify fixed dense left mask, both right-mask regimes and full 32-bit CRC weights."""

from random import Random
from family_test import (Coefficients, Family, LANES, ORDER, basis_choice, crc,
                         family_maps, intersection, mapping, masks, mul, power,
                         private, raw_reader, weight_parameters, weights_at_output)
from routing import inverse, make_bands


def weights_direct(q, params):
    start, ratio = params
    dest = [0]*len(q)
    for i,x in enumerate(q):
        if i & 2 == 0:
            dest[x] = start
        start = mul(start,ratio)
    return dest


def known_dummy(n, u, params):
    total = 0
    weight, ratio = params
    for y in range(n):
        if y & 3 == 0 and (u >> y) & 1:
            total ^= weight
        weight = mul(weight,ratio)
    return total


def verify(b, trials, physical=False):
    n = 1 << b
    size = LANES*n
    model = Coefficients(b+10,2)
    params = weight_parameters(model)
    rng = Random(667+b)
    field_target = 0xa3e74b91
    # An arbitrary dense Q is unnecessary; use actual butterfly high-index maps.
    high = make_bands(b,[(0,b,1)],rng) if b >= 3 else list(reversed(range(n)))
    if physical:
        f = Family(4*size,2)
    for trial in range(trials):
        lv,rv = rng.getrandbits(n),rng.getrandbits(n)
        if physical and trial == 0:
            lv,rv = 1,1 << high[0]
        q = mapping(high,lv,params,field_target)
        left,right = masks(n,rv)
        truth = weights_direct(q,params)
        low = bytes(x & 7 for x in inverse(q))
        reconstructed = weights_at_output(low,params)
        assert reconstructed == truth
        result = intersection(truth,right)
        routed = sum(((lv >> i) & (rv >> high[i]) & 1) for i in range(n)) & 1
        assert result ^ known_dummy(size,right,params) == (field_target if routed else 0)
        random_right = sum(1 << i for i in rng.sample(range(size),size//2))
        assert intersection(reconstructed,random_right) == intersection(truth,random_right)
        if physical:
            for query in (right, random_right):
                got, scans, actual = raw_reader(f,family_maps(model,q,left,query),params)
                assert scans == 1 and actual == truth and got == intersection(truth,query)
                if trial == 0 and query == right:
                    direct = 0
                    for a,z in ((left,query),(left,0),(0,query),(0,0)):
                        direct ^= crc(f.spelling(private(family_maps(model,q,a,z)),{"v":0,"u":0}))
                    assert got == direct
    print(f"weighted separation N={n}, central M={size}, dense query checks={2*trials}, "
          f"source-flag residue method matched every 32-bit weight; "
          + (f"literal one-pass reader and direct four-CRC check, decoded rows={f.n}" if physical
             else "symbolic layout"))


def large_labels():
    rng = Random(234)
    checked = 0
    for high_bits in (33,65,101):
        model = Coefficients(high_bits+10,2)
        start,ratio = params = weight_parameters(model)
        for _ in range(25):
            i = rng.getrandbits(high_bits)
            residue = i % ORDER
            assert mul(start,power(ratio,256*i+17)) == mul(start,power(ratio,256*residue+17))
            basis_choice(i,params,0x8d17ac31)
            checked += 1
    print(f"long-index residue and full field basis checks={checked}, through 101 high bits")


if __name__ == "__main__":
    large_labels()
    verify(3,8)
    verify(5,8)
    verify(1,1,physical=True)
