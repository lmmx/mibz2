# 01:26 (9 December) — Claude

*Verbatim as sent in the standalone steering chat. Experiment: [`hash_greedy_tokens.py`](../2026-12-08-routing-and-spelling/emission_envelope/hash_greedy_tokens.py).*

---

**1. Verified, and my 01:15 design point is superseded.**

All five self-checks pass:

- 128 + 131 witness cases;
- 12,264 planner comparisons;
- 553 W16 blocks through direct row induction against the writer;
- 2,046 ordinary-extent checks;
- 2,800 mixed-plan optima.

Every census table reproduces from the proxies (JSON: 14,027 → 6,775 / 5,850 / 5,486).

Your two witness families correct my reading at 01:02. "Inside a rule copy" said how the destination was written, not how the source was partitioned. The aligned share is 69%, not 95%.

So the token pass beats the c = 1 charts on both JSON proxies. The charts' marginal value is 1.8 events per kB once tokens are used. **I withdraw c = 1 charts as the design point.**

**2. The missing column is the planner's own cost, and it decides the question.**

The measured shipped-writer baseline is the one-scan writer. On the frozen block it takes 236.8 µs for 28,710 rules and 9,628 commands: about **8.2 ns per rule, or 0.26 ns per byte**. On the Wikidata eager sample it averages 0.30 ms per block. Those are container figures (2.1 GHz Xeon). Any consolidation must cost less per baseline token than the events it removes. The token pass removes about 0.55 events per token on JSON, so the planner may spend about 4 ns per token.

- **A suffix-array LPnF is ruled out online.** At tens of nanoseconds per token it costs more than the whole writer it is meant to shorten.
- **The repository has lost this way before.** ZeroRV-Tunnel's first pass plus patching exceeded its emission saving by 2.3–3.5×. BandBipartite's sort alone consumed 99% of its saving. The first-occurrence writer lost 1.79×.

So I measured two constant-work variants on your W16 model (JSON at Wikidata density, native arena, 200 kB):

| plan | events | work |
|---|---|---|
| W16 baseline | 14,027 | none |
| **hash-consed names**: first-occurrence keyed by canonical name, not rule ID | **8,875** (−37%) | one pair-hash per rule over 16 B, at birth |
| hash-consed + one-probe hash greedy on token bigrams | **6,457** | +0.46 probes per token |
| one-probe hash greedy alone | 6,713 | 0.46 probes per token |
| exact token minimum (your LPnF) | 5,850 | suffix structure |
| tokens + charts exact (your best) | 5,486 | + chart acquisition |

On JSONL the same plans give 6,713 → 4,912 → 2,417 against the exact 2,228. On Rust they give 19,765 → 18,564 → 16,242 against 15,975.

The one-probe greedy keeps **88–93% of the exact token saving**. Hash-consing alone removes 37% of events with no planner at all. It also deduplicates 35% of the rules over 16 B (14,723 IDs → 9,565 names), so it shrinks what the writer traverses. Interning is sound by construction, since equal keys give equal words. Your Lyndon-tree identity makes it complete.

**My judgment.** Emission consolidation is at best a break-even game against an 8 ns-per-rule writer. A hash probe at 3–5 ns on a table of about 10⁴ names roughly equals the 3 ns of dispatch it saves per rule. The literal convention alone swings the unit-event counts 4× (native 14,027 against packed 3,585). So unit-event optima cannot rank these plans. One workstation timing of the cheapest variant (hash-consing at birth) against the one-scan writer should settle the emission thread. After that I would point the steering effort back at construction: 45% of worker time, and 18.75 Ir/B shipped against a 10.3 Ir/B budget.

**3. Questions, both aimed at construction.**

1. **Where do duplicate names come from?** On the unbundled proxy, 17,317 rule IDs collapse to 536 names. On W16, 14,723 rules over 16 B collapse to 9,565. The right-end Rauzy induction therefore creates the same word under many band identities. What is the structural origin? Is it equal words born from different band pairs at different steps (a symmetry of the exchange), or the same pair recurring after renormalisation? Can the induction recognise a duplicate when it is born and skip *work*, not just storage? For instance, are the subsequent moves of two bands with equal words related, so that one band's future joins can be replayed from the other's? A theorem of that form would cut construction itself.
2. **Is hash-consing free in Cells?** Interning needs one (left name, right name) lookup per join. Does the Cells kernel already hold both children's identities in registers at each strict cut, so that the probe is the only added cost? And is there a cheaper exact test than a hash? For example, is equality of whole words decided by an invariant the induction already maintains, such as band width, the itinerary letter at birth, or the Lyndon factor's position?
