"""17:01Z, Theorem 1 and Proposition 3.
Gaps of the current exchange (fixed coordinates, holes allowed) decompose into connections running from a bottom cut
to a top cut. Checks:
 (1) r_k = 1 + sum_s min(k, l_s) for k <= 6 (so r is concave and the spectrum is a second difference);
 (2) along random schedules, a strict move is free iff the connection at the far end of the narrower tile has
     length exactly 2, and paid iff it is longer."""

import collections, os, random, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rauzy_lane_packet_check import geometry, moves, step, landing, footprint
from rauzy_pieces import pieces, single_cycle_columns


def structure(bands):
    top_of = {}
    bot_of = {}
    pi = {}
    for i, b in bands.items():
        for j in range(b.width):
            top_of[b.top + j] = i
            bot_of[b.bottom + j] = i
            pi[b.top + j] = b.bottom + j
    D = sorted(top_of)
    assert sorted(bot_of) == D
    nxt = {D[k]: D[k + 1] for k in range(len(D) - 1)}
    gaps = [(D[k], D[k + 1]) for k in range(len(D) - 1)]
    topcut = {g for g in gaps if top_of[g[0]] != top_of[g[1]]}
    botcut = {g for g in gaps if bot_of[g[0]] != bot_of[g[1]]}
    chain = {}
    for g in botcut:
        ch = [g]
        h = g
        while h not in topcut:
            h = (pi[h[0]], pi[h[1]])
            assert nxt[h[0]] == h[1]
            ch.append(h)
        chain[g] = ch
    assert sum(len(c) for c in chain.values()) == len(gaps)
    end_of = {c[-1]: g for g, c in chain.items()}
    return D, topcut, botcut, chain, end_of


def adjacent_length(bands, move, S):
    D, tc, bc, chain, end_of = S
    i, j = move
    a, b = bands[i], bands[j]
    prev = {D[k + 1]: D[k] for k in range(len(D) - 1)}
    if a.width > b.width:
        x = b.bottom
        if x not in prev:
            return None
        g = (prev[x], x)
        assert g in bc
        return len(chain[g])
    if b.width > a.width:
        x = a.top
        if x not in prev:
            return None
        g = (prev[x], x)
        assert g in tc
        return len(chain[end_of[g]])
    return 0


if __name__ == "__main__":
    ok = tot = 0
    for col, b in single_cycle_columns():
        _, _, _, chain, _ = structure(b)
        L = [len(c) for c in chain.values()]
        tot += 1
        ok += all(pieces(col, k) == 1 + sum(min(k, l) for l in L) for k in range(1, 7))
    print(f"r_k = 1 + sum_s min(k, l_s), k <= 6: {ok} of {tot} single-cycle columns")
    rng = random.Random(7)
    stats = collections.Counter()
    for col, b in single_cycle_columns(((2, 12), (3, 8), (4, 7))):
        for _ in range(2):
            bb = dict(b)
            while True:
                ms = moves(bb)
                if not ms:
                    break
                m = rng.choice(ms)
                S = structure(bb)
                p = landing(bb, m)
                kind = "tie" if p is None else ("paid" if p not in footprint(bb) else "free")
                l = adjacent_length(bb, m, S)
                stats[
                    (
                        kind,
                        "edge" if l is None else ("l=2" if l == 2 else ("l>2" if l > 2 else "tie")),
                    )
                ] += 1
                step(bb, m)
            assert len(bb) == 1
    print("moves by (kind, adjacent connection length):", sorted(stats.items()))
