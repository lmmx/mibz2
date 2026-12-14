# Freeze: the cost of a neutral round as a kernel (journal T15)

Frozen 2026-12-08 ~18:35Z, before any timing data, at master 04e37daf33.

**Question (T15, docs/journal/2026-12-08-routing-and-spelling/README.md, read with the 18:12Z
correction to T14–T17).** Price one recompression round of the live interval exchange as a compiled
kernel working on bands, not rows: atom overlay of the top and bottom tilings, corner typing,
bipartition, stretch selection (18:12Z §1) or the c ≥ 1 neutral rule (17:24Z), first return with the
itinerary observable attached, coordinate compression and band merging; block rounds by power
productions. Does R × (cost per round), and the measured Σ_t (cost of round t), beat the current
1.279 r sequential Rauzy steps at 7.68 ns (24 cycles) a step?

**Contract.** Itinerary bands exactly as `observable_recompression_check.py` defines them (maximal
intervals of live rows with consecutive images and equal itinerary word), labels = runs of L. The
kernel must reproduce the Python reference's per-round band counts D, rounds R and production count
exactly when both are driven by the same bipartition stream (checked on the 18:12Z table inputs), and
its row-level expansion must equal a row-level first return after every round (checked on all inputs
up to 5,000 rows). Itinerary words are compared by a polynomial hash mod 2^61 − 1 with length; a
collision would show as a mismatch against the row-level reference on the checked inputs, and is
otherwise accepted as a stated risk on Wikidata.

**Data.** corpora/wikidata.bz2 (bench/wikidata.json, SHA-256 82f65ace…), the blocks of at least
65,536 rows (MONODROMY 1's 233), columns L from `mibz2::mtf`. One thread, this cloud container;
indicative, not a workstation receipt.

**Clock.** The 7.68 ns step was calibrated at about 3.15 GHz (24 cycles). This container's clock is
measured in the same run by a dependent-add chain, and every cost is reported in ns and in cycles at
that measured clock. The comparison uses cycles.

**Decision rule.** Per block, baseline B = 1.279 r × 24 cycles. Kernel K = measured cycles of the whole
recompression of that block (all rounds, the policy's bipartition search included), stretch policy,
best of 16 random bipartitions as in the reference; also reported with one bipartition a round. Pooled
over the blocks, the neutral-round route **beats** the sequential steps iff Σ K < Σ B for the stretch
policy with one bipartition a round (the cheapest legitimate selection). Reported beside it, not
deciding: the T15 form R × c_round(d = r) with c_round the measured cycles per live band per round,
and the ten-worker form (932 x4 blocks on 10 workers: both routes are per-block sequential, so the
pooled work decides; a within-block split of a round's O(d) work across workers is noted, not priced).

**Budget.** Four hours of this session's wall time, this container only; no workstation, queue or
spending. A failure is recorded as a scoped verdict on this kernel, not on recompression.
