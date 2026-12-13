"""Where the exact optimal reader departs from Smart LTR (2026-12-11-2115-seat-a-greedy-reader#1).

Rebuilds Seat C's exact three-start minimax (exchange-seat-c/three-start-orientation/verify.py,
`exact_3start`) over every endpoint-fixed tape of m pairs, but keeps the chosen query at each
state. For every tape on which Smart LTR pays more than the optimum, it walks the optimal
tree and Smart LTR's trace side by side and reports the first divergent query, with the
known orientation bits and the eligible ranks at that moment.

Rank r < m is the a record of pair r, r >= m the b record of pair r - m.
"""
import sys
from collections import Counter, defaultdict
from functools import cache
from itertools import product
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
SEATC = run_path(str(PROBES / "exchange-seat-c/three-start-orientation/verify.py"))
MODEL = run_path(str(PROBES / "exchange-seat-b/smart-ltr-periods/check.py"))
BITS_READ = MODEL["BITS_READ"]


def build(m):
    tapes, tables, offer_masks = [], [], []
    for c in product((0, 1), repeat=m - 2):
        bits = (1, *c, 1)
        _, recs, offs = SEATC["records_for_paired_bits"](list(bits))
        tapes.append(bits); tables.append(recs)
        masks = []
        for x in range(2 * m):
            mk = 0
            for y in offs[recs[x]]:
                mk |= 1 << y
            masks.append(mk)
        offer_masks.append(masks)
    return tapes, tables, offer_masks


def solver(tables, offer_masks):
    n_addrs = len(tables[0])

    def split(pool, x):
        groups = defaultdict(int)
        p = pool
        while p:
            lsb = p & -p
            i = lsb.bit_length() - 1
            p ^= lsb
            groups[tables[i][x]] |= 1 << i
        return groups

    @cache
    def choose(pool, elig, depth):
        """A query x such that every child fits in depth-1, preferring the lowest rank; None if impossible."""
        if pool.bit_count() <= 1:
            return -1
        if depth == 0 or pool.bit_count() > 4 ** depth:
            return None
        for x in range(n_addrs):
            if not elig >> x & 1:
                continue
            groups = split(pool, x)
            ok, useful = True, len(groups) > 1
            for sub in groups.values():
                i = (sub & -sub).bit_length() - 1
                ne = elig | offer_masks[i][x]
                useful |= ne != elig
                if choose(sub, ne, depth - 1) is None:
                    ok = False
                    break
            if ok and useful:
                return x
        return None

    def depth_of(pool, elig):
        d = 0
        while choose(pool, elig, d) is None:
            d += 1
        return d

    return choose, depth_of, split


def known_after(m, tape, ranks, tables, idx):
    known = ["?"] * m
    known[0] = known[-1] = "1"
    for r in ranks:
        for j, b in BITS_READ(m, r, tables[idx][r]).items():
            known[j] = str(b)
    return "".join(known)


def main():
    for m in [int(x) for x in sys.argv[1:]] or [12]:
        tapes, tables, offer_masks = build(m)
        choose, depth_of, split = solver(tables, offer_masks)
        everything = (1 << len(tapes)) - 1
        start = (1 << 0) | (1 << m) | (1 << (2 * m - 1))
        opt = depth_of(everything, start)
        firsts = Counter()
        worse = 0
        examples = []
        for idx, bits in enumerate(tapes):
            smart = [r for _, r, _, _ in MODEL["read"](bits, trace=True)[1]]
            if len(smart) <= opt:
                continue
            worse += 1
            pool, elig, d, path = everything, start, opt, []
            for step, r_smart in enumerate(smart):
                x = choose(pool, elig, d)
                if x != r_smart:
                    kn = known_after(m, bits, path, tables, idx)
                    el = sorted(y for y in range(2 * m) if elig >> y & 1)
                    firsts[(step, r_smart, x)] += 1
                    if len(examples) < 6:
                        examples.append((("".join(map(str, bits))), step, kn, r_smart, x, el))
                    break
                groups = split(pool, x)
                sub = next(s for s in groups.values() if s >> idx & 1)
                elig |= offer_masks[idx][x]
                pool, d = sub, d - 1
                path.append(x)
        print(f"m={m}: optimum {opt}; Smart LTR pays more on {worse} of {len(tapes)} tapes")
        print("  first divergence (step, Smart's rank, optimum's rank): count")
        for k, v in firsts.most_common(10):
            print(f"    {k}: {v}")
        print("  examples: tape | step | known bits before it | Smart's rank | optimum's rank | eligible ranks")
        for e in examples:
            print("   ", *e)


if __name__ == "__main__":
    main()
