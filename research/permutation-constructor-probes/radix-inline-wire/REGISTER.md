# Can a short word ride in the same four-byte link?

Frozen before measurement, 24 December 2026. Investigation
`permutation-constructor-golf--radix-inline-wire`, master
`95316690d987021a77f746ba2df6f3907a3f95d2`. The paired ideal-parts matrix is
stale. Use the reconciled 0.5.35 profile for fresh 10T direct, never its historical
product headroom. #3929 (`45291878d40e`) stopped widened and compacted
alphabet-DAG approaches and explicitly asked for a four-byte alternative.
#3878's bitset and bipartite pull remain closed. No post-wiring pass.

Test a safe radix-16 code for literal chains up to length three during a
single pass over the actual queue. Prepending digit d to existing code c gives
16 + d + 16c. A prior successor with c < 272 is eligible. No graph
compaction, no membership bitset. Two layouts at most plus one rescue
if warranted. At 25% fewer visits, the optimistic 0.5.35 ceiling from
170.57 ms chase and roughly 216 ms spelling rows is 8.4 ms x4 after
ten-way scaling and overlap. The target saving is 4.40 ms. No credit for
smaller tables, omitted first touch, long visits or upstream work.

Use SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915,
the 431 block Wikidata corpus. Match counts against block-costs.tsv. Check all
233 Open blocks. Report the last 116 as held out and the first 117 separately.
Fixed active bytes, no fitting on these blocks. One pinned VM CPU, release
optimisation, stock and JCC32, unscored warm-up then 12 balanced rounds per block,
per-block medians then sum. Preserve raw rows. Compare to shipped
wire_fwd_edges_aa including queue and epoch handling. Verify every candidate
arrow against the original walk, the primary and 96 anchors, exact cycle
length and total emitted labels. A discrepancy invalidates that arm.
The diagnostic never sends experimental data to the decoder or changes
fallback, CRC or malformed-input handling.

Early gate, intentionally generous. Transfer the incremental ratio to
0.294 ns per original row (also show 0.453). Apply that extra CPU cost
and the exact visit reduction to the shared planner, including overlap.
Charge no penalty in the optimistic screen for any unpaid work, including
dictionary deployment, interval RLE1 repairs and multithreaded effects, but
identify and budget it. If neither build can reach 3% on the held-out sample
even then, STOP that representation. Only if the projected gain survives
both builds proceed to a fully charged protected consumer, malformed
differentials, guardrails and registration before physical testing. No
mechanism claim about counters. At most 75 minutes from acquisition,
three variants, two builds per variant and one measurement per valid build
(excluding compile repairs). No production change or workstation spend here.

## Rescue R, frozen before its code and measurements

The stock build at 5b293cf29 gave only 8.70% fewer held-out visits
with triples and 7.41% with pairs. Even free construction cannot clear
3%. Both branches drop eligibility on a whole band at any chunk/epoch
crossing. Use the third and last arm to remove that restriction and
test a single-add encoding. Use all ASCII codes 32..127 in production
order. A committed literal d in 0..95 can be prepended to an active
literal link g by adding (96 + 96*d) << bits to g. Each pair is final,
no unpack/repack in the candidate arithmetic. Reserve 9408 codes for
short words and use the remainder for old codes. Preserve 96 protected
anchors. Feed every fragment from the actual OutQ reader. Exactness
checks, primary gate, repeat count and pricing unchanged. Balance
two-arm orders 6/6. The input and split remain fixed. As the earlier
arm totals are known this is an exploratory rescue, no claim of fresh
confirmation. No further arm if the paid upper screen fails.
