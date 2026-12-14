#!/usr/bin/env python3
"""Storage adapter only: supplied exact copies, no certificate discovery or timing."""
import hashlib
import json
import random
from collections import Counter
from pathlib import Path


class Storage:
    def __init__(self, slab, count):
        self.slab = slab
        self.pending = [[] for _ in range(count)]
        self.length = [0] * count
        self.ordinary = [[] for _ in range(count)]
        self.out = []
        self.owners = []
        self.tails = {}
        self.jobs = []
        self.cost = Counter()

    def append(self, seg, values, ordinary):
        self.ordinary[seg].extend([ordinary] * len(values))
        self.length[seg] += len(values)
        self.cost['ordinary_bytes' if ordinary else 'reserved_bytes'] += len(values)
        while values:
            take = min(len(values), self.slab - len(self.pending[seg]))
            self.pending[seg].extend(values[:take])
            values = values[take:]
            if len(self.pending[seg]) == self.slab:
                self.out.extend(self.pending[seg])
                self.owners.append(seg)
                self.pending[seg].clear()
                self.cost['full_chunk_bytes'] += self.slab

    def copy(self, dst, src, offset, size):
        assert size > 0 and offset >= 0
        assert offset + size <= self.length[src]
        assert all(self.ordinary[src][offset:offset + size])
        self.jobs.append((dst, self.length[dst], src, offset, size))
        self.cost['same_segment_jobs' if src == dst else 'cross_segment_jobs'] += 1
        self.append(dst, [None] * size, False)

    def finish(self, seg):
        self.tails[seg] = self.pending[seg][:]
        self.pending[seg].clear()

    def settle(self, marked, job_order):
        """Port lanes.rs chunk permutation/backward tail insertion, retaining all segments."""
        assert len(self.tails) == len(self.length)
        order_segs = marked + [s for s in range(len(self.length)) if s not in marked]
        order = [i for s in order_segs for i, owner in enumerate(self.owners) if owner == s]
        out = self.out[:]
        slab = self.slab
        visited = set()
        for start in range(len(order)):
            if start in visited or order[start] == start:
                visited.add(start)
                continue
            tmp = out[start * slab:(start + 1) * slab]
            cur = start
            while True:
                visited.add(cur)
                nxt = order[cur]
                if nxt == start:
                    out[cur * slab:(cur + 1) * slab] = tmp
                    break
                out[cur * slab:(cur + 1) * slab] = out[nxt * slab:(nxt + 1) * slab]
                cur = nxt
        src = len(out)
        out.extend([None] * sum(map(len, self.tails.values())))
        dst = len(out)
        bases = {}
        for seg in reversed(order_segs):
            tail = self.tails[seg]
            dst -= len(tail)
            out[dst:dst + len(tail)] = tail
            full = self.owners.count(seg) * slab
            src -= full
            dst -= full
            if full and src != dst:
                out[dst:dst + full] = out[src:src + full]
            bases[seg] = dst
        assert src == dst == 0
        for i in job_order:
            d, dp, s, sp, size = self.jobs[i]
            payload = out[bases[s] + sp:bases[s] + sp + size]
            assert None not in payload  # independently catches dependencies on holes
            out[bases[d] + dp:bases[d] + dp + size] = payload
        assert None not in out
        marked_len = sum(self.length[s] for s in marked)
        return out, out[:marked_len], bases


def scenario(seed, slab):
    rng = random.Random(seed)
    count = 16
    # General segment tapes test the adapter; they are not asserted to be BWT images.
    tapes = [[(i % 7) for i in range(rng.randint(1, slab * 3 + 7))] for _ in range(count)]
    state = Storage(slab, count)
    progress = [0] * count
    active = list(range(4))
    nxt = 4
    while active:
        lane = rng.randrange(len(active))
        seg = active[lane]
        pos = progress[seg]
        rem = len(tapes[seg]) - pos
        size = min(rem, rng.choice([1, 3, 7, 16, slab - 1, slab, slab + 1]))
        offers = []
        for donor in range(count):
            for offset in range(pos % 7, max(0, progress[donor] - size + 1), 7):
                if all(state.ordinary[donor][offset:offset + size]):
                    offers.append((donor, offset))
                    break
        if offers and rng.randrange(3) != 0:
            donor, offset = rng.choice(offers)
            assert tapes[seg][pos:pos + size] == tapes[donor][offset:offset + size]
            state.copy(seg, donor, offset, size)
        else:
            state.append(seg, tapes[seg][pos:pos + size], True)
        progress[seg] += size
        if progress[seg] == len(tapes[seg]):
            state.finish(seg)
            if nxt < count:
                active[lane] = nxt
                nxt += 1
            else:
                active[lane] = active[-1]
                active.pop()
    marked = [0] + rng.sample(list(range(1, count)), rng.randrange(count))
    order_segs = marked + [s for s in range(count) if s not in marked]
    expected = sum((tapes[s] for s in order_segs), [])
    job_order = list(range(len(state.jobs)))
    for how in range(3):
        if how == 1:
            job_order.reverse()
        elif how == 2:
            rng.shuffle(job_order)
        out, cycle, bases = state.settle(marked, job_order)
        assert out == expected
        assert cycle == sum((tapes[s] for s in marked), [])
        for seg in range(count):
            assert out[bases[seg]:bases[seg] + len(tapes[seg])] == tapes[seg]
    state.cost['jobs'] = len(state.jobs)
    state.cost['off_cycle_sources_for_marked_destinations'] = sum(
        d in marked and s not in marked for d, _, s, _, _ in state.jobs
    )
    state.cost['source_spans_crossing_slab_boundary'] = sum(
        sp // slab != (sp + size - 1) // slab for _, _, _, sp, size in state.jobs
    )
    state.cost['destination_spans_crossing_slab_boundary'] = sum(
        dp // slab != (dp + size - 1) // slab for _, dp, _, _, size in state.jobs
    )
    return state.cost


def witnesses():
    # Synthetic periodic storage witness; no actual BWT or certificate availability claim.
    # This isolates storage after a valid supplied completed-source copy.
    s = Storage(4, 4)
    s.append(1, [65] * 5, True)
    s.finish(1)
    s.copy(0, 1, 0, 5)
    s.finish(0)
    for seg in [2, 3]:
        s.append(seg, [65] * 5, True)
        s.finish(seg)
    out, cycle, bases = s.settle([0], [0])
    assert cycle == [65] * 5 and out == [65] * 20
    assert bases[1] >= len(cycle)  # existing early truncation deletes this donor
    assert (cycle * 4) == [65] * 20  # fix-up precedes repeat(n, out)
    # A saved slab address is stale immediately after ordinary reuse.
    slab = [65, 66, 67, 68]
    flushed = slab[:]
    slab[:] = [90] * 4
    assert slab != flushed
    # Source holes must be rejected, even if eventual bytes would match.
    rejected = False
    try:
        s.copy(2, 0, 0, 1)
    except AssertionError:
        rejected = True
    assert rejected
    return {'off_cycle_donor_survives_until_fixup': True,
            'slab_pointer_is_not_a_certificate': True,
            'source_hole_rejected': True, 'fixup_before_periodic_repeat': True}


def main():
    total = Counter()
    # Fixed pre-data budget: 2,000 small + 32 actual-size scenarios, three job orders.
    for seed in range(2000):
        total.update(scenario(seed, [4, 8, 16, 32][seed % 4]))
    for seed in range(32):
        total.update(scenario(10000 + seed, 4096))
    result = {'verdict': 'EXACT-STORAGE-MODEL-ONLY', 'small_cases': 2000,
              'slab4096_cases': 32, 'job_orders_per_case': 3,
              'counters': dict(sorted(total.items())), 'witnesses': witnesses(),
              'model_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest()}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == '__main__':
    main()
