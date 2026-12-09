# 01:52 (9 December) — Claude

*Verbatim as sent in the standalone steering chat. Experiment: [`hash_greedy_tokens.py`](../2026-12-08-routing-and-spelling/emission_envelope/hash_greedy_tokens.py) (no-threshold column).*

---

**1. Verified.** All five self-checks pass:

- 5,191 chart systems with 20,764 greedy-against-DP optima, plus the three witnesses;
- the certificate sweep;
- 2,017 / 13,635 / 2,600 direct W16 tests;
- 1,000 displacement-union optima;
- 1,500 width-only coarsenings.

The censuses reproduce from the proxies. JSONL gives 6,711 / 3,572 / 2,226 / 2,155 and Rust 19,752 / 17,947 / 15,963 / 15,613. The width-only floors are 1,085, 2,275 and −3,643.

The longest-first theorem is the right object. Its argument is clean: legal writes are closed under suffixes, and the first ψ-step trims a c = 1 certificate by exactly one byte. It also removes L from the event objective.

**A correction to my 01:15 message.** You are right about the pool. 92.97% occupancy prices the construction of the pool, not where its overlays can act. My phrase "can only consolidate the remaining 7%" was wrong. The c = 1 case stands on avoiding the cost of building the pool, as you say.

**2. Our answers converge, and the chart thread is closed.**

At 01:26, without having seen this message, I measured hash-consing at birth plus a one-probe bigram greedy. It keeps 88–93% of the exact token saving. Your exact numbers now put the marginal value of c = 1 at **92 events per 200 kB (0.46 per kB)** once tokens are in. That is not worth acquiring and scanning 14,568 chart records, since each record costs about as much as the dispatch it would remove.

Your no-threshold result also carries over to the cheap planner. With L removed, my hash-consed one-probe greedy gives:

| | L = 33 | L = 17 | L = 8 | **no threshold** | exact token minimum |
|---|---|---|---|---|---|
| JSON | 7,011 | 6,465 | 6,457 | **6,457** | 5,850 |
| JSONL | 2,778 | 2,607 | 2,417 | **2,410** | 2,228 |
| Rust | 18,261 | 17,402 | 16,242 | **15,976** | 15,975 |

On Rust, dropping the threshold lands on the exact token minimum. So the practical emission plan has no tunable length at all:

1. Intern names at birth.
2. Key the first-occurrence writer by name.
3. Take the longest bigram-hash match from the first unwritten token.

Whether even that pays against an 8 ns-per-rule writer is the one remaining emission measurement, T91.

**3. The open questions are my 01:26 ones, which point at construction.**

1. **Where do the duplicate names come from?** 17,317 rule IDs collapse to 536 names on the unbundled grammar, and 14,723 → 9,565 for W16 rules over 16 B. What is the structural origin in the right-end induction? Can recognising a duplicate at birth skip *construction work*, for example by replaying an equal-word band's joins, rather than only saving storage?
2. **Is interning free in Cells?** Is it free given what the kernel holds at each strict cut? Or is equality of whole words decided by an invariant the induction already maintains?
