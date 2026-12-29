# Only write the occurrence that arrives first

**STOP at construction.** The same right-end schedule can discard
both successor lists and the entire B terminal pass. A single 16-byte
record suffices for each product. On held-out Wikidata Open inputs
the complete constructor took **1.034 / 1.080×** stock, against a
**0.762×** ceiling for a projected 3% gain. No change to the decoder,
physical performance claim or machine-price fit.

[Registration](REGISTER.md) · [cost and local proofs](Owner.lean) ·
[induction](order.rs) · [timing boundary](paired.rs) ·
[replayable ledger](ledger.py) · [results](a/ledger)

## Where the two lists come from

The byte contract fixes the order from the primary mark, RLE1,
resource bounds, block and combined CRCs and error behaviour. It
doesn't require a trace of both orders of the induced permutation.

Fix the same sorted Open strips, each a partial translation
`i ↦ j` with a byte. Start at each **missing image**, in order.
Follow those translations until the first **missing domain**, and
pair its rank with the bytes encountered in **reverse** order. These
paths are disjoint by injectivity. Unreachable cycles contribute
nothing to this partial transfer. The original marked decoder must
still handle its complete input, including disconnected cases.
Intervals of parallel paths give compact weighted records. Sealing
splits them at the original bucket boundaries, appends the retained
command, and emits the ordinary bands, dictionary and edit metadata.
This specification can be checked pointwise without any lists.

In the [stock constructor](../../../src/open/endpoint/out_scratch_flat.rs)
an initial partial strip has an A occurrence in domain order and a
B occurrence in image order. An image gap has an inactive A occurrence
and an active B occurrence, a domain gap the opposite. The inactive
prefixes each have width m. Retire the rightmost active coordinate
from both orders, in batches of the smaller current width. A proper
meeting composes two paths. One contact can eliminate a whole
diagonal cycle. No change here to strip selection, sorted header,
schedule or flat joins.

## An address at one end and a promise at the other

Give both active orders end coordinates `2m + x`. Start the common
right frontier at `d = 2m + n`. Each positive-width occurrence has
one of three kinds of end.

* Active ends lie in `(2m,d]`.
* An A terminal starts with **artificial** end `2m`. The left
  remainder loses the width of each right cut. Its end is always
  at least m plus its width. It only needs relative order.
* A B terminal gets the **real retained rank end** in `(0,m]`.
  Right cuts preserve that rank interval. It never needs a slot.

Name positions independently in each order. Of the two names only
the occurrence with the larger end receives data, choosing A on a
tie. The record has two 16-bit links, the other name, width, a
32-bit other end and a 32-bit command. At an active frontier, an A
front must have its record. The B front must have its record too,
unless A reports other end d. In that case both fronts belong to
the same interval. Remove it using both links from A. Ignoring B
matters even with entirely initialized memory.

For different fronts take X on A at i, Y on B at j, widths a,b
and opposite occurrences X.B at s with end v, Y.A at t with end u.
Set `w = min(a,b)`. The product is the right w of t and s, with
word `X ++ Y`. By disjointness `u ≤ d−a` and `v ≤ d−b`, so the
larger end cannot exceed the next frontier `d−w`.

1. Initially take the A link of Y and B link of X for the product.
   On equal widths both fronts finish.
2. If `a < b`, Y survives in registers with width `b−w` and end
   `u−w`. When t is active, insert the released i as its left
   remainder, and set the product's A predecessor to i. When t is
   terminal, **keep t on the left**, give i to the right child,
   and set Y's A link to i. Here that link is a forward pointer.
   Incoming references to t stay valid and the right child gets
   the previous next pointer. The first terminal never moves.
3. If `b < a`, insert j as left remainder before s and update X
   symmetrically in registers. The B link is immaterial for a B
   terminal.
4. Publish at the new A slot if `u ≥ v`, otherwise the B slot.
   Keep the unchosen name and `min(u,v)` in the record. Publish
   **before** reloading either exhausted front via its predecessor.

Both-terminal products consequently land on A with the correct
destination `v−w`. Walk A once to seal. No sorted event queue,
terminal order restoration, bottom address assignment, or mutation
of neighboring live records. In particular, [Cells](../../../src/cells.rs)
also recycles losing positions, but writes two slots. [Numerical
terminal ranks](../../permutation-product-probes/schur-strip-complement/COORDINATES.md)
retained the active double links. This result concerns a changed
active representation.

## Executable accounts

Let K be meetings, E proper ties, D diagonal closures, I initial
records, F final unsplit records. Write Gd, Gi for the counts of
domain and image gaps. [Lean](Owner.lean) imports `LeanBwt.Cost`
and proves the local ownership, end, forward-link, capacity and
traffic laws. These are accounting and local transition proofs.
The Rust refinement is tested independently.

```text
I = strips + Gd + Gi = F + E + D
reads = K + E                     (meaningful arrivals, excluding seal)
writes = K − D                    (one birth per proper meeting)
I + writes = reads + F
forward A splits = F − Gi         B terminal splits = F − Gd
stock half-link stores = 5 writes + E + 2 D
```

Splits are exactly those strict wins whose far interval is terminal.
Accounting for the output direction therefore costs a decision on
strict B wins. For the backward variant, reversing all F links before
sealing replaces that decision. Both variants are executable.

| x1 Open, same 233 blocks | count |
|---|---:|
| m / sorted strips | 26,567,581 / 755,021 |
| I / K / E / D | 1,802,974 / 2,668,970 / 986,872 / 0 |
| A wins / B wins | 1,049,954 / 632,144 |
| Meaningful reads / births | 3,655,842 / 2,668,970 |
| A terminal splits / B terminal splits | 312,761 / 271,490 |
| Immediate birth-to-front aliases | 2,626 |
| F / additional bucket cuts / bands | 816,102 / 11,756 / 827,858 |
| Nonempty joins / payload bytes | 1,647,746 / 32,908,218 |
| Tape advance after atoms | 32,908,226 |

[ledger.py](ledger.py) checks per-block cases against the cost
map. Eight extra tape bytes on block 54 are two four-byte extended
lengths. No double charge as payload. Source-level stores to nodes
inside the loop are `2 × half-links + 8 × writes` for stock and
`16 × writes` for this form, or **50,015,204 → 42,703,520 bytes**.
This excludes the separate word tape, setup (including temporary A
predecessors), final sentinels, seal and compiler spill traffic.
It is neither a count of cache-line transfers nor a prediction of
execution time.

The layout addresses at most `5s+4` slots including zero, for s
strips, declining above 13,106 or any initial width above 32,768.
The four-word slots fit the shipped rule and node reserve. Largest
required slot range was 421,184 bytes within the corresponding
505,440-byte reserve. Both arms use the same scratch. No RSS credit.
A resource or tape refusal would require the original fallback.
The harness aborts on an unexpected refusal and counts every enabled
block. There were none.

## Exactness and adverse examples

[tiny.rs](tiny.rs) compares both orientations with an independent
row walk, using unrelated nonzero slot contents. All 140,134
non-total partial injections through seven rows (deterministic
labels), binary columns through nine, ternary through seven at
every mark and four cutoffs, and 2,000 longer mixed examples pass.
Of the 260,206 cases in [the run](tiny.txt), 116,793 contain off-path
cycles, 147,506 have immediate reuse and 70,325 split an A terminal.
The marked checks expand n coded bytes even on a repeating cycle.

* On two rows with just `1 → 0` the B slot starts passive, gets
  the product and **is the next B front**. Reading it early is wrong.
* With just `0 → 2` and label 1, the ordered answers are
  `(1,[1]), (0,[])`. Draining a backward list directly swaps them.
* With just `1 → 1`, the B position on that diagonal holds poison.
  Inferring equality from the B record would read unrelated data.

Also exercised width, slot and failed-join refusal. [stage.py](stage.py)
uses a disposable export of `3930efbd0` with the real sealing code
adapted for the three needed fields. [paired.rs](paired.rs) compares
against production ranks, cursors, steps, raw mass, every packed
band and code width, meaningful dictionary and long data, suffix
and interior edit descriptors. A separate counted result goes to
the actual direct consumer. Byte agreement against public decode,
including its usual validation, on all 431 canonical blocks and
21 controls in five other families, in each layout. The 198
non-Open canonical blocks and all 21 controls were bypassed.
This is a constructor assay. A mixed dispatch with rollback and
malformed parity would be required for promotion.

## Paid screen

[The shared 0.5.35 planner](../cell-return-trace/cost.py) gives
146.807118 ms for fresh 10T direct x4 and charges 213.003625
core-ms for setup, elimination and seal. After overlap, 50.629522
net core-ms are needed for 3%, 723.390429 for 10 GB/s. Thus even
deleting the whole site leaves 510.386804 to find elsewhere.
Use the joint boundary to capture any work shifted between the three
parts. All other stages, fresh pages and route costs are fixed.

One VM (Xeon Platinum 8573C), CPU 2, one worker, Rust 1.99.1 Skylake,
default and JCC32. Timed from the same sorted header through the same
consumer boundary. One warm pair then twelve balanced pairs per block.
Ratios sum block medians. Intervals resample whole blocks 10,000
times conditional on this run. They exclude transfer, host and
code layout uncertainty.

| Layout | Train 117 | Held 116 | Held middle 95% | All 233 |
|---|---:|---:|---:|---:|
| Default | 1.062803 | 1.034341 | 1.014859–1.054120 | 1.048044 |
| JCC32 | 0.984105 | 1.080485 | 1.057986–1.108056 | 1.030685 |

The ceiling is 0.762307, or 0.702883–0.801922 on ±20% site
attribution (0.801312 at central price with no overlap deduction).
The test includes checked safe copies and a remaining temporary
stack transfer. [Disassembly](a/asm.txt) shows four 32-byte moves
for BM8 and six in the alternative. Before timing, replaced two
out-of-line short copy calls with fixed-array assignments. This
keeps those operations in the loop. No residual was assigned to
a particular instruction.

[Predeclared reversal ceiling](REGISTER.md) gives the alternative
a generous break. Strict B wins are p = 332,326 / 1,369,711 of
held steps. Dropping their entire proportional elimination cost with
free restoration still leaves ratios 0.880395 / 0.919671. Even
dropping p of **every part** of the constructor leaves 0.783384 /
0.818333. Both layouts must pass. Stop without timing reversal or
building a new consumer. This argument assumes proportional costs.
It cannot rule out unusual concentration on that branch. A new
proposal must explain how to save work beyond these list stores
or demonstrate that concentration.

## Reproduction

From this directory, `bash replay.sh` verifies checksums, formatting,
the independent witnesses, all counts and the decision from frozen
pairs. `bash replay.sh --live` additionally requires the pinned Git
revision, canonical inputs, toolchains, objdump, a buildable Lean
project and CPU 2. It regenerates both exports, checks both live
handoffs and runs the proof without re-timing. To make separate
timing data, build with `w=$(bash build.sh a)`, inspect
`python3 -B asm.py "$w"` and use
`python3 -B ../cell-return-trace/panel.py audit "$w/default"`
before `measure`. Repeat for `"$w/jcc32"`. Keep those clocks separate
from [the originals](a/).

Registration d1aad171a, implementation 241a02351 and 9bc4302a1,
copy check 564254edd, reversal lock bb7e13621, frozen data
895487ec4, proof and ledger fc76c8dd8.
