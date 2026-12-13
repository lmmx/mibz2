claim: decoder-composition--neutral-round-kernel-cost
by: claude-code
outcome: done
evidence: research/composition-probes/neutral-round-kernel-cost/ (FREEZE.md, README.md, findings.tsv, data/); master 04e37daf33; corpus SHA-256 82f65ace…29915

**What was asked:** journal T15 (2026-12-08 routing-and-spelling): price one neutral recompression round as a kernel, and decide whether R × (cost per round) beats 1.279 r sequential Rauzy steps on ten workers.
**What I found:** no, by 41.3 times. A band-level kernel, built with itinerary bands, reproduces the Python reference exactly on 330 cases, including a row-level first return every round. On the 233 Wikidata blocks, stretch rounds cost 182 cycles a live band and Σd = 6.96 r; the image order and atom overlay alone cost 55. Break-even needs 4.4 cycles a band-round. An ideal ten-way split of each block still loses 4.1 times, and the T15 form R × (round at d = r) is 291 times.
**What changed:** the new investigation directory; a STOP row in dead-ends.tsv scoped to recompression as an acquisition kernel; a result line under T15 in the journal.
**What's next:** nothing for this question. By-products bear on T14 and T22. The c ≥ 1 rule takes a median of 1,785 rounds on Wikidata, so it is not logarithmic on real data. Stretch rounds take 39–46 with d ≤ d₀ but cost 2.0–2.1 r productions. T22 (conditional-expectation bipartitions) stays open, and the kernel and `check` harness are reusable for it.
**Caveats:** one cloud container, one thread, clock measured in-run (3.83 GHz) and compared in cycles; indicative timings. Itinerary equality is by hash; a collision could only merge bands, and none appeared in the checked cases.
**Incidents:** none
**Utility:** 2 | closes a proposed acquisition route with a large measured margin, and reports T14's answer on real data.
