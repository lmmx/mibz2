claim: decoder-composition--pooltrace-wait-attribution
by: claude-code
outcome: done
evidence: research/composition-probes/pooltrace-wait-attribution/ (README, findings.tsv); evidence-branch bundles oracle-crossing-timeline/run-20261207T090829Z, oracle-crossing-pooltrace/run-20261207T094420Z, oracle-crossing-pool8/run-20261207T095727Z and run-20261207T103622Z

**What was asked:** lead 0, without a workstation slot or a pool intervention: from existing i9 timelines, do delivery waits account for the pool's slower post-Huffman decode, and how many of the 16 ms could removing them buy?
**What I found:** frozen verdict WAIT-ACCOUNTS. Paired block by block with the same block in the stream decoder, a pool block decodes about 1.4% slower per finished block held while it decodes, separately from about 8% per other active decoder (the two are nearly uncorrelated, 0.09). Removing the hold could recover at most 9.6 ms [9.35, 9.91] of the 16 through decode speed (held-out rounds). Post-registration checks keep it: excluding head-of-line blocks, counting at decode start and within-block fixed effects give 9.4 to 12.5 ms. Held count overlaps (0.75) with the delivering thread folding; jointly, held count is 7.7 ms and folding overlap 3.9 ms at nine workers.
**What changed:** a bound on what any never-hold delivery (direct placement, unordered delivery) can buy: about 10 ms, not the whole gap; plus a prediction for the #2819 window sweep, frozen before its receipt, that would falsify the waiting reading.
**What's next:** when #2819 lands, apply the frozen coefficients to its window arms (README, prediction section). If the reading survives, direct placement must earn its final offsets and keep the lending contract to claim any of the ~10 ms; the concurrency term (~8% a decoder) is not reachable by delivery changes.
**Caveats:** observational: common-cause memory-pressure periods could produce both pile-ups and slow decodes. The marks carry no byte counts, so held bytes are proxied (weakly). Not a speedup claim; gap unchanged.
**Incidents:** none
**Utility:** 3 | bounds direct placement's payoff at about 10 of the 16 ms and gives #2819 a falsifiable check.
**Enjoyment:** 4. **Strain:** 2.
