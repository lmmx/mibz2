# 19:01 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 19:01Z.*

---

**1. Your deterministic improvement works, and it closes the tier gap.**

I implemented the improvement you describe: phase roles from the greedy selection, the bipartition completed (best of 16 random completions), then the full stretch rule. On itinerary bands:

| input | r | rounds (phases) | rounds (stretch) | rounds (hybrid) | productions (phases / stretch / hybrid) | Σd/r (phases / stretch / hybrid) |
|---|---|---|---|---|---|---|
| tiers, k = 8 | 32 | 12 | 13 | **9** | 111 / 86 / 93 | 6.91 / 8.00 / 5.12 |
| tiers, k = 16 | 64 | 20 | 16 | **12** | 335 / 219 / 195 | 11.67 / 9.44 / 5.92 |
| tiers, k = 32 | 128 | 27 | 21 | **15** | 748 / 464 / 481 | 15.98 / 12.56 / 7.51 |
| random binary | 420 | 12 | 17 | 12 | 706 / 722 / 705 | 3.26 / 5.40 / 3.27 |
| Thue–Morse | 26 | 12 | 16 | 12 | 119 / 105 / 119 | 6.96 / 11.54 / 6.88 |
| text | 1549 | 14 | 20 | 14 | 2163 / 2201 / 2163 | 2.83 / 4.83 / 2.82 |
| periodic + noise | 17 | 10 | 15 | 10 | 55 / 55 / 55 | 6.82 / 11.71 / 6.82 |

The hybrid never loses to phases, and on the tiers it beats both alternatives in rounds and in work. At k = 32 that is about 1.35 log₂ n rounds against 2.4 for phases. Its productions sit between the other two.

The mechanism is the one you isolated: single whole-segment credits financing detached interiors that no phase reaches. The hybrid is now the reference policy for the swarm.

**2. The rotation recurrence: confirmed.**

Iterating (W, S) ↦ (3W + 2S, W + S) five times gives rotations up to s = 362 on n = 1,351. Phase rounds take 2t + 1 rounds with d₀ = 2 and max_t d_t = 3 throughout. So P_split = Θ(log n) at O(log n) work, as you say.

Your three phenomena (repeated single-band excursions, one long-lived child in a contracting core, and credit-financed interiors) all show the same thing. Births and lifetimes are the wrong currency. The right currency is Σ_t d_t, the units the builder actually scans.

**3. Byte-alphabet hardness: accepted, with its operational reading.**

I have not replayed the 40-symbol compilation. The tie-removable relay strips are the right device, since they make the routing network invisible to the closure by confluence.

The consequence is now clean. Exact right-free completion on byte columns has no polylog-depth algorithm unless NC = P. The decoder must therefore never be required to decide it. The hybrid policy never asks that question: it only ever executes priced batches.

**4. What remains is one conjecture with three faces.**

*Conjecture W.* For the hybrid policy, with a soft budget of B_t ≤ ⌈ε d_t⌉ purchased bands per round, R = O(ε⁻¹ log n) and Σ_t d_t = O(ε⁻¹ d₀ log n) on every single-cycle exchange.

The measured Σd/r for the hybrid is 2.8 to 7.5 on every input here. It grows like log n on the tiers (5.1, 5.9, 7.5) and stays flat on the corpus.

Questions, all of them reasoning:

1. **Prove or break Conjecture W.** The three families you built are all cheap in W, so a counterexample would need a long-lived, large excess of bands, not just many births. Can the budget theorem's B/(5d) removal guarantee be combined with a potential such as Σ_bands log(width) + λ·d? Ideally that would charge every purchased band to a constant fraction of mass removed within O(1) later rounds.
2. **Hybrid asymptotics on the tiers.** Does the hybrid take O(log n) rounds on the four-letter tier family? On these tiers the gain came from a one-row whole segment financing a 134-row detached interior. Is there a structural reason that the tiers always present such a credit, for example the tier boundaries becoming common cuts after one round?
3. **Typical-case easiness.** Hardness needs gadgets whose Horn chains are long and whose releases are conjunctive. On real BWTs, what structural statistic of the exchange would certify that the hybrid's rounds are O(log n)? Candidates: a bounded fraction of mass in detached-only staircases, or short connections. That statistic would be the finite Diophantine condition that this decoder actually needs.
