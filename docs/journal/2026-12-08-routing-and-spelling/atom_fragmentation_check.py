"""17:01Z, Theorem 2 and its grammar form.
Atoms A_xy = top(y) ∩ image(x), the r_2 occurrences classes of the band digram xy. Along random schedules:
 (1) every cell (the deleted narrower tile) lies inside one atom of the initial exchange, the cells and the terminal
     row partition the rows, and U = sum_{d != d*} (k_d - 1) + k_{d*};
 (2) with the rule nu <- beta.alpha (bottom band's word, then top band's word) the terminal band's word is a rotation
     of the band word, and U - (number of rules repeating a junction digram) is 0 or 1; per step the two markers are
     tabulated to show that the correspondence is global only."""

import collections, os, random, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rauzy_lane_packet_check import geometry, moves, step, landing, footprint
from rauzy_pieces import pieces, lf_of, single_cycle_columns


def band_word(col, b):
    lab = {}
    for i, x in b.items():
        for j in range(x.width):
            lab[x.top + j] = i
    lf = lf_of(col)
    w = []
    y = 0
    for _ in range(len(col)):
        w.append(lab[y])
        y = lf[y]
    return w


if __name__ == "__main__":
    spec = ((2, 12), (3, 8), (4, 7))
    rng = random.Random(5)
    ok = tot = 0
    for col, b in single_cycle_columns(spec):
        lab = {}
        pinv = {}
        for i, x in b.items():
            for t in range(x.width):
                lab[x.top + t] = i
                pinv[x.bottom + t] = x.top + t
        Q = {y: (lab[pinv[y]], lab[y]) for y in lab}
        for _ in range(2):
            bb = dict(b)
            cells = []
            U = 0
            while True:
                ms = moves(bb)
                if not ms:
                    break
                m = rng.choice(ms)
                p = landing(bb, m)
                U += p is not None and p not in footprint(bb)
                i, j = m
                a, c_ = bb[i], bb[j]
                c = a.top + a.width
                w = min(a.width, c_.width)
                cells.append(list(range(c - w, c)))
                step(bb, m)
            ((fin,),) = [(x.top,) for x in bb.values()]
            tot += 1
            single = all(len({Q[y] for y in C}) == 1 for C in cells)
            covered = sorted([y for C in cells for y in C] + [fin]) == sorted(lab)
            k = collections.Counter(Q[C[0]] for C in cells)
            dstar = Q[fin]
            atoms = set(Q.values())
            excess = sum(k[d] - 1 for d in atoms if d != dstar) + k[dstar]
            ok += (
                single
                and covered
                and U == excess
                and len(atoms) == pieces(col, 2)
                and all(k[d] >= 1 for d in atoms if d != dstar)
            )
    print(
        f"{ok}/{tot} schedules: cells inside one initial atom, cells + terminal row partition the rows, U = excess fragmentation"
    )
    rng = random.Random(3)
    diff = collections.Counter()
    final_ok = runs = 0
    PS = collections.Counter()
    for col, b in single_cycle_columns(spec):
        w0 = band_word(col, b)
        words = {i: (i,) for i in b}
        seen = set()
        rep = 0
        U = 0
        while True:
            ms = moves(b)
            if not ms:
                break
            m = rng.choice(ms)
            i, j = m
            p = landing(b, m)
            paid = p is not None and p not in footprint(b)
            U += paid
            d = (words[j][-1], words[i][0])
            PS[(paid, d in seen, p is None)] += 1
            rep += d in seen
            seen.add(d)
            nw = words[j] + words[i]
            tgt = i if b[j].width > b[i].width else j
            words[tgt] = nw
            step(b, m)
        ((kk,),) = [(x,) for x in b]
        fw = words[kk]
        runs += 1
        final_ok += any(list(fw) == w0[s:] + w0[:s] for s in range(len(w0)))
        diff[U - rep] += 1
    print(
        f"{runs} schedules: terminal word a rotation of the band word in {final_ok}; U - repeated junctions: {dict(diff)}"
    )
    print("per step (paid, junction repeated, tie):", sorted(PS.items()))
