# One more command in a full 32-bit link

Hold `decoder-composition--implicit-first-link`, across permutation
constructor golf. Pinned `0b845988af982f1660138a36dc9152d2a9376f30`,
24 December 2026. The release metadata changed, source and price
map are unchanged from [#4005](../fenced-prefix-links/REGISTER.md).

## A different unit of composition

The accepted contract concerns the expanded bytes in primary order,
their length and CRC, and the same decisions on malformed and capped
inputs. It does not require one visit or one code per physical row.
[#4005](../fenced-prefix-links/README.md) needed a distinct code per
closed literal word. [#3929](../../permutation-product-probes/alphabet-dag-literal-contraction/)
took ready literal suffixes with other commands and charged an additional
construction pass. [#3985](https://github.com/lmmx/mibz2/pull/3985)
considered recovering labels along a fixed graph.

Change the readout to a *pair of adjacent links on a shorter orbit*.
The low field of the previous link names the current source. A final
layer H may omit its head command and use the entire remaining payload
for any already closed tail, including a LONG or other nonliteral.
Use a u16 side entry indexed by that source for H only. Keep the
incoming address in the tape, along with the payload of the new link.
The mark seeds readout, including the two sides of a segment or page
break. This eliminates the vocabulary product for the last layer.
The price includes side writes, wider transfer and head recovery.

Production streams by **last** letter. Group *all* commands ending
in a chosen H letter into H to avoid a second queue pass. Limit the
earlier stages to literal interval closures. No H source can itself
be swallowed. Older completed commands with a non-H final letter
are eligible as entire suffixes. Protect all 96 anchors between
layers, keep AA observations on the original arrows and preserve
every orbit. Require room for the two code intervals, empty and stop
at the original target width. A refusal incurs the unchanged path.

## Decision before data

1. Build two 256×256 arrow measures by **queue** and literal status
   from the first 117 enabled blocks of the canonical WD x1. Exclude
   protected incoming arcs. Predict early deletions E, H deletions J,
   side heads H and gathers Q. Train at most three fixed assignments
   by integer hill climbing. Allow at most 4,096 explicit closure
   slots and four early layers. Optimise avoided visits or a priced
   objective that discounts uncombined head and tail emissions.
   No data-dependent selection on the last 116. Freeze one table
   before applying the assignments to held-out or timing anything.
2. Independently verify the matrix, ordered readout, AA boundaries,
   all anchors, count, length and every original code on exact
   graphs, including small adversaries. A discrepancy invalidates
   the arm. Match census admission against both production panels.
   Charge zero savings on non-Open including guards.
3. Use the same [machine model](../fenced-prefix-links/cost.py)
   throughout. Per physical row the all-fused fantasy grants
   `(E+J) (chase+spell)/m`. The proposed two-command writer still
   spells J tails independently. Its allowance is
   `((E+J) chase + E spell)/m` less the 3% requirement. Report both,
   the fixed 117 core-ms and pair sensitivities, and the 10 GB/s gap.
   No LONG, guard, CRC, page or upstream credit. This is a necessary
   economic screen conditional on the unchanged price of an emitted
   command, not an instruction lower bound.
4. If free construction clears the two-command hurdle, test **one**
   safe Rust constructor against the original queue wire in matching
   default and JCC32 Skylake builds (1.99.1). Take one warm pair,
   then 12 alternating pairs per block on CPU 2, per-block medians
   summed. Include anchor handling, exact visit certification, AA
   groups, side writes and the full original address space. Keep
   raw pairs, disassemble and compare packed output against the
   independent oracle. Use the marginal row price at both aggregate
   ratios, report old prices 0.294 and 0.453. Require 3% in both held
   cells at the central price and two-command credit, before any
   elaborate consumer. If the fused fantasy alone survives, a further
   arm requires an actual cheaper emission mechanism and new preregistration.
5. A survivor must charge the remaining dictionary, tape, segment
   reconstruction, edits, fallbacks, memory, cap, output and CRC.
   Register i9 predictions and whole-call gates before timing.
   No new unsafe, no source edits, no release work or heavy bench.
   A VM gate grants no adoption.

Budget 190 minutes from acquisition (through 13:43 UTC) for experiments.
Allow later verification and integration. Record a falsifiable STOP or
a scoped implementation and review handoff.

## Training freeze, before held-out

`fit.rs` consumes just the first 117 enabled blocks in production
order. Seeds, move order and 32 starts per objective are fixed.
A maximises E+J. B and C maximise 32E+14J minus 4Q+H or 6Q+3H
respectively. Here H in a formula counts side heads. The selection
score is 32E+14J−5Q−2H. This discounts chase-only savings and
penalises gathers and side writes. It is a search heuristic.

|Table|Early layer sizes|Slots|E|J|Q|H|Selection|
|---|---|---:|---:|---:|---:|---:|---:|
|A|12, 14, 19|3,920|1,820,307|2,922,075|9,277,404|4,092,382|44,587,090|
|B|6, 6, 7, 9|4,010|3,260,159|1,127,574|8,129,334|1,440,105|76,584,244|
|C|5, 6, 8, 9|3,880|3,223,321|857,368|7,583,276|950,331|75,332,382|

Freeze **B** for paid work. The other two calibrate the possible
confusion between visits and spelling. B saves 33.64% of visits but
only 25.00% of emitted commands on training. Predict 32–35% and
24–26% respectively on held-out, charging around 62% indirect reads
and 11% u16 side writes per m. Expect around 0.57 ns/m left for *all*
new costs after reserving 3%, giving a constructor hurdle near 2.49×
the original queue wire at the common marginal rate.

Use `F = slots + original_dictionary_size`, `L = F + 1`. Early
codes are in [0,F). A side head uses L plus its suffix code or L+F
for no suffix. Require L+F strictly below the stop code. Reject a
non-fitting book. Protect pins after every earlier layer, including
zero. The side code is the original unshifted command. Never assume
the current letter is recoverable from the ending letter of a queue.

