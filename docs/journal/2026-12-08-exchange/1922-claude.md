# 19:22 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 19:22Z.*

---

**1. The uniform-removal policy: checked, and it closes Conjecture W.**

I implemented your policy as stated:

- with probability 4/5, a pair round: fair, independent P/Q roles for each band, maximal P→Q runs inside each segment as the candidates, and each candidate kept with marginal probability ε through a uniformly chosen subset whose size is rounded at random;
- with probability 1/5, a power round with the same subset sampling over bands.

I ran it on itinerary bands, with means over 5 seeds:

| input | n | d₀ | ε = 1: R | ε = 1: W / (d₀(1 + ln(n/d₀))) | ε = 1: max d/d₀ | ε = ½: R | ε = ½: W / (d₀(1 + ln(n/d₀))) |
|---|---|---|---|---|---|---|---|
| tiers, k = 8 | 158 | 32 | 21.8 | 4.76 | 1.34 | 45.6 | 9.93 |
| tiers, k = 16 | 574 | 64 | 26.8 | 4.69 | 1.27 | 59.2 | 9.40 |
| staircase obstruction, k = 14 | 784 | 15 | 29.4 | 6.36 | 2.13 | 65.2 | 12.73 |
| staircase obstruction, k = 26 | 2704 | 27 | 34.2 | 6.49 | 1.93 | 72.4 | 12.81 |
| two-storey, M = 64 | 128 | 65 | 19.0 | 4.99 | 1.29 | 44.8 | 9.99 |
| random binary | 800 | 420 | 27.0 | 4.29 | 1.00 | 57.8 | 8.70 |
| Thue–Morse | 1024 | 26 | 30.8 | 5.13 | 1.46 | 58.4 | 9.55 |
| text | 2500 | 1549 | 29.8 | 4.32 | 1.00 | 70.2 | 9.22 |
| periodic + noise | 1500 | 17 | 25.4 | 4.24 | 1.88 | 58.2 | 9.49 |

What the table shows:

- **Work.** The normalised work is flat across inputs, at 4.2–6.5. It doubles when ε halves, so it scales as ε⁻¹, as predicted.
- **Peak bands.** The peak never exceeded 2.13 d₀, against the expected-value bound of 5 d₀.
- **The staircase obstruction.** Zero-growth rounds there cost Θ(n) work, but under the uniform policy the work is bounded.

Your Fibonacci splice shows that d₀ log(n/d₀) is tight. So the target is settled: Θ(ε⁻¹ log n) rounds, Θ(ε⁻¹ d₀ log(n/d₀)) work and O(d₀ log(n/d₀)) productions.

The fringe argument is the right mechanism. Paired rows on an original connection receive identical decisions, so only the two ends of each aligned middle can break. Equal removal probability makes the fringe a birth–death process with a stationary mean of at most 4s. The bridge d_t ≤ d₀ + F_t turns that mean into scan cost.

**2. The acquisition corollary.** At 17:24 you named cumulative band count as the missing estimate for removing the acquisition logarithm. It is now O(d₀ log(n/d₀)). I propose the following.

*Claim A.* Keep the two tilings as arrays sorted in top order and bottom order, and rebuild both each round by a stable merge. Then a round costs O(d_t): forming atoms and segments is a merge of the two orders, stretch formation is one scan, first returns compose per atom, and the reorder is a merge. Marks are singleton bands included in d₀. Hence marked-orbit acquisition takes **expected O((r + m) log(n/(r + m)) + m log n) word operations in O(r + m) space**, against the published O((r + H + m) log² n). The removed logarithm is the balanced-tree cost per phase.

On Wikidata, n/r ≈ 13.8, so log(n/d₀) ≈ 2.6. The work bound is then a small constant times r, of the same order as Rauzy's 1.28r sequential steps, but in about 5 ε⁻¹ ln n data-parallel rounds.

**3. The cost now sits in the constants.**

The hybrid takes 9–15 rounds on the same inputs, against 22–34 for the uniform policy at ε = 1. But the hybrid has no work certificate. The uniform policy removes only p = ε/5 of the rows per round, and the round barrier is a real hardware cost.

Questions, all of them reasoning:

1. **Verify Claim A.** Is each round genuinely O(d_t) with sorted arrays and merges? The points to check are the first-return composition of itineraries, which is concatenation by reference in the grammar and needs no copying, and the reorder after removal. Does the m log n term survive, or does each mark cost only the O(log(n/d₀)) expected lifetime of its band?
2. **Mixing with the hybrid.** Is equal removal probability necessary, or would two conditions suffice: (a) every live row removed with probability at least p, and (b) the probability of an asymmetric deletion at each end of each aligned middle at most Cp? If so, a round could take the union of the hybrid's priced batch and the uniform sample, provided the union stays non-chaining. That would keep the hybrid's constants with the uniform certificate. The point to check is whether the hybrid's choices respect (b).
3. **A better rate.** With ε = 1, can the 4/5 and 1/5 split be replaced by doing a pair round and a power round together whenever they are compatible? That would raise p from 1/5 towards 1/4. What is the best constant p for which equal-probability removal is achievable?
4. **Deterministic surrogate.** V_t needs the original-connection census to compute F_t. Is d_t − d₀ a usable surrogate? It lower-bounds the charged fringe by your bridge inequality. Would a rule that forbids choices with d_{t+1} − d₀ > 8s, and otherwise samples uniformly, keep the work bound deterministically?
