# Replacing labelled induction by indexed first exits

**STOP on 24 December 2026.** Four simultaneous walks took 1.451×
and 1.465× the time of the production constructor through seal on
116 held blocks. The direct screen needed at most 0.762×. Even after
giving the new constructor **all of Pass1 for free** as a second
credit, the models miss by 8.47 and 11.64 core-ms at ×4. All three
constructors deliver the entire labelled return map. No physical
run, consumer implementation or decoder change.

[Question, panel and decisions](REGISTER.md) · [machine budget](budget.txt) ·
[logical traffic and selector bound](envelope.txt) · [proofs](Cells.lean)

## The output contract determines a smaller calculation

Start with a validated last column L, its stable rank permutation
π = LF, and a marked row. The inverse must give the first n coded
bytes at that mark. The caller must still expand RLE1, enforce
lengths and caps, verify both CRCs and combine the blocks with
unchanged errors. Even on an arbitrary column with disconnected
cycles, the inverse may use a repeating marked component.

Let D be the union of contracted strips and S its complement,
including the mark. Each strip gives a source range [l,r), a letter
and a translation x ↦ t + (x − l). Their images in F are disjoint.
The rest of F is π(S). Split that complement at byte boundaries
to obtain G root intervals with their first ordinal k in packed F,
and their common byte c. The caller already knows these cuts from
the sorted header and bucket starts in its RLE metadata path.
It must still pair packed ordinal k with the retained source row.
We give no credit for removing that work.

For each x = π(y) in a root, advance from x until the first
encounter with S. A gap [l,r) in the **source** order is a terminal
action. If d contracted rows precede the gap, then retained rank
is (l − d) + (x − l) = x − d. A strip is a nonterminal action.
The complete forward word for y is the reverse of the encountered
strip letters followed by c. Stable F order gives consecutive source
ordinals. The terminal ranks supply their destinations. Reversing
the first-return permutation from the retained mark and reading
these words recovers the required prefix. This is the order of
`LeanBwt.returnWord` and of the stock Program.

Begin with the number of rows left in that root interval. At every
action, including the terminal, decrease this width to the minimum
of itself and the action's exclusive end minus the current position.
For every nonnegative offset smaller than the resulting width w,
induction translates the entire path and the destination rank by
that offset. At offset w either the root ends or at least one sector
is different. Thus one lookup walk discovers an entire **maximal
fixed itinerary**. Advance the root by w and repeat. No per-row
discovery, right-end joins, intermediate concatenations or seal
traversal are required by this algorithm.

For paths b of height h_b (number of nonterminal actions) the exact
work and storage identities are

```text
B = number of paths                  m = ∑ w_b
U = ∑ h_b                             A = ∑ w_b h_b
E = U + B = ∑ (h_b + 1)               m + A = ∑ w_b (h_b + 1) ≤ n
```

E is both the number of visited actions and the bytes of complete
representative words. The n bound follows by cancellation in the
permutation. If two visits at different times meet, the later
walker reached another member of S strictly before its first
return. Equal times force equal starts. This also excludes extra
visits by arbitrary distinct representatives. A cycle disjoint from
S contributes no area. Do not charge it as a successfully spelled
part of the inverse.

[Cells.lean](Cells.lean) imports `LeanBwt.Cost`. It proves
`same_time`, `unique_slot` and `arena` for arbitrary finite
permutations and subsets of retained representatives. `width_exact`
gives both directions of the slack criterion, `positive_width`
progress and `consecutive_landing` the affine result. `thin_rank`
and `packed` cover the rank and modular translation. The bridge
from the actual strip header to that abstract path is additionally
checked by row enumeration. There is no claim of a verified Rust
binary.

## Three charged constructions

All three use a 20-bit row displacement modulo 2²⁰, 20-bit exclusive
end and a nine-bit letter with 256 indicating the exit. The actual
displacement may be negative. The direct attempt has already
bounded n by 900,000. Admit at most 16,383 nonempty strips, hence
at most 32,767 actions with gaps. Refuse unsupported inputs before
use. The probe always delivers stock output, even on supported
inputs. The projected debit for an unsupported shape is full stock,
plus any new precheck. None bypassed among the 233.

* **A, [left origins](cells.rs).** For cell width 16, fill the entry
  at origin o = 16⌊x/16⌋ with its complete action, including the
  15-bit index of the next action on an ordered tape. While x is
  past the indicated exclusive end, read the next item. The dense
  per-cell fill and all tape pushes are charged.
* **B, [two inline ends](inline.rs).** The paired entry has two
  simultaneous reads. For two sectors select by the first end. For
  three with terminal middle, the pair also holds the gap's
  displacement in two ten-bit pieces. Only the right record carries
  a four-bit end residue for that gap. After selection, a tag bigger
  than x mod 16 identifies the middle or an escape. Tag 16 promotes
  the cell to 16 explicit actions. Promotion requires a whole
  nonterminal strictly inside one cell. At this threshold only the
  two possible short fragments around the primary can do that.
  The materialised table is correct at smaller thresholds too.
* **C, [independent walks](lanes.rs).** Use A's table. Assign
  consecutive chunks of 16 roots to four lanes in order of
  availability. Each active step writes the pending byte (initially
  c), discovers the next action and prepares either the next byte
  or the next root. After the first retirement drain the other
  lanes. Collect chunks by their original index, reverse their
  bytes downwards into the slab and adjust every descriptor.
  The timer covers **all** of this work. The resulting packed
  product is exactly the same in all three arms.

## Derive traffic before assigning prices

Write J for the number of nonempty source actions, C for ⌈n/16⌉,
and K for the number of action boundaries strictly inside a cell.
For action ordinal a(x), the number of repair reads in A and C is

```text
R = ∑_{x visited} (a(x) − a(o(x)))
  = ∑_{t a cut} #{x visited | o(x) < t ≤ x}.
```

[`correction_reads`](Cells.lean) exchanges these sums. Count *all*
cuts crossed even when several share a cell. Thus A writes C+J
logical 64-bit slots and looks up E+R. In B without promotions,
write 2C+K+K₂ slots, where K₂ counts cells with two interior cuts.
Every interior cut replaces the right side. The second one inserts
the gap translation into the left side too. The ordinary pair reads
are 2E. In C there are ∑⌈G/16⌉ chunk records, another B lane paths
and E pending bytes before reversal and reassembly. If independently
assigning chunk lengths to the first available lane yields final
loads L₀,…,L₃, exactly T = min Lᵢ full ticks occur. Draining costs
E − 4T single steps. The best parallel factor from the schedule
alone at unit issue time is E/(E − 3T). These are logical operations.
They make no assumption about cache hits, instruction counts or
overlap with other stages.

[envelope.py](envelope.py) checks the formulas against the
[census](c/census), including production strip, step and band
counts. [verify.rs](verify.rs) builds independent dense transitions
from the header, checks *every* action row, enumerates all root
rows, rejects any revisited position or duplicated rank, spells
every word, checks corrections and gaps, and reconstructs T from
the lengths. Selected ×1 totals follow.

| Quantity | Train | Held | All |
|---|---:|---:|---:|
| Events E | 5,811,482 | 6,261,131 | 12,072,613 |
| A lookups E+R | 6,647,635 | 7,125,842 | 13,773,477 |
| B slot writes | 13,836,187 | 13,737,161 | 27,573,348 |
| B middle exits | 80,159 | 76,087 | 156,246 |
| B promoted cells | 0 | 0 | 0 |
| C full ticks | 1,375,497 | 1,493,553 | 2,869,050 |
| C scalar drain | 309,494 | 286,919 | 596,413 |
| C unit issue ceiling | 3.449× | 3.517× | 3.484× |

The 11,244,755 thick letters U exclude root bytes. The 32,908,218
bytes appended by the production join schedule are another quantity.
A design must pick which representation it actually replaces. The
highest combined vector capacities observed in one worker were
1,632,944, 2,046,880 and 1,931,096 bytes respectively, before
adapting the dictionary. These capacities are live storage of the
probes, with no subtraction for reclaimable stock scratch. Cold
allocation, page pressure from the extra space and fallback changes
cannot be claimed as gains from this experiment.

## Same machine model, optimistic constructor gate

[cost.py](cost.py) prices the fresh direct v0.5.35 route, with
13.005070 ns per strip, 12.239199 per induction step and 13.004344
per band. These are a split of an older i9 induction price. BM8
and V6b are in the comparator and the split predates them. At ×4
the allowance is 213.003625 core-ms. The model starts at 146.807118
wall-ms, the fresh observation at 137.843 ms. Keep worker factor
0.1040663 and reserve the 0.1641 haircut once on net savings in a
future composition. Reaching 3% then requires 50.629522 core-ms,
leaving 3.362447 ns/action **including** acquisition and conversion.
The isolated planner's more permissive ratio is 0.801312. At ±20%
stage credit the reserved ceiling ranges from 0.702883 to 0.801922.
Even a free replacement alone leaves 128.278137 modeled wall-ms
with that reserve, above 83.880078 ms for 10 GB/s. The other
stages, fresh output, RLE1 and CRC remain fully charged.

Local timings use a Xeon Platinum 8573C VM, pinned CPU 2, Rust
1.99.1, Skylake targets, with and without 32-byte branch alignment.
The [driver](drive.rs) hooks the sorted direct header after Pass1
in a temporary export of `ca8cd9383`. One worker enters the actual
contiguous budget attempt including metadata. This bypasses public
hardware routing on the VM to expose a comparator. It does not
substitute a one-thread public forecast. The same destructive
header is restored outside both timers. Alternate arms within
block for one warm-up and twelve retained pairs. Sum per-block
medians and transfer **only the ratio** to the common i9 price.
The comparator is `induced_out_scratch_flat` through seal. The
candidate receives adaptation to the consumer's packed dictionary,
metadata and scratch policy for free. There is no additional
credit for the consumer, discovery of the input header, wiring,
edits, scheduling, page faults or any control blocks.

| Constructor | Default train | Held | All | jcc32 train | Held | All |
|---|---:|---:|---:|---:|---:|---:|
| [A](a/scores) | 2.022 | 2.009 | 2.015 | 1.963 | 1.929 | 1.945 |
| [B](b/scores) | 2.554 | 2.521 | 2.537 | 2.521 | 2.481 | 2.500 |
| [C](c/scores) | 1.472 | 1.451 | 1.461 | 1.455 | 1.465 | 1.460 |

Within a row, entries are candidate time divided by its own
interleaved control. Absolute times varied across runs. Each arm
directory contains the original 13 pairs per block, controls,
toolchain, exact census and linked assembly excerpts. The
[C assembly](c/asm.txt) has the four adjacent independent reads
before correction. They expose parallelism, yet the complete
charged walk still loses to production. These transfer screens
can reject a candidate. They do not establish a physical i9
slowdown or a lower bound for all first-return algorithms.

### Portable deletion and selector tests

Let an arm cost r times its paired stock through the assigned
boundary, and let g be the allowed ratio. Even if every spared
operation saved time in proportion, an improved version needs
to remove at least 1 − g/r of its current cost. More generally,
with fraction v fixed and remaining work scaled by q, require
r(v + (1 − v)q) ≤ g. For C the zero-fixed-cost deletions are
47.45% and 47.98%. Another source of savings would have to
contribute at least (r − g) × 213.003625 core-ms on the held
transfer. This is the basis for the extra 138.137264 core-ms
Pass1 thought experiment above. It is intentionally more generous
than what the indexed algorithm can use.

A separate diagnostic asks whether a subset of blocks merits the
effort. At common machine rates put pᵢ equal to the actual ×4
strip, step and band bill for block i. For ratios rᵢₐ from the
paired medians, even a free hindsight selector saves at most

```text
∑ᵢ pᵢ max(0, 1 − minₐ rᵢₐ).
```

The bound is exact within this per-block transfer model by
choosing the cheapest arm or stock independently. [envelope.py](envelope.py)
evaluates each compiler layout separately. Default can select
two of 233 and save 0.973562 core-ms. The aligned build can
select one and save 0.099139. The best is under 0.058% wall.
This deliberately biased selection counts noise as a possible
win. No reasonable selection cost can improve it within the
table. A further attempt needs a new operation, for example
one transition certifying a whole repeated subpath without
paying for all the intervening letters at construction time.

## Verification and replay

The two diagnostics compare all 827,858 bands with the real stock
product, down to the destination, exclusive end and each forward
byte, before timing. [Control output](c/controls) includes all
431 Wikidata blocks and 21 blocks in the five other cost-map
corpora. [Route checks](c/summary) match 198 outright and 35 dense
Open blocks. All 198 tiny Wikidata blocks, 48 column and 150 run,
and the other 21 blocks bypass this constructor. The return to
the caller is stock and is checked byte-for-byte against the
public call. This is a kernel falsification, with no live
candidate decoder or claim of malformed-input qualification.

[tiny.rs](tiny.rs) tests the marked prefix against independent
stable sorting on binary columns through length nine and ternary
through seven for every primary at four thresholds. There are
119,313 tests in the first pass, including 19,245 incomplete
areas, followed by 60 additional boundary and drain cases. For
L = 5²² 3 1³³ and zero-based mark 18, cell [16,32) encounters
5, exit, 5, exit, 1. A two-choice record with no escape gives
a wrong action. Another case has an excursion of height 899,999
with one root. High average parallel occupancy cannot supply
a worst-case scheduling guarantee.

From this directory, run `bash replay.sh` with Rust 1.99.1,
Python 3.11+ and the repository Lean environment. For the
complete untimed panel add `--live` on a Skylake-capable
Linux host with CPU 2, the standard [cost-map corpora](../../cost-map/census_corpora.py)
and the pinned base commit. Exports go under `target/`. A and
B were frozen before later diagnostics were appended. Replay
compares their original columns and also checks the added ones.
New executable addresses and hashes may differ. No replay
repeats a timing or starts a workstation recipe.

The original freeze and cost thresholds are at `ee1c61e1b` and
`95bcef115`. A, B and C pre-timing code is at `2fc9173db`,
`487ce557f` and `85a3944f5` respectively, with immutable pair
readbacks at `14fc32277`, `fa15d23bb` and `b427ccae1`.
