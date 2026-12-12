"""Check the earlier adversarial banks and coarse hints with the published hinge generator.

Pass the path to its sweep_order/ directory, at commit 7d6bbc20d8d3.
"""

import sys
from itertools import product
from random import Random

from check import inverse, prepared

sys.path.insert(0, sys.argv[1])
from hinge import Routing


def coarse_answer(p, h, k, hint_bits):
    """Sender knows coarse bin, entire bank and public sizes. Receiver knows k."""
    blocks = len(p) // h
    span = (blocks + (1 << hint_bits) - 1) // (1 << hint_bits)
    start = min(k // span, (blocks - 1) // span) * span
    base = bytearray(len(p))
    for target in p[:start * h]:
        base[target] = 1
    additions = p[start*h:min(start+span, blocks)*h]
    for target in additions[:(k-start)*h]:
        base[target] = 1
    return base


def check():
    rng = Random(1397)
    for p, t in ((5,1),(8,2)):
        route = Routing(p,t)
        ids = tuple(range(route.K))
        banks = [route.index([tuple(reversed(ids)) if flip and r%4!=3 else ids
                              for r in range(route.h)]) for flip in (False, True)]
        banks.append(route.index([rng.sample(ids,route.K) for _ in range(route.h)]))
        half = bytes(i < route.m//2 for i in range(route.m))
        fresh = bytes(route.m//3 <= i < route.m//2+13 for i in range(route.m))
        n = 0
        hints = 0
        for bank,k in product(banks,range(route.K+1)):
            perm = route.route(bank,k)
            route.check(bank,k,perm)
            inverse_perm = inverse(perm)
            active = bytes(half[inverse_perm[j]] for j in route.target)
            for bits in range(t+1):
                assert active == coarse_answer(bank,route.h,k,bits)
                hints += 1
            # Pull on the inverse map gives the complete forward push.
            prepared(route.m,1,inverse_perm,[half,fresh])
            n += 2
        print(f'hinged m={route.m}, fresh pushes={n}, coarse-hint messages={hints}')


if __name__=='__main__':
    check()
