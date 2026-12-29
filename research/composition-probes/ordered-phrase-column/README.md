# An ordered phrase column before constructing a return map

**STOP the three constructors below.** A change of alphabet removes
39.55% of retained rows, 38.43% of maximal runs and 40.00% of induction
steps on Wikidata. Its cheapest tested recursive translation costs over
twice its allowance. The useful result is an exact alternative inverse
with a way of budgeting construction **before** implementing a consumer.

This extends [the cost map](../../cost-map/README.md) locally at
`1ac3b8100e6567a20608ca68c8df80f3dc0d3c1b`. See
[pre-data rules and decisions](REGISTER.md), [Lean](Ordered.lean),
[replayable counterfactuals](cost.py), [prices](prices.txt)
and the [paired timing scorer](score.py). No decoder or policy change.

## Work backwards from output

The inverse must deliver exactly n **coded** bytes to RLE1,
which expands them in order. Check the block CRC on the expanded
bytes, verify the stream checksum and preserve error kinds and locations.
The output size can differ from n. The decoder must handle marks on short
cycles and cannot assume a unique full-length tour. The content and
checksum are obligations. Neither a stored LF table, a particular
factorization of the return words, nor a separate post-ordering byte pass
is an obligation. Emission still costs work when the permutation is free.

The [fresh-call profile](../../../docs/journal/2026-12-23-cost-map-reconciliation.md)
on the 10-core i9-10900K gives 146.8071 ms for Wikidata ×4, versus a
137.843 ms call observation. All screens use that common model on
838,800,784 output bytes. No 10-thread VM measurement is substituted.
At 10 GB/s the allowance is 83.8800784 ms.

Let B be the modeled wall, κ = 0.1040663 wall ms per core-ms, α =
0.1641 and G the deleted CPU charge less every new CPU charge on ×4.
The parallel composition screen is

```text
wall(G) = B − κ (G − α max(0,G))
G_min(T) = (B − T)/(κ (1 − α))                         for T ≤ B
new_ns_per_event ≤ (old_core_ms_deleted − G_min(T)) · 10⁶/(4 N₁)
```

N₁ counts **all** events of that kind in one copy. No second discount
on the constructor or on regression. This requires 50.630 core-ms
net for the 3% discovery screen, 723.390 to reach the target. The
latter extrapolates the overlap rule far beyond its calibration. The
[executable table](prices.txt) also shows zero haircut. These are
conditional budget tests, never lower bounds on a physical machine.

| Independent free deletion | ×4 core-ms | Wall with overlap, ms | New work affordable at 10 GB/s, core-ms |
|---|---:|---:|---:|
| Inverse MTF and run materialization | 130.147 | 135.486 | −593.243 |
| Two crossings, Pass1 and wiring | 191.387 | 130.159 | −532.004 |
| All construction from Pass1 through wiring | 404.391 | 111.630 | −319.000 |
| All m-dependent charges, including the m part of Pass1 | 439.771 | 108.552 | −283.620 |
| Wiring, chase, row spelling and LONG | 504.274 | 102.941 | −219.117 |
| Entire inverse including LONG | 855.414 | 72.395 | 132.024 |
| MTF and the entire inverse | 985.562 | 61.074 | 262.171 |

Rows overlap. For the crossing experiment this deliberately gives
away *all* work in those passes, including useful computation. It
bounds what avoiding the write/read representation change alone
could buy. Similarly the MTF row gives away even the work needed to
recover literal values. The experiment retains input scan, fresh
output first touch (165.347 core-ms), RLE1, CRC and fallback.
Holding the unexplained 117 core-ms of spelling fixed leaves only
15.024 core-ms of the 132.024 for a replacement inverse. Even an
enormous reduction of m does not give back those page faults.

## Eliminating a row before it acquires a slot

For any L let F be its stable sort, LF the rank of each L row in F,
and ψ the inverse of LF. Starting at x, emit F[x] = L[ψ(x)], then
advance to ψ(x). All of the following works on arbitrary columns.

Choose monotone tiers g. Suppress a row y exactly when
`g(L[y]) < g(F[y])`. The kept rows K are the complement in original
row order. Each suppressed step increases the tier, so a path of
consecutive suppressed rows is bounded and every cycle meets K.
For each kept endpoint z, the new last-column symbol is the word

```text
W(z) = prefix(LF(z)) ++ [L[z]]
prefix(y) = W(y) if y is suppressed, [] otherwise.
```

The U column lists W(z) at kept z in row order. It needs **one**
ordinary stable sort over words. Starting rows x < x′ have ordered
first bytes. Equality preserves strict order after ψ. Repeat while
both words continue. At equal current bytes, only the left word can
stop first, by monotonicity of the next F bytes. A proper prefix
therefore sorts first. Equal entire words preserve endpoint order.
This identifies the stable inverse on U with first return to K.
For a strict fall, reverse row order and byte order, run the same
construction, then undo the reversal. In the original byte order a
proper prefix now sorts **last**.

When p is suppressed, follow LF back to the first kept origin and
record the number h of these steps. Use its retained rank as the
new primary. Expand the sorted U walk, drop the first h bytes
**once**, take n. No need to enumerate unreachable components at
readout, although construction pays for their rows.

[`Ordered.decoder_exists`](Ordered.lean) proves the strict-rise case
for every finite column over a linearly ordered alphabet and every
monotone bounded tier function. The column works for every primary
and requested byte count. The proof imports `LeanBwt.Cost` and uses
`lf_lt_lf_iff`, an order embedding of K, first-return injectivity, a
bijection between word offsets and input rows, and an exact marked
readout. The length sum is n even on multiple cycles. It covers the
mathematics of the inverse. Rust construction, the fall reduction,
wire packing, CRC and timings have separate obligations.

### A cut identity that explains when this helps

Split maximal L runs at F-letter boundaries into r₀ nonempty
fragments. For each byte b, match its demands Q, the widths of those
fragments with L=b, to P, the maximal constant spans of `prefix` in
F_b. Both partitions cover the same occurrence coordinate. Let q be
the number of nonempty F buckets, s the total number of P spans and
A the number of common **internal** cuts. A join is one nonempty
intersection. Classify it by the demand row as deleted or kept.

```text
J_D + J_K = r₀ + s − q − A
s         = J_D + H
runs(U)   = J_K − M = r₀ + H − q − A − M
```

H counts maximal kept intervals inside individual F slices. M counts
coalescences after deleting intervening rows. To see the middle
equality, adjacent deleted cells in a slice differ in their final
letter, or else the cell boundary came from distinct incoming
prefixes. Only adjacent kept cells can collapse into an empty span.
The total *width* of J_D is the number of deleted rows. Its *cell
count* cancels out of the last equation, but remains in the cost.
For A on the 233 Open blocks this gives
`15,143,089 + 2,318,947 − 20,533 − 7,944,295 − 174,420 = 9,322,788`.
The constructor still has 6,934,866 deleted and 9,497,208 kept joins
before record capping. The cap at 127 can split a single word.

There is another cut identity at seal. If V is the set of live top
starts after induction and T the starts of nonempty thin-symbol
intervals, bands = |V ∪ T|. The number of self-close and equal-width
steps restores the initial piece count from |V|. Thus the number of
bands can rise with a richer alphabet even when fewer pieces survive.
See `cut_balance`, `contraction_iff` and `seal_balance` for Lean
statements with their precise partition hypotheses. [The row
oracle](oracle.rs) checks cuts independently by comparing adjacent
LF predecessors. [The count interpreter](eliminate.rs) builds both
orders, eliminates the rightmost pair and seals the common refinement
in the order used by [production](../../../src/open/endpoint.rs).
It conserves spelled byte mass including any self-closed components.

### C. One sorted slice as a stream of replacements

An interior target b needs a different stopping rule. Write L = XYZ
where Y is its F_b slice. Delete exactly the non-b positions in Y.
Keep all b occurrences. In their order replace each by the next byte
a of Y interpreted as the word ab if a ≠ b, or b if a = b. Other
symbols a in X and Z are literal copies with different ranks. Sort
the three alternatives `a-left < ab < a-right` within each a.
This is the next-F order before, in and after F_b. Equal pairs
remain in order through both steps. An internal mark takes at most
one backward step. [The implementation](singleton.rs) concatenates
all adjacent b quotas across the removed middle into one demand.

If Y is nonempty, its runs plus the surviving quota count minus one
and their common internal cuts give the number of b-token runs. Add
the unchanged exterior non-b runs. The two stop variants prevent a
merge across the gap. For `t(w) = w·[w≤16]`, splitting can only
increase total t. Split original runs at both boundaries. The exterior
non-b mass still occurs in U, as does at least the old mass in Y
because every Y run is partitioned among quotas. Hence the reduction
in m cannot exceed the exterior b thin mass plus one for the original
mark. [`exterior_bound`](Ordered.lean) proves the general refinement
inequality. [One histogram](potential.rs) computes this envelope for
every byte at once, intersecting each input run only with its own
letter's two boundaries. Byte 52 maximized it on training. It gives
at most 726,373 / 13,042,101, or 5.57%, before any pricing.

### Adversarial checks

* With L = `1 0 1` on falls, the words `10` and `1` sort in that order.
  A low terminator exchanges their two one-word components.
* With L = `0 1 0 2 1 2` and tiers `0 2 1`, the required order is
  `0, 01, 21, 2`. Neither single terminator order suffices.
* With L = `0 0 1 0`, p = 3 on rises, use kept rank 2, h = 1.
  A two-row marked cycle must return `1 0 1 0`. Resetting the skip
  on each lap corrupts it.
* L = `2 0 0 1 1 1` loses two rows and grows from three runs to four.
  L = `255 0 1 … 254` admits one word of 256 letters, skip 255.
  Neither an eight-byte immediate nor an unmarked first token suffices.
  [Tests](tests.rs) also split runs at 16, 17, 127, 128 and 257.

## Real costs and falsification

The baseline is the full original run stream with no suppressed
rows. The other rows are alternative factorizations of exactly the
same output. Full ×1 counts below are over the **same 233 Open blocks**.
All 198 other blocks remain at stock cost on every copy. The new layouts
have yet to pass production capacity limits. The optimistic budgets
give them admission even where more metadata would be needed.

| Quantity | Baseline | A, all rises | B, split at 53 | C, byte 52 |
|---|---:|---:|---:|---:|
| Column length | 209,697,662 | 107,742,513 | 167,884,728 | 205,934,601 |
| Maximal runs | 15,141,602 | 9,322,788 | 12,435,105 | 14,423,285 |
| Cap-127 records | 16,320,934 | 9,888,236 | 13,358,131 | 15,591,570 |
| Retained m | 26,567,581 | 16,059,816 | 21,907,193 | 25,276,139 |
| Strips | 755,021 | 458,409 | 650,424 | 730,769 |
| Elimination steps | 2,668,970 | 1,601,297 | 2,252,825 | 2,595,431 |
| Bands | 827,858 | 1,219,051 | 769,601 | 817,702 |
| LONG visits after edits | 1,708,051 | 1,743,360 | 1,706,629 | 1,708,946 |

The control matches all 233 blocks on m, strips, initial and final
pieces, every step type, puts, put bytes, bands and long bands.
The older hooks report 1,707,792 LONG visits. The sum of pre-edit
widths for lengths >16 is **1,708,133**. On the actual walk an RLE1
count byte contributes its value instead of one. Fifteen visits cross
above 16 and 97 fall back. The result **1,708,051** agrees with the
[captured Program](../../explorations/long-visit-residual/results/totals.tsv).
The 341-visit difference from the hook to sealed mass is left as an
observational gap. It does not affect the decision.
[visits.rs](visits.rs) checks the one-cycle premise before charging
each of these real blocks. It handles an interior start by truncating
the first word and counting the suffix needed at the end separately.
Small suffix overhead, RLE1 discovery and edit support are unpaid
increments. The primary is an enforced endpoint of induction.

Use `plan.py` release 0.5.35, `10t_direct`. Move only Pass1's record
term, alongside its m and strip terms. Compensate for the planner's
shared MTF count so that the actual front cost stays invariant.
The original zero-fill charge is held fixed. Use the profile's
m^1.15 chase, page and LONG weights, and original sealing prices.
The direct profile implies 0.384 ns/m **exclusive** of 3.76 ns per
band. Also test [0.294, 0.453] × [3.5, 8.1] as separate marginal
prices. LONG uses 8.685 ns at the one-core calibration clock, 9.431 ns
when projected at 4.881 GHz. The 14.1 ns regression slope is excluded.
The selection log uses the sealed ratio known at freeze time.
Scoring uses the change in actual post-edit counts against an
unchanged release intercept. Transport each split's event ratios
onto the same Open totals. Never refit by split or corpus.

| Held-out 116 blocks | A | B | C |
|---|---:|---:|---:|
| Retained saving | 39.39% | 17.31% | 4.73% |
| Bands change | +44.81% | −7.23% | −1.06% |
| ×4 core-ms saved with free translation | 271.08 | 130.02 | 31.89 |
| Added ns per original maximal run allowed at 3% | 3.639 | 1.311 | −0.309 |
| Same, with 117 core-ms fixed | 2.878 | 0.976 | −0.401 |
| Highest allowance, also erase all Open Pass1 loop work | 5.054 | 3.227 | — |
| Matched VM transfer, default / JCC32 | 8.772 / 10.077 | 6.987 / 6.782 | Untimed |

A was selected from eight arms on the first 117 Open blocks.
B and C are exploratory rescues reusing that split. Neither has
an independent second holdout. Scores are optimistic in giving away
all downstream changes. The highest allowances for A and B also
credit all downstream Pass1 work although neither implements it.
Even the corresponding zero-gain ceilings are 5.890 and 4.063.

**A.** [zipper.rs](zipper.rs) uses the histogram the front already
constructs. With rising tiers, kept demands of a precede its deleted
demands in L order. Walk F slices upwards. When the slice for a is
complete, all kept demands of a have already been counted. Start the
tail cursor there for future deleted demands. Earlier slices provide
all their own required prefixes. A second cursor at zero serves the
kept prefix in original demand order. Twelve-byte spans carry an end,
a retained origin end and an ancestry link. No hash or LF array. Width
balances, every spelled label, mark and skip are verified. Live scratch
peaks at 2,476,126 bytes on held, excluding stack and spare capacity.
A real consumer must coalesce, handle up to 6,166 active symbols,
manage word lengths and reject or fall back safely on capacity, mark,
metadata or edit failure. STOP before this extra work.

**B.** [direct.rs](direct.rs) eliminates the span array and the second
demand pass. It locates high-letter cursors from the end of L,
then emits ordered 32-bit labeled fragments from capped records.
Source overlaps, mark and skip are charged. It still costs more than
double the highest 3% allowance. STOP.

**C.** Even moving a whole F slice into its occurrence slots for free,
then paying the smaller remaining Pass1, misses by 18.74 core-ms. It
also misses without the overlap penalty. STOP before timing. A mechanism
that actually eliminates another stage changes this test.

[Time A](A/score.txt) and [time B](B/score.txt) on one pinned Xeon
Platinum 8573C VM CPU use the ratio of sums of per-block medians
against the real hot `construct_first_slot8` loop. Apply the ratio
to 2.084 ns per capped Open input record, convert back to maximal
runs. On held A would need a transfer factor at most 0.475 / 0.409
even with complete fusion against 0.824 / 0.815 inferred from that
control. See the raw paired tables for layout and order dispersion.
This uncertain transfer is a screening decision. No i9 measurement,
whole-call gain or conclusion about other constructors is asserted.

## Verification and reuse

The hash-based [reference constructor](phrase.rs) uses no input LF.
[The independent oracle](oracle.rs) checks every induced edge and
re-expands U. The same 431 Wikidata blocks and five other inputs
(21 more blocks) were checked against stock decoded bytes, route,
RLE1 and CRC, including the unused transformed non-Open blocks.
The guard projections therefore carry zero savings. Direct refusal
still has to leave the entire normal fallback available. The
standalone stream differential over 2,667 cases exercises errors,
truncations, concatenations and one-bit damage on both routes, with
16 error kinds and exact locations. It samples `decode_parallel`
and compares every case to `decode`. The abstract edge and walk
tests cover 5,325 binary and ternary columns, 39,758 marks, nine
tier arms and five singleton choices. These checks do not qualify
a new kernel for production.

Run inside this directory with the repository's pinned Rust and
Lean and the [canonical corpus](../../../bench/wikidata.json)
available at `corpora/wikidata.bz2` under the repo root.

```sh
python3 -B replay.py
python3 -B cost.py | cmp - prices.txt
python3 -B cost.py --train | cmp - training.txt
python3 -B score.py A | cmp - A/score.txt
python3 -B score.py B | cmp - B/score.txt
(cd ../../lean-bwt && lake build LeanBwt.Cost && \
  lake env lean -DwarningAsError=true ../composition-probes/ordered-phrase-column/Ordered.lean)
sha256sum -c SHA256SUMS
```

The deterministic replay rebuilds the complete structural tables
in `target` and requires byte equality. To repeat the local timing
run `bash time.sh A` or `bash time.sh B`. It prints its scratch path.
Use the original measurement heads `839bcd085` and `f94188462`,
respectively, for the exact harness of record. The same export pin
and kernels are retained here. Each of two layouts gets one warm
pair and 12 balanced observations on each Open block. Output files
are `default.tsv` and `jcc32.tsv` in a fresh export. The first column
is the zero-based scanner block ID. Timing column `first` is 0 for
control first and 1 for candidate first. For B, `demand` is the number
of capped records touched by its reverse suffix scan, `spans` is zero.
The structure tables keep `runs` and `records` distinct. On non-Open
rows induction fields are hypothetical only, and C leaves post-edit
fields zero. Both [score](score.py) and [price](cost.py) exclude
those rows from every Open charge.
