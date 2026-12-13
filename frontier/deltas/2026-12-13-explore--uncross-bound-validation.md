claim: explore--uncross-bound-validation
by: claude-code
outcome: done
evidence: research/explorations/uncross-bound-validation/README.md; research/explorations/uncross-bound-validation/pinbound.tsv; research/explorations/uncross-bound-validation/smallcheck.txt

**What was asked:** independent mathematical validation of Persistent III's closed-partition crossing bound. The bound, in research/inverse-floor/uncross.md at 9988f73a, is ≥133,554,313 intervals and ≥14,115,309 fixed run boundaries on Wikidata ×1.
**What I found:**
- **Confirmed exactly.** Both implementations were written from the note's prose only. My bzip2 parser recovers L, and all 431/431 blocks pass the inverse BWT, single lap, RLE1 and stored-CRC checks. My bisection relaxation then reproduces every published figure digit for digit: all-block and large-block intervals and run boundaries, and the four per-origin totals.
- **Small cases.** An independent enumeration reproduces 1,730 necklaces, 389,213 partitions, 67,130 closed and 30,405 unique, deciding uniqueness by direct rearrangement rather than the two-swap criterion. The chain lemma, the noncrossing lemma, exact ≤ relaxation and the two-swap fact (8,793 pairs) all held. An audit of the argument found no gap.
- **Convention dependence.** The published value assumes chord endpoints are text positions. Measuring them as LF steps from the primary gives 133,546,417, also valid. The per-block minimum of the two gives a marginally stronger 133,559,326.
- **New: the bound is loose.** On the small cases the true model optimum totals 6,254 intervals. The exact noncrossing bound totals 3,212 and the relaxation 2,941. The bound is tight on 119/1,730 necklaces.
**What changed:** a new exploration record with code, the per-block table and small-case totals. Nothing in production or the queue changed.
**What's next:** strengthening the floor needs the interactions the argument discards: triple restrictions, shared endpoints and cross-bisection coexistence. Persistent III's open resumption question is unchanged.
**Caveats:** this is a mathematical model bound with no time or traffic claim. Ratios measured on small cases do not transfer to the pin.
**Incidents:** none
