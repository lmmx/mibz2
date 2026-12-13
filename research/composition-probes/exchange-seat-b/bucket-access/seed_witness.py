"""Shrink and verify the finite obstruction to one adaptively chosen extra seed."""
from collections import defaultdict
from functools import cache
from itertools import combinations
from random import Random
from check import decide, prepare

FIRST = 'aaaaabbbbbcc'
K = (2,3,1)
Q, BASE = 5, 3


def candidates():
    ranks = range(len(FIRST))
    rows = []
    for cs in combinations(ranks, 2):
        for aa in combinations([i for i in ranks if i not in cs], 5):
            last = ''.join('c' if i in cs else 'a' if i in aa else 'b' for i in ranks)
            data = prepare(last)
            if data and tuple(data[2][c] for c in 'abc')==K:
                rows.append((last,data[1]))
    return rows


def shrink(rows):
    rng = Random(616)
    best = rows
    for _ in range(32):
        order = rows.copy()
        rng.shuffle(order)
        keep = list(order)
        for item in order:
            smaller = [x for x in keep if x[0]!=item[0]]
            if not decide(FIRST,smaller,Q,BASE,defer_seed=True):
                keep = smaller
        if len(keep)<len(best):
            best = keep
    return sorted(best)


def check_first_moves(rows):
    """Independent set-based minimax on just the six certificate columns."""
    starts = {FIRST.index(c) for c in 'abc'}
    def branches(pool, eligible, covered, bonus, x):
        groups = defaultdict(list)
        for i in pool:
            groups[rows[i][1][x]].append(i)
        for rec, group in groups.items():
            lo, hi, start = rec
            nxt = hi if hi < len(FIRST) and FIRST[hi]==FIRST[lo] else FIRST.index(FIRST[lo])
            opened = eligible | frozenset(range(start,start+hi-lo)) | {nxt}
            yield rec, tuple(group), (opened, covered|frozenset(range(lo,hi)), bonus and x in eligible)

    @cache
    def need(pool,eligible,covered,bonus):
        if len(pool)<=1:
            return 0
        options = (eligible | (starts if bonus else set())) - covered
        return 1+min(max(need(group,*state) for _,group,state in
                         branches(pool,eligible,covered,bonus,x)) for x in options)

    pool = tuple(range(len(rows)))
    eligible = frozenset({Q})
    covered = frozenset()
    assert need(pool,eligible,covered,True)==4
    for x in sorted(starts):
        costs = [(need(group,*state),rec,tuple(i+1 for i in group))
                 for rec,group,state in branches(pool,eligible,covered,True,x)]
        print('first',x,'worst remaining / reply / candidates',max(costs))


if __name__ == '__main__':
    pool = candidates()
    assert len(pool)==45
    keep = shrink(pool)
    assert not decide(FIRST,keep,Q,3,defer_seed=True)
    assert decide(FIRST,pool,Q,4,defer_seed=True)
    for i in range(len(keep)):
        assert decide(FIRST,keep[:i]+keep[i+1:],Q,3,defer_seed=True)
    print('public class',len(pool),'inclusion-minimal certificate',len(keep))
    for last,_ in keep:
        print(last,prepare(last)[3][Q])
    check_first_moves(keep)
