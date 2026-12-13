# T116: paying to learn a schedule

## Frozen question and decision rule (10 December 2026)

Can a full read of the retained-edge interior, used only to choose among the
recorded 129 four-lane orders, pay for its acquisition in cache fills? Grant
arbitrary cache warmth to the consumer and free selection; do not run another
anchor-order sweep or implement a predictor. Prove the warm-start credit for
set-associative LRU and independently exhaust small cases. Apply the bound to
the existing per-block receipt, with startup, tag mutations, refill scans and
retries already included. Report compulsory fills separately from refills.

Pins: `cdc749ef67a1012a96ac6f17d8c664941780c7fd` (`anchor_order.cpp`,
`anchor_order.csv`, `fold_layout.csv`) and
`adb22ddbaac7ac79c0687f90a51f44df57995489` (anchor counterexample and holdout).
Read through journal round 70 at `6a77f0a84d2e9cb93c20c315baa6df849e63e77d`.
The closest attempt is cdc749ef's free per-block hindsight ceiling; this adds
paid acquisition and bounds residual warmth, without selecting another order.

Decision rule: STOP only the full-trace acquisition explanation in the recorded
edge-only model if its optimistic lower bound exceeds stock. The full mixed
walk is UNSEPARATED unless its dictionary/storage traffic and dependency cost
are sufficient to decide the comparison. Read fixed-layout dictionary and
storage totals first; layout sensitivity is a separate check. Never identify
cache-fill arithmetic with wall time. No production, copy, or hardware queue
changes. Budget: one proof, exhaustive caches with capacities 1–3/alphabet 4/
trace lengths 0–6, one deterministic receipt reduction, at most 60 minutes.

This is a conditional bound, not a tested scheduling predictor: no learned
policy, training split, or holdout score is introduced. The old held-out
failure remains frozen. A future partial-information predictor still needs
charged observation and whole-window holdouts.

## Result: scoped STOP, full comparison UNSEPARATED

A full interior-edge prepass cannot pay for the recorded 129-order hindsight
ceiling **in the cold edge-only four-way LRU model**. Across 233 blocks it needs
at least **8,224,499 edge fills**, against stock **7,935,242**: at least **289,257
extra** (3.65%). This grants the consumer every possible benefit of a warm
cache and grants schedule selection, trace storage, and all additional control
work for free. The blockwise bound is strictly adverse on 192 blocks; this is
an aggregate STOP, not a claim that every block loses.

The complete mixed-traffic and dependent-time comparison is **UNSEPARATED**.
The result does not select a lane count or justify a new hardware experiment.

## Warm-start lemma and acquisition theorem

Fix a demand trace and an A-way LRU set. Compare empty initial state to any
valid initial state, without prefetch or intervening unrecorded accesses.
Before the first A distinct demanded lines have appeared, every line already
seen is more recent than every untouched initial line. Therefore both caches
hit on repeats. Only first demands can differ, by a warm hit instead of a cold
miss. After those first A distinct lines, both LRU states are exactly the same
last A distinct demands. Thus the warm saving is between zero and
`min(A, distinct demanded lines in the set)`. Sum independently over sets.
The maximum credit is sharp; preloading those first distinct lines attains it.

Let C be distinct edge lines, B the stock cold fill count, and O the minimum
cold fill count over the **recorded** order family. Let W be the summed
warm-credit cap. A full acquisition pass starting cold must load all C lines.
Regardless of the order it then selects, the consumer needs at least O − W
edge fills. Therefore combined edge fills are at least `C + max(0, O − W)`.
All C compulsory fills occur by the end of acquisition; the consumer's bound
is entirely a lower bound on refills of those lines. The consumer may use the
best order separately for every block. No computable selection policy is
assumed or inferred from O.

| Edge ledger, 233 blocks | Fills |
|---|---:|
| Compulsory acquisition, C | 1,660,579 |
| Stock cold walk, B | 7,935,242 |
| Free per-block family optimum, O | 7,518,262 |
| Maximum consumer warmth, W | 954,342 |
| Combined refill lower bound, O − W | 6,563,920 |
| Combined edge lower bound | 8,224,499 |

The capacity shortcut `233 × 4096` is 26 fills looser than W: a small block has
sets with fewer than four distinct edge lines. The checker uses the sharper
per-set count. It checks 344,043 small trace/initial-state pairs, capacities
1–3, and reaches equality at each capacity. The proof covers any capacity and
set count; the finite check is a separate falsification aid.

## What is charged, and what cannot be concluded

`anchor_order.cpp::run` already charges anchor tagging/restoration, immediate
lane starts, their lookahead, full batch issue including aborted batches,
refill scans, repeated tag reads, swap removal, and completion. They are in B
and O, not a hidden rebate. C is only a lower bound on acquisition: additional
startup, tags, retries, refills, recording writes/reads and selection work
must be added by an actual policy. Making these nonnegative extras zero is
an explicit oracle relaxation used to prove the scoped STOP, not a cost
estimate. If acquisition is already paid by construction, or emits the answer
and eliminates the second walk, the theorem's extra-pass premise does not
hold. It also does not rule out a cheap partial probe, another schedule family,
reused traces across repeated decodes, a different cache, or different lane
counts.

The no-copy M2 **fixed layout (dictionary=0, storage=0)** receipt is:

| Shared-cache stock stream | Fills |
|---|---:|
| Edges | 11,486,397 |
| Dictionary (lengths, inline and long words) | 1,332,709 |
| Slabs, flushes, chunk indices and encoded assembly | 7,076,387 |
| Total | 19,895,493 |

These arrays compete in one cache. The extra **3,551,155 edge fills** versus
the edge-only stock already exceed the edge-only scheduling ceiling. It is
invalid to subtract the edge-only ceiling from this mixed total. Inserting
disjoint dictionary/storage references into a fixed edge trace cannot improve
LRU edge reuse distance, so the edge lower bound remains a lower bound on the
candidate's edge component. But its actual mixed edge stream, dictionary and
storage changes are unknown. Even the optimistic bound leaves **11,670,994**
fills for everything else before reaching the mixed baseline, so it cannot
reject or accept the complete policy. Dictionary and storage are thus retained
in the fixed-layout ledger, not silently charged zero for a full result.

Only after that ledger, the checker reads the existing nine layouts. Their
stock totals range from 19,322,350 to 19,895,493. The minimum-total layout has
11,496,804 edge fills, higher than the fixed-layout stock. This is recorded
sensitivity, not a search or a newly selected layout. It supplies no missing
mixed oracle.

Finally, fills are not dependent-chain cost. Full trace discovery must obey
actual successor dependencies or pay for an alternative acquisition; recording
and using the trace also consumes instructions and bandwidth. The bound grants
all those costs zero and therefore does not decide latency overlap. A complete
T116 result needs the paired lane-count event stream and charged dependency
schedule, including dictionary dependencies; a shorter miss streak alone is
not a clock. No i9 wall time or Callgrind instruction result is claimed here.

## Reproduce and continuation

From the repository root (Python standard library only):

```sh
python3 research/synthesis/t116-trace-acquisition-bound/check.py > /tmp/t116-bound.json
cmp /tmp/t116-bound.json research/synthesis/t116-trace-acquisition-bound/receipt.json
git diff --exit-code -- research/synthesis/t116-trace-acquisition-bound/per-block.csv
```

The checker hashes the two source CSVs in the receipt, validates block/CRC
joins, reduces only saved observations, and writes the per-block lower bounds.
It does not rerun the failed fixed-order sweep. Next useful work remains a
matched no-copy lane-count comparison with all arrays present. A future
predictor must name what it observes, pay that observation, and hold out whole
Wikidata windows; an inexpensive observation that evades this full-prepass
premise is a distinct, still-open possibility.
