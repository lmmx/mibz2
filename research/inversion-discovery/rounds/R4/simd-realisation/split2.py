#!/usr/bin/env python3
"""R4 simd-realisation: timed lane simulation of seeded component splitting with the published-start rule.
Segment j of a component (seed rows every X rows) first walks the band STRADDLING its seed (to learn its end;
published when done, never emitted by j), then its owned bands (start in [seed_j, seed_j+1)) in order. Its last
owned band may straddle seed_j+1: the owner uses segment j+1's published walk if it has finished by then
(cost 0), else walks it again (duplicate). Lanes take segments greedily in queue order (blocks in sequence, at
most W blocks in flight); G groups of 8 lockstep lanes; a group pays 8 lane-steps per tick while any lane in it
is busy. Literal bands cost 0 lane-steps. Usage: python3 split2.py ID ..."""
import heapq
import sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/simd-realisation")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import bal, blocks as B, split  # noqa: E402


def segments(bs, w, bc, cstart, cend, X):
    lw = np.where(w > 1, w, 0).astype(np.int64)
    segs = []   # (straddle_cost, owned_costs list, owner_tail_flag) ; tail straddle handled via link to next seg
    for c in range(len(cstart)):
        lo, hi = np.searchsorted(bc, c, "left"), np.searchsorted(bc, c, "right")
        if lo == hi:
            continue
        c0, c1 = cstart[c], cend[c]
        sd = [c0] if (X is None or c1 - c0 <= X) else list(range(c0, c1, X))
        cuts = list(np.searchsorted(bs[lo:hi], sd, "left") + lo) + [hi]
        comp = []
        for j in range(len(sd)):
            strad = 0
            if j > 0:
                k = np.searchsorted(bs[lo:hi], sd[j], "right") - 1 + lo
                if bs[k] < sd[j]:
                    strad = int(lw[k])
            owned = [int(v) for v in lw[cuts[j]:cuts[j + 1]]]
            comp.append([strad, owned])
        # mark: last owned band of seg j is the straddler of seg j+1 iff seg j+1 has strad > 0 ... the straddler
        # of seg j+1 is the band containing seed_j+1, which starts before seed_j+1 -> it is seg j's last owned band
        for j in range(len(comp)):
            nxt = comp[j + 1][0] if j + 1 < len(comp) else 0
            tail_is_strad = (j + 1 < len(comp)) and (nxt > 0 or (j + 1 < len(comp) and comp[j + 1][0] == 0 and False))
            segs.append((comp[j][0], comp[j][1], tail_is_strad))
    return segs


def simulate(per_block_segs, G, W):
    lanes = 8 * G
    queue = [(k, s) for k, segs in enumerate(per_block_segs) for s in range(len(segs))]
    nb = len(per_block_segs)
    comp_t = [0] * nb                   # completion time of each block (max finish over its segments)
    free = [(0, l) for l in range(lanes)]
    heapq.heapify(free)
    busy = [[] for _ in range(lanes)]
    dup = 0

    def gate(k):                        # earliest start allowed for block k: blocks <= k-W complete
        return max(comp_t[:k - W + 1]) if k - W >= 0 else 0

    for qi, (k, s) in enumerate(queue):
        t, l = heapq.heappop(free)
        t = max(t, gate(k))
        strad, owned, tail = per_block_segs[k][s]
        t0 = t
        t += strad
        if owned:
            t += sum(owned[:-1])
            last = owned[-1]
            if tail and qi + 1 < len(queue):
                k2, s2 = queue[qi + 1]
                t_next = max(free[0][0] if free else t, gate(k2))
                pub = t_next + per_block_segs[k2][s2][0]
                if pub <= t:
                    last = 0
                else:
                    dup += last
            t += last
        busy[l].append((t0, t))
        comp_t[k] = max(comp_t[k], t)
        heapq.heappush(free, (t, l))
    paid = 0
    for g in range(G):
        iv = sorted(x for l in range(8 * g, 8 * g + 8) for x in busy[l] if x[1] > x[0])
        cur_s = cur_e = None
        for a, b in iv:
            if cur_e is None or a > cur_e:
                if cur_e is not None:
                    paid += cur_e - cur_s
                cur_s, cur_e = a, b
            else:
                cur_e = max(cur_e, b)
        if cur_e is not None:
            paid += cur_e - cur_s
    return paid * 8, dup


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1:]]
    per = []
    for i in ids:
        b = B.load(i); T = bal.piece_table(b)
        per.append(split.bands_with_starts(b, T))
    useful = sum(int(np.where(w > 1, w, 0).sum()) for _, w, _, _, _ in per)
    print(f"blocks {ids} useful {useful:,}")
    for X in (None, 256, 128, 64, 32, 16):
        segs = [segments(bs, w, bc, cs, ce, X) for bs, w, bc, cs, ce in per]
        nseeds = sum(len(s) for s in segs) - sum(len(cs) for _, _, _, cs, _ in per)
        strad = sum(x[0] for s in segs for x in s)
        out = []
        for G in (1, 2):
            for W in (1, 2):
                p, d = simulate(segs, G, W)
                out.append(f"G{G}W{W} waste {p/useful-1:+.3f} (dup {d/useful:.3f})")
        print(f"X={X}: extra seeds ~{nseeds:,} straddle walks {strad/useful:.3f} | " + " | ".join(out), flush=True)
