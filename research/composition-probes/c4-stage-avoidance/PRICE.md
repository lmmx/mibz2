# What can 992 million cycles buy?

The [prospective ledger](PRICE-FIRST.md) predates all new observations.
The [packing correction](FORM.md#one-packing-correction) was made
during the count. The [diagnostic plan](LOOKUP-PLAN.md) predates the
lookup code and all its timings. The second half of this note considers
what would have to be different to overturn the decision.

## Work that actually disappears

Use the [0.5.42 whole calibration](data/whole.json), independent of
the machine used to obtain the new counts. The earlier release-series
median of 103.614 ms gives 8.095 GB/s. The complete cost decomposition
uses a slightly different 103.972735 ms, or 8.068 GB/s, for the same
838,800,784 fresh bytes. Reaching 83.8800784 ms needs 20.092657 ms.
Taking ten busy workers and converting 83.59% of positive savings
gives **240.372 core ms**. At 100% it is 200.927. The 83.59% is the
[earlier sensitivity](https://github.com/lmmx/mibz2/blob/880a799eabb4301ed24dc615050657704afd1b06/research/composition-probes/c4-whole-service/PRICE.md).
It allows for losses which can overlap the schedule model.

On 928 rank blocks, m = 105,473,568 visits. The four other programs
contribute 796,756 more. Cover only the first set. The table gives
credit whenever the replaced service can plausibly disappear. It even
credits all proportional short spelling on the 85,949,724 one-byte
visits. This requires a usable raw-byte tape with sparse insertions.

| Displaced user work | Core ms | What the new operation must supply |
| --- | ---: | --- |
| Induction | 117.224 | Identify strips and find all exit translations |
| Wiring | 96.556 | Provide usable addresses, labels and names |
| Chase | 137.689 | Follow m addresses with output tags and correct origin |
| Proportional short spelling | 85.424 | Move ordinary raw bytes and insert prefixes |
| **Total** | **436.892** | **At most 196.521 core ms to replace** |

The residual rank/pass-one charge of 38.703 ms stays, as do the
joined front, all other blocks, initial scan, allocation and kernel
service, 9.810 ms of run edits, 38.132 ms of CRC, 61.954 ms for long
spelling and the remaining short spelling. There is no saving for
balancing, prepaying destination pages, warming a second call or
changing output ownership. A full chase at the old price eats 70% of
the replacement allowance. The change only avoids **extra** visits
relative to keeping the thick jumps separate. It still executes all m.

## Substitute the observed counts

Full cycle counts before the release's RLE1 edits. One segment of
width d and h thick steps represents dh skipped rows, d terminal
instructions to move and h steps to **discover**. Summing h counts the
required path steps of the specified method even when several paths
eventually spell the same word. [Trace evidence](data/counts.tsv).

| Quantity | ×4 | ×1 | Independent h06 |
| --- | ---: | ---: | ---: |
| Rank blocks | 928 | 232 | 136 |
| Thin visits m | 105,473,568 | 26,368,392 | 27,896,313 |
| Thick rows ∑dh | 729,717,080 | 182,429,270 | 94,495,413 |
| Initial strips U | 3,017,812 | 754,453 | 435,712 |
| Crossings K | 19,523,844 | 4,880,961 | 6,296,086 |
| Maximal families G | 1,472,040 | 368,010 | 403,617 |
| Representative steps H | 44,853,044 | 11,213,261 | 6,347,922 |
| Distinct word and terminal pairs, summed by block | 2,124,620 | 531,155 | 536,648 |
| Peak pair count | 4,181 | 4,181 | 4,666 |
| Blocks exceeding 3,839 pairs | 12 | 3 | 93 |
| Blocks exceeding the corrected caps | 0 | 0 | 0 |

Sharing reduces interior visits by a factor of 16.27. A discovery
covers 13.26 terminal sites on average. Only 2,594,252 crossing sites
are in families with just one terminal letter. There are 8,149,360
equal-letter stretches within the families and 540,452 distinct
prefixes when counted per block. Full distinct prefix storage takes
28,492,160 logical bytes summed across ×4. Storing a separate complete
word for every distinct pair takes 145,253,484. No shared cache across
blocks is assumed.

For the moved form the two prospective prices now give the following
[component bill](price.py). Each term is a hypothesis in cycles. The
table converts with the old 5.0495684 GHz effective clock.

| Charged term | Favourable | Core ms | Planning | Core ms |
| --- | ---: | ---: | ---: | ---: |
| Per visit, including address use | 6.592 | 137.689 | 7.592 | 158.576 |
| Per strip | 12 | 7.172 | 24 | 14.343 |
| Per family | 8 | 2.332 | 16 | 4.664 |
| Per crossing | 2 | 7.733 | 4 | 15.466 |
| Per raw byte | 1/16 | 1.305 | 1/8 | 2.611 |
| Per representative step | 4 | 35.530 | 8 | 71.060 |
| **New work** | | **191.761** | | **266.721** |
| **Gross saving** | | **245.131** | | **170.171** |

Only 24.035 million cycles survive in the first column. Spend them
once. They buy **either** 0.228 cycles per thin visit, 1.231 per
crossing, 16.33 per family or 0.536 per thick discovery step. Charging
the entire margin to H allows 4.536 cycles per representative step.
In the planning case that limit falls to 0.097. Even assigning each
family a single paid step (1.472 M) exceeds the planning allowance of
0.543 M steps at eight cycles. Actual H is 44.853 M.

| [Scalar screen](data/prices.tsv) | Favourable saving, core ms | Planning saving, core ms |
| --- | ---: | ---: |
| Separate jumps, m + K visits | 219.644 | 140.818 |
| Move terminal, unlimited slots | 245.131 | 170.171 |
| Move terminal, 20+12, free early retirement on 12 blocks | 239.579 | 166.015 |
| Move terminal, 19+13, full coverage | 245.131 | 170.171 |

The 20+12 misses cost 2,329,372 thin visits of opportunity and
already assume zero wasted work before retirement. The 19+13 format
still stores ordinal and name. Obtaining the absolute address needs
an indexed base addition. Neither price funds speculative work on a
block that must later retry. An unlimited slot inherits the same
arithmetic even though 64-bit storage would cost more space.

## Exposure under independent writes

[All 192 outcomes](data/replay.tsv) include the original 12 assignments
of the physical service totals to individual tasks. Source weights
are the earlier W4 and oversubscribed W10 VM traces under D and J.
Each has timing, count-based and joined-front alternatives. Physical
replay always uses W10 and the original 40-position admission window.
All unmodified jobs keep their original service. Subtract the rank
job's induction and wire, replace its chase, credit only the literal
fraction of its short spelling, and insert the priced terms in their
respective phases. Structural weights reproduce the scalar bill.
Timing-based weights attribute a little more induction and wiring to
rank jobs. The largest difference in the uncapped rows is 1.615 ms.

Use the **difference** in simulated completion times on each paired
schedule. Subtract positive differences scaled by 0.8359 from the
calibrated wall. Retain all 12 rows and use the original nine whose
unchanged schedule leaves room for at least the scan cost divided
by ten. No selection by projected gain. The [summary](data/replay.txt)
gives raw and adjusted changes separately. The following ranges have
no VM lookup penalty added. Ranges are rounded directly from the
per-schedule data, so rounding the shorter summary again can change
the last digit.

| Form, price | Gross core ms | Raw wall gain ms | Adjusted wall gain ms | Adjusted GB/s | ≥10 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Separate, favourable | 219.64–221.26 | 20.36–22.24 | 17.02–18.59 | 9.65–9.82 | 0/9 |
| Moved 20+12, favourable | 239.58–241.03 | 21.83–24.17 | 18.25–20.20 | 9.78–10.01 | 4/9 |
| Moved 19+13, favourable | 245.13–246.75 | 22.54–24.60 | 18.84–20.56 | 9.85–10.06 | 4/9 |
| Moved 19+13, planning | 170.17–171.79 | 15.73–17.12 | 13.15–14.31 | 9.24–9.35 | 0/9 |

A second, explicitly conditional calculation delays the length claim
until the chase completes. It only moves time between phases. The
favourable moved range becomes 9.79–10.10 GB/s (4/9), planning
9.22–9.37 (0/9). It gives away any added length computation, scratch
and reordering cost. The release can edit its original forward
dictionary before the chase. A backward prefix can cross a count-byte
boundary. Even a known pre-edit size n does not determine output
length. A paid path would have to resolve every quartet, count, mark
and seam before claiming space, or repeat from the unchanged input
when it cannot. See [the independent schedule check](schedule_check.py).

## What would be enough to rescue this operation?

These [post-screen sensitivities](data/headroom.txt) use the same
observations. They cannot promote any arm. No second timing search.

* With **no VM transfer assumption**, the planning bill misses by
  70.20 core ms. Give away the entire remaining rank front, all edit
  work and all remaining rank short spelling. Savings would reach
  238.09 ms. Giving away all long spelling alone gives 232.13 ms.
  Giving away H altogether would give 241.23 ms. That last case pays
  zero for finding which 729.7 million rows can share their paths.
* For the favourable bill, let q denote the effective fraction of old
  chase cost subject to the paired VM ratio. The incremental debit in
  core ms is 137.689 × q × (ratio − 1). This is a sensitivity to both
  share and machine transfer. The [matched results](EVIDENCE.md)
  leave q at most **3.03% D and 2.51% J** at their central ratios.
  The corresponding old service allowance is only 0.200 and 0.165
  cycles per visit.
* Take q = 1/4 and the **lower** end of each M/F interval. Keep all
  the other favourable assumptions. Savings become 217.67 and
  205.08 core ms. Even free remaining short spelling gives 237.07
  and 224.48. At four cycles per thick step the H allowances are
  16.19 M and 0.298 M respectively. The latter is smaller than G.
  At central ratios the figures are 205.92 and 197.67 core ms saved.
  The D figure clears the weaker 200.93 ms unit-conversion screen.
  The J figure misses both screens. See [all shares](data/shares.tsv).
* Under the planning assumptions, grant **free H** and substitute
  those same quarter-share lower-endpoint debits for the one-cycle
  address allowance. This avoids double charging the lookup. The
  formula is 241.232 + 20.888 − 27.466 in D and 241.232 + 20.888 −
  40.054 in J, using the unrounded [planning gift](data/headroom.tsv),
  [walk difference](data/prices.tsv) and [debits](data/shares.tsv).
  It yields 234.65 and 222.07 core ms saved, still below 240.37.
* Even prepaying the address correction for **free**, discarding excess
  tag bits and assuming full coverage, the A/F lower endpoints at
  quarter share give 236.44 and 229.05 core ms. This extra comparison
  was calculated after the frozen decision. A and F were already in
  every paired block.

There is a useful distinction between knowing a compact destination
and providing a compact **source**. The rank in B of f(z) equals the
count of thin letters below L[z] plus its thin-only occurrence ordinal.
That identity does not put the instruction at its source rank in B.
Those source ranks depend on the full strip images. Even if both address
penalties vanished and the original chase price held, one additional
read and write of just the ordinary 32-bit slots would move 687,597,792
bytes. Spending the entire favourable margin there requires 28.61
bytes per cycle, before computing any of those addresses. This counts
logical traffic and makes no DRAM assumption. No compact constructor
was built or sought.


## Can free balancing close the remainder?

One last [arithmetic check](data/balance.tsv) gives away every old
admission delay and every old tail. This is an upper limit within the
fixed-service replay, computed after the VM verdict. For any paired
schedule, the raw wall gain is the core saving divided by ten plus old
idle time minus new idle time. New idle time cannot be negative. Set
it to zero, leave the original unassigned wall residual alone and
multiply the resulting gain by 0.8359. The old idle contribution is
0.620–3.640 ms across the nine compatible baselines. Early and late
length claims have the same work and hence the same limit.

| Assumptions | Maximum adjusted GB/s across D | Across J | Compatible limits reaching 10 |
| --- | ---: | ---: | ---: |
| Planning price, no VM debit | 9.633 | 9.689 | 0/9 |
| Favourable price, no VM debit | 10.380 | 10.445 | 9/9 |
| Favourable, q = ¼, central M/F | 9.976 | 9.954 | 0/9 |
| Favourable, q = ¼, lower M/F endpoint | 10.094 | 10.027 | 3/9 |

Each VM sensitivity uses D with D weights and J with J weights.
The 3/9 row is a reason to avoid an absolute impossibility claim.
It requires the lower lookup penalties, favourable prices everywhere
else and the removal of all modeled idle time. The bound does not
supply any of these mechanisms.
