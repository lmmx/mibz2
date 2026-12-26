# Partition the older public call without depending on switch order

26 December. Prior knowledge includes [the cold and repeat differences](LIFETIME.md)
and the default API averages in [the first ledger](LEDGER.md).
Search terms included `Shapley`, `cold scratch`, `charged CPU`,
`caller drop` and `interaction term`. This reuses the verified 0.5.35
i9 first-call and repeated-lap study. The differences already known
determine some of the point estimates below. They are arithmetic
predictions. The joint endpoints, residual signs across rounds and
relative sizes across both inputs have not yet been tested.

## Allocation rule

Use every matched round and both orders in the complete 2 × 2 for
scratch and workers, keeping the destination fresh. On any additive
metric X compute A = api − 0, S = ((0 − S) + (W − SW))/2,
W = ((0 − W) + (S − SW))/2 and R = SW. Then

    X(api) = A + S + W + R

These are an API versus research wrapper contrast, scratch, workers,
and remainder. Average over switch orders to share the interaction
equally. Report both single-order results in the [previous table](lifetime.txt).
Do not assign all of A to discovery, S to drop, W to launch,
or R to load imbalance. W keeps workers across calls and adds locks.
The first call includes the launch. A fresh page still costs something
in every arm. K/10 is system CPU per place including other costs too.
No pooling across rounds, files, builds or code versions.

Verify the original records again. Require exact closure per round,
and before and after averaging. For each build and large input
show mean API, A, S, W, R in T, U/10, K/10, C/10 and H, and in
minor faults. Here C is worker-ms U + K and H in wall ms is T − C/10.
Give round-paired 95% t intervals for H, C/10 and T including
the **sum** A+S+W, without combining marginal endpoints.
Compute first and mean repeat separately. Test the contrast
(A + S + W) − R directly for H. Also count rounds where R is
negative or exceeds H(api). Report large reversals, including
an apparent reduction in H accompanied by longer T.
No rerun or change to a physical comparison.

## Forecasts and use

On the first call predict across each of the four cells
1. S is the largest of the three H reductions, strictly so even at
   the lower endpoints of paired S−A and S−W. In the ×4 means
   expect S around 1.8–2.1 ms and R around 1.4–2.1 ms per place.
2. Average W lowers H but adds scheduled CPU. Mean R is positive.
   A + S + W accounts for over half of H, with positive lower
   endpoint for the joint majority contrast. If that endpoint
   crosses zero report the share as suggestive only.
3. On ×4 expect the lower endpoint of combined T savings to be
   below 1 ms. On repeats expect both S and W still to reduce H
   on average, but A below 0.6 ms in absolute value. Report all
   misses by cell. If R is small, most of the **measured discrepancy**
   can be associated with these switches. This does not establish
   that even one of them can be applied for free to a fresh call.
