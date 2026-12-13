"""Co-evolve five-fact frontier rules against an adversarial climb (2026-12-11-2010-seat-a-frontier-rules#1).

Same reader as rules.py (Seat B's replica of Smart LTR), but when both the middle f+1 and
the frontier f are legal the choice depends on five observable facts:
    k2, e2 = site f+2 disclosed / has an eligible record,
    k3, e3 = the same for f+3,
    par    = parity of f.
That is 32 states (2^32 rules). Loop:
  1. rule search: from the current rule, single-state flips that lower the worst excess over
     the adversary pool + Seat B's tiled family + repaired 1110/1100 (all valid columns);
  2. adversary: hill-climb tapes at ADV_M pairs against the new rule (Seat A's climber,
     4 seeds, two starts); add the best raw and joined tapes to the pool.
Reports each round's rule, its pool score and the adversary's new excess. A rule that ends
with family excess <= 0 and adversarial excess no worse than Smart LTR's would be a
candidate uniform 3N/8 reader; if the adversary keeps winning, that is evidence that bounded
five-fact windows do not suffice.
"""
import sys
from itertools import product
from multiprocessing import Pool
from pathlib import Path
from random import Random
from runpy import run_path

HERE = Path(__file__).resolve().parent
PROBES = HERE.parents[1]
MODEL = run_path(str(PROBES / "exchange-seat-b/smart-ltr-periods/check.py"))
TILES = run_path(str(PROBES / "exchange-seat-b/smart-ltr-tiles/check.py"))
FAMILY, BITS_READ = MODEL["FAMILY"], MODEL["BITS_READ"]
JOIN = FAMILY["join_cycles"]
STATES = list(product((0, 1), repeat=5))  # (k2, e2, k3, e3, par)
ADV_M = int(sys.argv[1]) if len(sys.argv) > 1 else 128
ROUNDS = int(sys.argv[2]) if len(sys.argv) > 2 else 10
STEPS_PER_SITE = 60


def read_rule(bits, rule):
    m = len(bits)
    _, records, offers = FAMILY["ORACLE"](bits)
    known = [None] * m
    known[0] = known[-1] = 1
    remain = m - 2
    eligible = {0, m, 2 * m - 1}
    queried, solitary = set(), set()
    front = 1

    def available(j):
        if j in eligible and j not in queried:
            return j
        if m + j in eligible and m + j not in queried:
            return m + j
        return None

    def facts(j):
        if j >= m:
            return 1, 0
        return int(known[j] is not None), int(available(j) is not None)

    while remain:
        while known[front] is not None:
            front += 1
        chosen = None
        middle = available(front + 1) if front + 1 < m - 1 and known[front + 1] is None else None
        border = available(front)
        if middle is not None and border is not None:
            state = (*facts(front + 2), *facts(front + 3), front % 2)
            chosen = middle if rule[state] == "M" else border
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
        if chosen is None:
            for r in sorted(eligible - queried):
                if any(known[j] is None for j in BITS_READ(m, r, records[r])):
                    chosen = r
                    break
        assert chosen is not None and chosen in eligible and chosen not in queried
        queried.add(chosen)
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
    return len(queried)


def excess(bits, rule):
    return read_rule(bits, rule) - 3 * len(bits) / 4


def climb(args):
    rule, m, start, seed = args
    rng = Random(seed)
    bits = [int("11101100"[i % 8]) for i in range(m)] if start else [0] * m
    bits[0] = bits[-1] = 1
    q = excess(bits, rule)
    for _ in range(STEPS_PER_SITE * m):
        old = bits[:]
        if rng.random() < 0.5:
            j = rng.randrange(1, m - 1); bits[j] ^= 1
        else:
            for j in rng.sample(range(1, m - 1), 2): bits[j] ^= 1
        q2 = excess(bits, rule)
        if q2 >= q: q = q2
        else: bits = old
    joined = JOIN(bits)[0]
    return q, excess(joined, rule), bits, joined


def pool_score(rule, pool_tapes):
    return max(excess(b, rule) / len(b) for b in pool_tapes)


def name(rule):
    return "".join(rule[s] for s in STATES)


def main():
    families = [TILES["repaired"](16)[1], MODEL["pattern"](128 * 16, "1110", "1100")[0]]
    adversary = []
    start = sys.argv[3] if len(sys.argv) > 3 else "smart"
    rng = Random(9 + len(start))
    if start == "smart":
        rule = {s: "M" for s in STATES}
    elif start == "frontier":
        rule = {s: "B" for s in STATES}
    else:  # random start
        r0 = Random(int(start))
        rule = {s: r0.choice("MB") for s in STATES}
    print(f"adversary m={ADV_M}, {STEPS_PER_SITE} steps/site, 4 seeds x 2 starts per round; states (k2,e2,k3,e3,par)")
    print("round  rule                              families/pair  pool/pair   adversary raw  joined")
    with Pool() as workers:
        for rnd in range(ROUNDS + 1):
            tapes = families + adversary
            best = pool_score(rule, tapes)
            improved = True
            while improved:  # first-improvement local search over single-state flips, random order
                improved = False
                for s in rng.sample(STATES, len(STATES)):
                    trial = dict(rule); trial[s] = "B" if rule[s] == "M" else "M"
                    sc = pool_score(trial, tapes)
                    if sc < best - 1e-12:
                        rule, best, improved = trial, sc, True
            fam = max(excess(b, rule) / len(b) for b in families)
            res = workers.map(climb, [(rule, ADV_M, st, 1000 * rnd + k) for st in (0, 1) for k in range(4)])
            raw = max(r[0] for r in res); jn = max(r[1] for r in res)
            top = max(res, key=lambda r: r[1])
            adversary += [top[3], max(res, key=lambda r: r[0])[2]]
            print(f"{rnd:5}  {name(rule)}  {fam:+.5f}      {best:+.5f}    {raw:+6.1f}        {jn:+6.1f}", flush=True)
    smart = {s: "M" for s in STATES}
    pool_tapes = families + adversary
    pairs = [(a, b) for i, a in enumerate(STATES) for b in STATES[i + 1:]]
    base = pool_score(rule, pool_tapes)
    better = 0
    for a, b in pairs:
        trial = dict(rule)
        for s in (a, b): trial[s] = "B" if rule[s] == "M" else "M"
        better += pool_score(trial, pool_tapes) < base - 1e-12
    print(f"start {start}: two-state changes of the final rule that lower the final pool score: {better} of {len(pairs)}")
    print(f"\nSmart LTR on the final pool: {pool_score(smart, families + adversary):+.5f}; "
          f"final rule: {pool_score(rule, families + adversary):+.5f}")


if __name__ == "__main__":
    main()
