"""Two-ended variants of Smart LTR, prompted by the exact optimum's first departure at m = 12.

At m = 12 the optimum's only departures from Smart LTR are on 111000000011 and 111000000111.
After four calls (sites 0-5 known) Smart LTR reads the left border record 6, while the
optimum reads the record of site 10, the border of the unknown run counted from the
right end. These readers keep Seat B's replica of Smart LTR
(smart-ltr-periods/check.py) and add the mirrored moves at the right frontier g (the
largest unknown site):
    right middle = the record of g-1 if g-1 is unknown and eligible,
    right border = the record of g if eligible.
Variants (order of preference; Smart's singleton and left-neighbour moves kept):
    smart : Lmid, single, Lbord, Lnbr                      (Smart LTR itself)
    V1    : Lmid, single, Rbord, Lbord, Lnbr               (right border before left border)
    V2    : Lmid, Rmid, single, Rbord, Lbord, Lnbr
    V3    : Lmid, Rmid, single, Lbord, Rbord, Lnbr
    V4    : Lmid, single, Lnbr, Lbord                      (m = 16 departure: known neighbour first)
    V5    : Lmid, single, Rbord, Lnbr, Lbord               (both departures)
Every query is asserted eligible and every bit asserted correct.
"""
import sys
from itertools import product
from multiprocessing import Pool
from pathlib import Path
from random import Random
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
MODEL = run_path(str(PROBES / "exchange-seat-b/smart-ltr-periods/check.py"))
TILES = run_path(str(PROBES / "exchange-seat-b/smart-ltr-tiles/check.py"))
FAMILY, BITS_READ = MODEL["FAMILY"], MODEL["BITS_READ"]
JOIN = FAMILY["join_cycles"]
ORDERS = {
    "smart": ("Lmid", "single", "Lbord", "Lnbr"),
    "V1": ("Lmid", "single", "Rbord", "Lbord", "Lnbr"),
    "V2": ("Lmid", "Rmid", "single", "Rbord", "Lbord", "Lnbr"),
    "V3": ("Lmid", "Rmid", "single", "Lbord", "Rbord", "Lnbr"),
    "V4": ("Lmid", "single", "Lnbr", "Lbord"),
    "V5": ("Lmid", "single", "Rbord", "Lnbr", "Lbord"),
}


def read(bits, variant):
    m = len(bits)
    _, records, offers = FAMILY["ORACLE"](bits)
    known = [None] * m
    known[0] = known[-1] = 1
    remain = m - 2
    eligible = {0, m, 2 * m - 1}
    queried, solitary = set(), set()

    def available(j):
        if 0 <= j < m:
            if j in eligible and j not in queried:
                return j
            if m + j in eligible and m + j not in queried:
                return m + j
        return None

    calls = 0
    f, g = 1, m - 2
    while remain:
        while known[f] is not None:
            f += 1
        while known[g] is not None:
            g -= 1
        chosen = None
        for move in ORDERS[variant]:
            if move == "Lmid" and f + 1 < m - 1 and known[f + 1] is None:
                chosen = available(f + 1)
            elif move == "Rmid" and g - 1 > 0 and known[g - 1] is None:
                chosen = available(g - 1)
            elif move == "single":
                cands = {r for j in solitary for r in (j, m + j) if r in eligible and r not in queried}
                if cands:
                    chosen = cands.pop() if len(cands) == 1 else next(r for r in eligible if r in cands)
            elif move == "Lbord":
                chosen = available(f)
            elif move == "Rbord":
                chosen = available(g)
            elif move == "Lnbr":
                left = f - 1
                r = left if known[left] else m + left
                if r in eligible and r not in queried:
                    chosen = r
            if chosen is not None:
                break
        if chosen is None:
            for r in sorted(eligible - queried):
                if any(known[j] is None for j in BITS_READ(m, r, records[r])):
                    chosen = r
                    break
        assert chosen is not None and chosen in eligible and chosen not in queried
        queried.add(chosen)
        calls += 1
        rec = records[chosen]
        eligible.update(offers[rec])
        for j, bit in BITS_READ(m, chosen, rec).items():
            assert bit == bits[j]
            if known[j] is None:
                remain -= 1
                known[j] = bit
                solitary.discard(j)
                for k in (j - 1, j + 1):
                    if 0 < k < m - 1 and known[k] is None and known[k - 1] is not None and known[k + 1] is not None:
                        solitary.add(k)
    assert known == list(bits)
    return calls


def ex(bits, v):
    return read(bits, v) - 3 * len(bits) / 4


def exhaustive(args):
    m, v = args
    return max(read((1, *c, 1), v) for c in product((0, 1), repeat=m - 2))


def climb(args):
    v, m, start, seed = args
    rng = Random(seed)
    bits = [int("11101100"[i % 8]) for i in range(m)] if start else [0] * m
    bits[0] = bits[-1] = 1
    q = ex(bits, v)
    for _ in range(40 * m):
        old = bits[:]
        if rng.random() < 0.5:
            j = rng.randrange(1, m - 1); bits[j] ^= 1
        else:
            for j in rng.sample(range(1, m - 1), 2): bits[j] ^= 1
        q2 = ex(bits, v)
        if q2 >= q: q = q2
        else: bits = old
    return q, ex(JOIN(bits)[0], v)


def main():
    part = sys.argv[1] if len(sys.argv) > 1 else "all"
    variants = list(ORDERS)
    rng = Random(20261211)
    with Pool() as pool:
        if part in ("all", "exh"):
            print("Exhaustive worst cost over endpoint-fixed tapes (optimum = ceil(3m/4) - 1 through m = 19)")
            print(" m  opt  " + "  ".join(f"{v:>5}" for v in variants))
            for m in range(8, 17):
                worst = pool.map(exhaustive, [(m, v) for v in variants])
                print(f"{m:2} {-(-3*m//4) - 1:4}  " + "  ".join(f"{w:5}" for w in worst), flush=True)
        if part in ("all", "fam"):
            n = 128 * 16
            fams = {"tiled 49/128": TILES["repaired"](16)[1],
                    "1110/1100": MODEL["pattern"](n, "1110", "1100")[0],
                    "all-zero": MODEL["pattern"](n, "0", "0")[0],
                    "A climbed 2048": JOIN([int(c) for c in (PROBES / "exchange-seat-a/smart-ltr-search/twolevel-tape-2048-f16.txt").read_text().strip()])[0],
                    "random": JOIN([1] + [rng.randrange(2) for _ in range(n // 2 - 2)] + [1])[0]}
            print("\nFamilies: excess per pair on valid columns")
            print(f"{'family':16}" + "  ".join(f"{v:>9}" for v in variants))
            for k, b in fams.items():
                print(f"{k:16}" + "  ".join(f"{ex(b, v)/len(b):+9.5f}" for v in variants), flush=True)
        if part in ("all", "climb"):
            print("\nClimb (one/two-bit moves, 40 steps/site, 4 seeds x 2 starts): best raw / valid excess over 3m/4")
            for m in (128, 256):
                row = []
                for v in variants:
                    res = pool.map(climb, [(v, m, st, 13 * m + k) for st in (0, 1) for k in range(4)])
                    row.append(f"{max(r[0] for r in res):+5.1f}/{max(r[1] for r in res):+5.1f}")
                print(f"m={m:4}  " + "  ".join(f"{v}: {r}" for v, r in zip(variants, row)), flush=True)


if __name__ == "__main__":
    main()
