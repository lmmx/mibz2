# The level-one wavefront builder: a consolidated candidate (8 December 2026)

The 8 December exchange between the owner, ChatGPT and the standalone Claude chat
(recorded step by step in [routing and spelling](2026-12-08-routing-and-spelling/README.md) and
[fibrewise evaluation, forwards](2026-12-08-forward-fibre-evaluation/README.md)) ended with a
complete candidate design for the idea claim `interval-cut-wavefront-builder`. This entry
assembles it in one place, for the lead owner to attach to that claim and for the researcher who
takes it. It is a design with exactness checks on small cases. **Nothing in it is timed.**

## What the builder must produce, and its budget

It must produce the byte-identical residual table of `fixed:GF:1:4` (the census-chosen interval
cut) per block, inside the claim's i9 budget: builder plus Open's construction on the residual D
within C0 + g = 812.1 µs per block (#2686), which leaves about 627 µs for the strip work after D.
Over #2845's held-out counts per block (about 57,821 wavefront pieces and 71,077 sub-pieces):

| objective | strip work per block | per piece | per sub-piece |
|---|---|---|---|
| break-even | about 627 µs | about 10.8 ns | about 8.8 ns |
| keep the measured consumer saving (g = 151.2 µs) | about 476 µs | about 8.2 ns | about 6.7 ns |

The walked builder reached about 70 ns per strip visit (#2664). These budgets cover acquisition and
spelling together.

## The five stages

1. **Clock-fibre wavefront** (#2845, proved; 183,398 cases).
   - *Invariant:* floors come in row order from a stable partition by letter along LF, over Open's
     run records, with no merge, sort or gather.
   - *Per block (#2845):* about 71,077 sub-pieces over about 129.5 passes (maximum 227); about
     24,500 run-record lines, about 13,000 of them non-sequential jumps.
2. **First-target coordinates** (#2845's grouping; 12:24Z step).
   - *Invariant:* pieces are intervals of first LF targets, never re-merged after level 1. Every
     row of a sub-piece shares its whole letter history, and an exit group is w excursions
     spelling one word (#2854; 12:24Z).
   - *Per block:* about 13,332 exit groups.
3. **Birth-depth ownership with packed payloads** (12:49Z and 12:52Z steps; #2870, #2872).
   - *Invariant:* the leftmost child inherits its parent's letters; other children record a birth
     depth and start empty. Exit groups in origin order satisfy u_i = u_{i−1}[0:b_i]·s_i. The
     newly acquired letters ride inline in a K-byte payload; full payloads spill to a sequential
     overflow arena with a back link.
   - *Per block:* W ≈ 71.1 KB of acquired letters. Prefix-copy equivalent C = D − W ≈ 18.7 KB is
     never copied. Overflow chunks Q ≤ W/K, at most about 8,900 for K = 8.
4. **Bitmap-rank ordering of exit groups** (12:55Z step).
   - *Invariant:* concatenating the per-letter first-target intervals gives a dense |B|-position
     domain that preserves origin order. A bit at each group's origin and a rank directory place
     each exit record at index rank₁(o), with no comparisons or sort.
   - *Per block:* a 26.8 KiB bitmap and a 13.4 KiB rank directory (|B| ≈ 219,751), plus one
     independent placement per group.
5. **Sequential dictionary reconstruction** (12:49Z step).
   - *Invariant:* one scan over the ordered groups with a scratch history (heights up to about
     228), writing each word reversed into the dictionary.
   - *Per block:* D ≈ 89.8 KB written sequentially, plus at most Q overflow links followed.

Open's construction on the residual D (about 185 µs per block within the budget) follows, as in
the claim.

## Where the cost will be

**Cache residency is a hypothesis, not a result** (correction, ChatGPT 12:58Z, from #2845's
per-block census). The corpus mean is about 550 sub-pieces per floor, but individual blocks
average far more:

| block | mean sub-pieces per floor |
|---:|---:|
| 93 | 1,447 |
| 31 | 1,595 |
| 32 | 1,809 |
| 28 | 2,683 |

Block 28 has 31,306 exit records, about 489 KiB at 16 bytes each. Input and output floors, the
overflow arena (with links and padding), the bitmap, the rank directory, the run records and the
dictionary are all live together. The earlier "L1/L2-resident" reading (#2872) used aggregate
means and should not be relied on. Record peak floor sizes and actual live storage during
implementation.

Pricing should concentrate on:

- per-sub-piece processing (split at run and base boundaries, stable partition append, payload
  append) against about 6.7 to 8.8 ns;
- the run-record jumps, including with several decoders running at once, the regime lead 0 is
  about;
- the delta-length distribution and its second moment, which set inline traffic and overflow (the
  only unmeasured structural quantity; the mean is about 5.33 letters per group).

## Its wall value depends on where it runs (swarm results, 8 December, 12:26Z to 12:57Z)

- **The walk-side exchange rate** (#2855): a removed or de-chained dependent step is worth about
  0.30 ± 0.05 of a walk visit on the i9 10T cell. Summed walk time reaches the wall at κ ≈ 0.1
  with scanning ideal but **κ ≈ 0.01 with scanning real** in the stream decoder: CONDITIONAL. In
  the shipped decoder the scanner holds the clock, so the interval-cut saving, and so this
  builder, is worth about nothing in wall time there.
- **The fully paid measurement** (#2875, VALID). With construction and codes and order real, the
  pool is 2 to 4% faster than the stream decoder: PRL/RL 0.9830, and on v0.5.24 PSHL/SHL 0.9645,
  151.92 ms, the best fully real cell, 68 ms from 83.88. Restoring construction and codes and
  order costs the pool 60.7 ms (PRL/PCa0nL 1.6107).
- **Concurrency** (#2862 test A, #2873 P1; both measured in the cell with codes and order
  supplied):
  - per-block decode cost rises about +29.7 core-ms per active decoder;
  - at seven active decoders the walk's demand loads miss the shared L3 6.8 times as often,
    +92.6 core-ms of DRAM stall;
  - the +27% excess is concurrency, not the pool design.

**Consequence for this builder.** Its value is in a worker-bound decoder, which the fully real
pool now is, not in the scanner-bound stream decoder. The deciding number is κ in the fully real
pool. Measure it with the interval-cut consumer, using prebuilt tables, inside PRL, before the
builder's i9 arm. Build on the development host in parallel. The repeat is draft A of
[harnessing the convergence](2026-12-08-harnessing-the-convergence.md) in its corrected form
(#2850).

## Exactness: what exists and what must be committed

The small-case checks were run in the conversations, not in the repository. The ChatGPT checks
covered, among others: the backward and forward fibre evaluators, routing from exit records, the
prefix-change, birth-depth and packed constructions, and bitmap-rank ordering, each with 0
failures. Eight saved reference checkers are archived with a
[replay guide](2026-12-08-forward-fibre-evaluation/reference-checkers/README.md), next to the
[forward-prefix checker](2026-12-08-forward-fibre-evaluation/fibre_prefix_check.py).
The earlier transient backward-fibre and routing-alphabet checks are not standalone files in
that archive. The packed spelling and rank-order checkers are included.

**The researcher should re-derive the invariants above as tests in the builder's own crate,**
against the claim's existing gate: field-by-field equality with the reference residual table on
every block, plus the census `induce` and clock-fibre comparison.

## Suggested claim update (for the lead owner, integrated once)

- Admit `interval-cut-wavefront-builder` from `idea` to `open`, naming this entry as its design.
- Keep the claim's stop test unchanged: development host first, frozen before timing, stop above
  1.25 × (C0 + g); the i9 only if earned.
- Add to the frozen report:
  - per-stage time against the per-sub-piece budgets above;
  - the delta-length distribution and its second moment;
  - overflow counts at K = 8 and 16;
  - run-record jumps;
  - one concurrency point beyond a single decoder.

## Amendment (13:45Z, 13:51Z) and its censuses

The routing-and-spelling entry at 13:45Z amends this design's representation:

- head-decided information is carried as convex interval cuts;
- the RLE1 exit state is a two-bit per-lineage selector payload (keep at m ≡ 0, swap at m ≡ 4,
  copy at m ≡ 1 to 3, mod 5);
- the exit summary is never carried as row ranges.

The two censuses it named were run on the real `fixed:GF:1:4` wavefront
([level-one builder censuses](../../research/synthesis/level-one-builder-censuses/README.md)).

- **Ordering freedom (P1) gives nothing for the head.** Each stable-partition bucket is one head
  byte, so every bucket boundary changes any head-reading evaluation in every order. The tail part
  could save at most 3.15% of its changes by reordering.
- **The selectors synchronise at the first internal run** for 99.97% of held-out lineages that
  have one, after a mean of 3.11 letters. The residue has internal runs of length 4 only.

Neither result changes the builder's development STOP (#2885).
