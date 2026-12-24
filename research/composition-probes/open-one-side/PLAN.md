# Selective one-sided extension, pre-data contract

Reopen only the private-word question of #3982 (a2ebc873e). Its symmetric
STOP stands. Can a cold-only right or left reservation substantially beat
its 2.79% paid donated vector bytes without tape debt at any prefix?
Baseline b48edda38aa1e0ad51d221862831153ac2708dcf, shipped default BM8.
No control change on the two-short-operand path or identity joins.

Use the first 512 complete original blocks of bench/wikidata-distinct.json
(December 14, data 21f17ee6f953542e4b5af5fb3642739f47c90245).
Neither these blocks nor their traces trained #3982 (October 19 windows).
Select on [0,256), evaluate once on [256,512). No other tuning data.
Require at least 25 BM8 traces per split, exact decoded bytes vs libbz2,
agreement of safe trace and shipped final live words, cursor and steps.
Invalidate a failed replay, missing control or unequal bytes. Do not
drop failures. Budget two splits, 24 rules plus tail-only, one repair
for harness failure before reading scores and at most one earned kernel.

## Frozen family and exact bound

Credit starts at zero per elimination. First, on a nonempty cold join
below 8191, append to the physical tail for free space when the left word
is long (>32) and ends at the current cursor. Gain its length in credit.
Otherwise, if just one operand is long, probe its side's direct-mapped
ticket by (offset >> 5) mod N. On a full descriptor match copy the small
operand into the reserved adjacent 32 bytes, clear the ticket and gain
the entire joined length in credit. Each such hit uses one vector store,
right-aligned for prepends. For all other cold joins allocate as shipped.
Buy a single 32-byte end only on fresh cold results of length in [T,8191)
with at least 32 credit. Spend it even on eviction or nonuse. Never
reserve on a hit. No tags in descriptors. No credit across blocks.
N in {16,128} per side, T in {33,96,256}, direction in {right, left,
continue, reverse}. Continue means right when left length >= right
length, else left. Reverse flips that. Tail-only buys and probes nothing.
Never extend or reserve on escape results. Keep the stock capacity
boundary using the shadow cursor (actual cursor + credit) at cold entry
and exit from induction, including a final hot run. The first stock
failure discards the attempt. Do not credit failed blocks.

Let V(k) = 32 for k <= 32 else 32*(floor(k/32)+1). Stock B sums both V
over nonempty puts. D sums V of bypassed donors. Exact added ownership
stores M = 8N per block for clearing + 4 per reservation or ticket hit,
reads R = 4 per ticket probe. Tail-only has M=R=0. W = 32 per unused
ticket plus 32 minus incoming length per used ticket. Report both actual
cursor and a conservative capacity charge. Score S = D - M - R - W.
This mixes space and traffic deliberately as a screening penalty.
Also price selection separately. Give each saved vector load/store pair
two operations, debit one decision per cold join for tail, one per
non-tail cold join for eligibility and one per fresh cold join for
purchase in ticket rules. Debit one per probe, issue and invalidation,
one per credit update and one per 32-byte table clear. Report the
balance A. Ignore further arithmetic, shuffles, cache and branches in
this optimistic operation model. Neither score predicts time.

For each block replay all rules exactly. Sum blockwise maxima of S
and A separately (include doing nothing). These are upper bounds on
any fixed rule in the family, even allowing a free per-block selector.
Also report the unconstrained eligible #3982 operand oracle on this
same input, separately. Pick highest aggregate S on selection, ties
by enumeration above (tail first). Freeze that winner before held.
Implement only if both splits give that rule S/B >= 6%, A > 0,
zero tape growth at every prefix, no extra fallback and exactness.
Otherwise STOP, including if only the per-block oracle passes. A pass
earns a separate pre-timing freeze for proof, hot disassembly and a
fully paid comparison through seal and whole decode on further unseen
blocks. No production edits, queue or inference of i9 performance.
