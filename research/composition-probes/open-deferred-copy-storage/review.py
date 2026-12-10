#!/usr/bin/env python3
"""Independent storage review: distinct labels expose misplaced equal-valued spans."""
import json
import random

from model import Storage


def main():
    jobs = 0
    for seed in range(256):
        rng = random.Random(0x2997 + seed)
        slab = [4, 8, 16, 32][seed % 4]
        state = Storage(slab, 16)
        expected = [[] for _ in range(16)]
        label = 0
        for _ in range(256):
            dst = rng.randrange(16)
            src = rng.randrange(16)
            size = rng.randint(1, slab + 3)
            offset = rng.randrange(len(expected[src]) + 1)
            if (offset + size <= len(expected[src])
                    and all(state.ordinary[src][offset:offset + size])):
                payload = expected[src][offset:offset + size]
                state.copy(dst, src, offset, size)
            else:
                payload = list(range(label, label + size))
                label += size
                state.append(dst, payload, True)
            expected[dst].extend(payload)
        for seg in range(16):
            state.finish(seg)
        marked = rng.sample(range(16), rng.randint(1, 16))
        order_segs = marked + [seg for seg in range(16) if seg not in marked]
        want = sum((expected[seg] for seg in order_segs), [])
        want_cycle = sum((expected[seg] for seg in marked), [])
        order = list(range(len(state.jobs)))
        for mode in range(3):
            if mode == 1:
                order.reverse()
            elif mode == 2:
                rng.shuffle(order)
            actual, cycle, bases = state.settle(marked, order)
            assert actual == want
            assert cycle == want_cycle
            for seg in range(16):
                assert actual[bases[seg]:bases[seg] + len(expected[seg])] == expected[seg]
        jobs += len(state.jobs)
    print(json.dumps({'cases': 256, 'orders_per_case': 3, 'jobs': jobs,
                      'verdict': 'EXACT-DISTINCT-LABEL-STORAGE-ONLY'}, sort_keys=True))


if __name__ == '__main__':
    main()
