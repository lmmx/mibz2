"""Observable frontier-vs-middle rules for Smart LTR (2026-12-11-1928-seat-b-tiled-overshoot#1).

`read_rule` is Seat B's replica of Seat C's Smart LTR (smart-ltr-periods/check.py `read`) with
one change: when both the middle site f+1 (unknown, eligible) and the frontier f (eligible)
are legal, a rule chooses between them from observable state only:
    k2  = orientation of site f+2 already disclosed,
    e2  = site f+2 has an eligible record,
    par = parity of f.
That is 8 states, so 256 deterministic rules; the all-"middle" rule is Smart LTR itself
(checked below to reproduce its address trace exactly). Every chosen rank is asserted
eligible, and every bit read is asserted equal to the tape, so every rule is a legal reader.

Each rule is scored on valid (cycle-joined) columns: Seat B's 49/128 tiled family, the
repaired 1110/1100 witness, the repaired all-zero tape, Seat A's 2,048-pair climbed tape,
and repaired random tapes. Score = worst (Q - 3m/4) / m over the families (m pairs, N = 2m).
"""
import sys
from collections import Counter
from itertools import product
from pathlib import Path
from random import Random
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
MODEL = run_path(str(PROBES / "exchange-seat-b/smart-ltr-periods/check.py"))
TILES = run_path(str(PROBES / "exchange-seat-b/smart-ltr-tiles/check.py"))
FAMILY = MODEL["FAMILY"]
BITS_READ = MODEL["BITS_READ"]
STATES = list(product((0, 1), repeat=3))  # (k2, e2, par)


def read_rule(bits, rule, trace=False):
    m = len(bits)
    _, records, offers = FAMILY["ORACLE"](bits)
    known = [None] * m
    known[0] = known[-1] = 1
    remain = m - 2
    eligible = {0, m, 2 * m - 1}
    queried = set()
    solitary = set()
    log = []
    front = 1

    def available(j):
        if j in eligible and j not in queried:
            return j
        if m + j in eligible and m + j not in queried:
            return m + j
        return None

    while remain:
        while known[front] is not None:
            front += 1
        chosen = None
        middle = available(front + 1) if front + 1 < m - 1 and known[front + 1] is None else None
        border = available(front)
        if middle is not None and border is not None:
            k2 = int(front + 2 < m and known[front + 2] is not None)
            e2 = int(front + 2 < m and available(front + 2) is not None)
            chosen = middle if rule[(k2, e2, front % 2)] == "M" else border
        elif middle is not None:
            chosen = middle
        if chosen is None:
            cands = {r for j in solitary for r in (j, m + j) if r in eligible and r not in queried}
            if cands:
                chosen = cands.pop() if len(cands) == 1 else next(r for r in eligible if r in cands)
        if chosen is None:
            chosen = border
        if chosen is None:
            left = front - 1
            r = left if known[left] else m + left
            if r in eligible and r not in queried:
                chosen = r
        if chosen is None:  # general legal fallback: any eligible record that discloses an unknown bit
            for r in sorted(eligible - queried):
                if any(known[j] is None for j in BITS_READ(m, r, records[r])):
                    chosen = r
                    break
        assert chosen is not None and chosen in eligible and chosen not in queried
        queried.add(chosen)
        rec = records[chosen]
        eligible.update(offers[rec])
        delta = 0
        for j, bit in BITS_READ(m, chosen, rec).items():
            assert bit == bits[j]
            if known[j] is None:
                delta += 1
                known[j] = bit
                solitary.discard(j)
                for k in (j - 1, j + 1):
                    if 0 < k < m - 1 and known[k] is None and known[k - 1] is not None and known[k + 1] is not None:
                        solitary.add(k)
        remain -= delta
        if trace:
            log.append(chosen)
    assert known == list(bits)
    return len(queried), log


def families(scale):
    rng = Random(20261211)
    out = {}
    _, joined, _, _ = TILES["repaired"](scale)
    out["tiled 49/128"] = joined
    n = 128 * scale
    out["1110/1100"] = MODEL["pattern"](n, "1110", "1100")[0]
    out["all-zero"] = MODEL["pattern"](n, "0", "0")[0]
    climbed = [int(c) for c in (PROBES / "exchange-seat-a/smart-ltr-search/twolevel-tape-2048-f16.txt").read_text().strip()]
    out["A climbed 2048"] = FAMILY["join_cycles"](climbed)[0]
    for i in range(2):
        raw = [1] + [rng.randrange(2) for _ in range(n // 2 - 2)] + [1]
        out[f"random {i}"] = FAMILY["join_cycles"](raw)[0]
    return out


def score(rule, fams):
    res = {}
    for name, bits in fams.items():
        q, _ = read_rule(bits, rule)
        m = len(bits)
        res[name] = (q - 3 * m / 4) / m
    return max(res.values()), res


def name(rule):
    return "".join(rule[s] for s in STATES)


def main():
    scale = int(sys.argv[1]) if len(sys.argv) > 1 else 32
    smart = {s: "M" for s in STATES}
    fams = families(scale)
    for bits in list(fams.values())[:4]:
        assert read_rule(bits, smart, True)[1] == [r for _, r, _, _ in MODEL["read"](bits, trace=True)[1]]
    print(f"Smart LTR (all-M) reproduces Seat B's `read` address traces on 4 families. Scale {scale} copies, "
          f"pairs per family: " + ", ".join(f"{k} {len(v)}" for k, v in fams.items()))
    print("states order (k2,e2,par):", STATES)
    rows = []
    for choice in product("MB", repeat=len(STATES)):
        rule = dict(zip(STATES, choice))
        worst, res = score(rule, fams)
        rows.append((worst, name(rule), res))
    rows.sort()
    print("\nrule      worst(Q-3m/4)/m   " + "  ".join(f"{k:>14}" for k in fams))
    base = next(r for r in rows if r[1] == "M" * 8)
    for worst, nm, res in rows[:12] + [base]:
        print(f"{nm}  {worst:+.5f}        " + "  ".join(f"{res[k]:+14.5f}" for k in fams))
    print(f"\n{sum(1 for r in rows if r[0] <= 0)} of {len(rows)} rules stay at or below 3m/4 on every family.")


if __name__ == "__main__":
    main()
