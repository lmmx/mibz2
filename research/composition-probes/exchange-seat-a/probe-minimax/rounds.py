"""Rounds (serial depth) for interval probes when every eligible probe in a round is issued
together. Same contract as intervals.py (Seat B, 22:07): in each round the reader queries every
eligible rank not inside a received interval (one probe per distinct containing record), and
stops when all columns consistent with the transcript decode rotation q identically.

Querying everything eligible is optimal for rounds (information only accumulates), so the
schedule is determined per column; the class worst case is the maximum over columns of the
first round after which the consistent set's texts agree. Total probes for that schedule are
also reported (the work this depth costs). Usage: python3 -B rounds.py SIGMA NMAX
"""
import sys
from itertools import product
from intervals import records, one_cycle
import os
PS = tuple(int(x) for x in os.environ.get("STRIDES", "1,2").split(","))


def main():
    sigma, nmax = int(sys.argv[1]), int(sys.argv[2])
    print('sigma,n,hist,q,r,p,columns,worst_rounds,worst_probes_in_parallel_schedule')
    for n in range(2, nmax + 1):
        classes = {}
        for L in product(range(sigma), repeat=n):
            if len(set(L)) < 2:
                continue
            for p in PS:
                psi, r, cell_of = records(list(L), sigma, p)
                if not one_cycle(psi):
                    break
                hist = tuple(L.count(c) for c in range(sigma))
                F = [c for c in range(sigma) for _ in range(hist[c])]
                for q in range(n):
                    t, x = [], q
                    for _ in range(n):
                        t.append(F[x]); x = psi[x]
                    classes.setdefault((hist, q, r, p), []).append((tuple(t), tuple(cell_of)))
        for (hist, q, r, p), cols in sorted(classes.items()):
            worst_rounds = worst_probes = 0
            for idx, (text, cells) in enumerate(cols):
                received, rounds, probes = set(), 0, 0
                S = set(range(len(cols)))
                while len({cols[i][0] for i in S}) > 1:
                    covered = {x for (l, u, *t) in received for x in range(l, u)}
                    elig = {q}
                    for (l, u, *t) in received:
                        elig.update(range(l, u))
                        for ti in t:
                            elig.update(range(ti, ti + u - l))
                    new = {cells[x] for x in elig - covered}
                    assert new, 'stuck'
                    rounds += 1
                    probes += len(new)
                    # one probe per distinct record reached this round
                    queried = elig - covered
                    received |= new
                    S = {i for i in S if all(cols[i][1][x] == cells[x] for x in queried)}
                worst_rounds = max(worst_rounds, rounds)
                worst_probes = max(worst_probes, probes)
            h = '-'.join(map(str, hist))
            print(f'{sigma},{n},{h},{q},{r},{p},{len(cols)},{worst_rounds},{worst_probes}', flush=True)


if __name__ == '__main__':
    main()
