claim: explore--decoded-heights-peripheral-class
by: claude-code
outcome: done
evidence: docs/journal/2026-12-08-routing-and-spelling/results/T8/ and research/explorations/decoded-heights-peripheral-class/ (results/T8/out/t8.jsonl.gz sha256 of uncompressed 2be87122c3b0020bab939238646a959fe5d8adfc6bd55547c1caa2d348364e17); bundle peripheral.cpp reproduced peripheral.csv exactly at 04e37daf33; bench-data windows w00-w11 matched manifest digests

**What was asked:** journal 2026-12-08 task T8: decoded heights Pᵀe against Pᵀ𝟙, ∂(e − λ𝟙) and the peripheral class of that change of tower heights ("Rel" withdrawn) per block; is the 103-block obstruction class correlated with byte-10 counts or long-run structure?
**What I found:** ∂ of any letter column is [J_end] − [J_start] of its F bucket, and off byte 10 every count letter is pure, so ∂w = Σ over adjacent occurring letters of (w_a − w_b)[J_ab]: the obstruction is where count-letter bucket joins fall among endpoint cycles. A size-proportional null for those joins predicts 101.1 obstructed blocks against 103. Byte 10 is causal in 1 of 103; its raw association (23/37 vs 80/196, p = 0.019) is confounded by count-letter diversity and absent within strata. Bulk long-run statistics barely separate the classes; Rauzy height deviations grow alike in both.
**What changed:** new exploration record with tool (includes the bundle's peripheral.cpp unmodified), per-block JSON lines and findings.tsv.
**What's next:** none required. Optional: a per-class goodness-of-fit for join placement, and ∂ invariance along the induction through tie re-identification.
**Caveats:** development-host CPU only; the null matches in aggregate, not tested per class; deviations measured from the mean drift μ, not each block's λ.
**Incidents:** none
