# Independent integration review, 10 December 2026

Reviewed PR #2998 at `1e621ef02b4a1e155b8cf7f22bd5662dfa0d27c3`.
The original README, checker, counts and verdict remain frozen.

## Reproduction and scope

`python3 research/synthesis/open-cache-deletion-contract/check.py` reproduced
the checked-in `results.json` byte for byte, with no working-tree change:
167,961 exhaustive deletion cases and 1,215 insertion cases. Source review
confirmed the three cache definitions, stable retained-event matching, packed
line boundaries and the labelled-permutation witness. The witness does not
establish BWT realizability or corpus prevalence.

An additional 4,096 deterministic cases passed with reordered retained events,
multiple physical-core domains, multiple sets and multiple inserted accesses:

```python
import importlib.util
import random

spec = importlib.util.spec_from_file_location(
    "audit", "research/synthesis/open-cache-deletion-contract/check.py"
)
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)
rng = random.Random(2998)
for case in range(4096):
    base = [(rng.randrange(3), rng.randrange(24))
            for _ in range(rng.randrange(1, 40))]
    kept = [i for i in range(len(base)) if rng.randrange(2)]
    rng.shuffle(kept)
    added = [(rng.randrange(len(kept) + 1),
              (rng.randrange(3), rng.randrange(24)))
             for _ in range(rng.randrange(9))]
    audit.paired(base, kept, added, sets=rng.choice([1, 2, 4, 8]),
                 ways=rng.choice([1, 2, 4]))
```

**Residency qualification:** the README's preceding-touch criterion and all
three implementations assume an initially empty cache. A supplied initial
resident LRU stack must be included in the history before applying that
criterion. A line initially resident can hit on its first observed access.
The accounting identity itself permits different initial states; it is an
identity between the resulting event indicators, not a residency theorem.

Storage correctness, demand-cache outcomes and physical latency are different
contracts. The copy witness checks equal bytes in a synthetic labelled cycle;
it does not validate Open slab lifetimes. The LRU models check exact line/set
histories; they do not measure cycles, prefetch, coherence or memory overlap.

## Current-journal reconciliation

Read current journal at `f5a6a26855acb0006303d4200a27974bb1fdd95b`,
including the 13:39 instruction screen, 13:55 independent Callgrind control
and 14:10 static-gap/lane-width result in `docs/journal/2026-12-08-exchange/`.
The earlier T113 parked wording is historical. T113 remains **STOP** for the
measured walk-time observation realizations; the static gap catalogue exists
but its measured contraction cost also loses. The 14:10 result explicitly
rejects a universal five-instruction floor across layouts and instruction
sets. This review preserves those scoped empirical stops and makes no new
instruction lower bound, Rust timing claim or physical i9 claim.

The 12:34 0.8% miss result in the original README is a historical sequential
model, not the current best estimate. Later source-control and shared-traffic
replays have different schedules and charged accesses. The paired identity
remains applicable to each complete matched trace without mixing their totals.

**Verdict:** accept the exact accounting prerequisite and executable falsifiers.
No candidate adoption, dense-table revival or workstation request follows.
The current edge-read dependency is the journal's plain Rust M2 K=4 versus K=8
instruction/overlap check under its existing work; this review takes no part of
that implementation. Any future copy candidate must earn its own fully paid
trace and instruction credit before physical qualification.
