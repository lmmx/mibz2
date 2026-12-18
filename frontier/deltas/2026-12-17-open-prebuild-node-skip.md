claim: decoder-composition--open-prebuild-node-skip
by: antigravity
outcome: done
evidence: research/composition-probes/open-prebuild-node-skip/README.md, research/composition-probes/open-prebuild-node-skip/PROTOCOL.md, research/composition-probes/open-prebuild-node-skip/findings.tsv, research/composition-probes/open-prebuild-node-skip/results/
verdict: stop

**DECISIVE STOP (PAID-COST): Pre-construction excision of gap overlaps ($E_0 = R \cap B$) and pure strips removes 32.7%–37.8% of Open nodes and 16.8%–20.7% of elimination steps on real Wikidata blocks, yet slows both induction and the complete full-buffer `decode_parallel` call.**

Stage 0 census across all 233 Wikidata Open blocks (`c85b6d2c`, 233/233 exact parity) showed $E_0 = R \cap B$ carries 81.58% of retained rows (`21.67M / 26.57M`, 10.34% of `n`) and `447,386` pieces, while the thick core $D \cap I$ is 85.00% of `n` and 72.32% of wired links are `E0 -> E0`. Excising $E_0$ before node creation (R1) removes 32.74% of nodes (`1.80M -> 1.21M`) and 16.76% of steps (`2.67M -> 2.22M`); adding whole `dom_pure`/`img_pure` pre-contraction (R2b) removes 37.84% of nodes and 20.65% of steps.

Five safe-Rust staged arms on `c85b6d2c` (`H` unpruned #3449 paired-gap, `R1`, `R1H`, `R2H`, and gap-only merge rescue `R1G`) passed exact byte verification on all 838,800,784 B of Wikidata ×4 (W=4 and W=1), 18 malformed-input parity checks, and 0 fallbacks across 932 Open blocks (`R1G` also passed `open::` and `placed::` lib tests). On matched 10-round uninstrumented W=4 runs under `/tmp/mibz2-antigravity-1001-heavy.lock`, every pruned arm regressed core-ms vs unchanged Qbase `Q`: `R1G` 1.0215 `[1.0046, 1.0387]` (API 1.0256 `[0.9952, 1.0570]`), `R1` 1.0254 `[1.0032, 1.0482]`, `R1H` 1.0505 `[1.0345, 1.0668]`, `R2H` 1.0747 `[1.0565, 1.0932]`; unpruned `#3449` `H` was neutral (`1.0009 [0.9721, 1.0306]` API, `1.0052` core).

Component attribution (`stage_diag`, W=1, 932 blocks) explains why: excised $E_0$ steps are empty-word `tape.put(0, 0) -> 0` steps costing only ~15–19 ns each, saving −26.1 ms (`R1G`) to −44.8 ms (`R2H`) across `elim + release + seal`, whereas even the gap-only two-pointer merge (`R1G`, Loop 1 removed, $D \cap I$ unsynchronized) adds +43.9 ms to `discover_build` (`95.2 -> 139.1 ms`) from unpredictable gap-overlap branching and interleaved strip loads. VM only; no production `src/` edits, i9 spend, queue, or 0.5.33 release changes.

Next smallest justified experiment: do not pursue coordinate-merge pre-excision of $E_0$ or pure strips; target either the non-`E0` core `FlatSlice` copy/pointer work or skipping link creation on the 72.3% `E0 -> E0` links without expanding Rauzy-Veech induction.

incidents: none
