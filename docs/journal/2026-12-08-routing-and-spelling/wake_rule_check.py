"""17:01Z, Proposition 4 and the paid choice.
(1) A worklist free closure that, after each move, re-tests only the corners at the current top and bottom ends of
    the surviving participants reaches the global free closure (same step count, quiescent, same collapsed normal
    form); re-tests per free move are reported.
(2) Free-first schedules with three paid choices (largest cell, shortest adjacent connection, rightmost corner)
    against the exact optimum."""

import collections, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rauzy_lane_packet_check import geometry, moves, step, landing, footprint, ends
from rauzy_pieces import pieces, opt, single_cycle_columns
from connection_spectrum_check import structure, adjacent_length


def is_free(b, m):
    p = landing(b, m)
    return p is None or p in footprint(b)


def corner_of(b, m):
    i, _ = m
    return b[i].top + b[i].width


def closure_global(b):
    n = 0
    while True:
        fr = [m for m in moves(b) if is_free(b, m)]
        if not fr:
            return n
        step(b, fr[0])
        n += 1


def closure_events(b):
    ready = collections.deque(corner_of(b, m) for m in moves(b))
    n = retests = 0
    while ready:
        c = ready.popleft()
        top, bot = ends(b)
        if c not in top or c not in bot or top[c] == bot[c]:
            continue
        m = (top[c], bot[c])
        if not is_free(b, m):
            continue
        step(b, m)
        n += 1
        for k in m:
            if k in b:
                ready.append(b[k].top + b[k].width)
                ready.append(b[k].bottom + b[k].width)
                retests += 2
    return n, retests


def collapsed(b):
    rows = sorted(r for x in b.values() for r in range(x.top, x.top + x.width))
    idx = {r: k for k, r in enumerate(rows)}
    return sorted((idx[x.top], idx[x.bottom], x.width) for x in b.values())


def run(b, policy):
    S = U = 0
    while True:
        S += closure_global(b)
        ms = moves(b)
        if not ms:
            return S, U
        if policy == "largest":
            m = max(ms, key=lambda m: (min(b[m[0]].width, b[m[1]].width), corner_of(b, m)))
        elif policy == "rightmost":
            m = max(ms, key=lambda m: corner_of(b, m))
        else:
            st = structure(b)
            m = min(
                ms,
                key=lambda m: (
                    adjacent_length(b, m, st),
                    -min(b[m[0]].width, b[m[1]].width),
                    -corner_of(b, m),
                ),
            )
        step(b, m)
        S += 1
        U += 1


if __name__ == "__main__":
    agree = tot = rt = fm = 0
    for col, b in single_cycle_columns(((2, 12), (3, 8), (4, 7))):
        g = dict(b)
        e = dict(b)
        n1 = closure_global(g)
        n2, r2 = closure_events(e)
        tot += 1
        rt += r2
        fm += n2
        agree += (
            n1 == n2 and not [m for m in moves(e) if is_free(e, m)] and collapsed(g) == collapsed(e)
        )
    print(f"event closure = global closure: {agree}/{tot}; re-tests per free move {rt / fm:.2f}")
    U = collections.Counter()
    optimal = collections.Counter()
    N = 0
    for col, b in single_cycle_columns():
        N += 1
        best = opt(b)
        r2 = pieces(col, 2)
        U["optimum"] += best - (r2 - 1)
        for pol in ("largest", "shortest", "rightmost"):
            S, u = run(dict(b), pol)
            assert S - u == r2 - 1
            U[pol] += u
            optimal[pol] += S == best
    print(f"{N} columns, total U: {dict(U)}; optimal columns: {dict(optimal)}")
