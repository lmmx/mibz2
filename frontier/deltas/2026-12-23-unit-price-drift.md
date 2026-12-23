claim: decoder-composition--unit-price-drift
by: claude-code
outcome: partial
evidence: research/composition-probes/unit-price-drift/ (PREDICTIONS.md committed before the forced-route run, the held-out run and the confirmation); base 0164e72d; recipe pin e5ddc83c82d6821a1822d022c2fd27e3e0d0f773

**What was asked:** at one worker, which 0.5.35 stages cost more per counted unit on distinct Wikidata than the x1 prices say, why, and can that cost be removed.
**What I found:** the stage prices transfer (no stage dearer per unit than on x1, two runs). The admission rule did not. On chunk c00, 19 of 361 full blocks narrowly miss Open's 0.27 n cap and take 12.3% of the time in Segmented; Open decodes them in 0.45 of it. The scan that refuses them takes another 2.7%. Rows per run record, not m/n, separates blocks Open wins from blocks it loses.
**What changed:** src/open.rs: a second bound, min(0.31 n, 2 x records), and a vectorised count in place of the pre-scan; tests. Safe code only.
**What's next:** queue bench-admission-rows-i9 when bench/workstation-queue.txt is free, then decide the PR on its result.
**Caveats:** VM only. H1 untested (no held-out JSON block is refused), H2 missed by one block at 1.101 against 1.10, confirmation C missed its 1.01 guards at one worker where identical binaries differ by up to 8%. x4 is expected unchanged.
**Incidents:** none
**Utility:** 2 | a rule fitted on the benchmark costs 3 to 10% on harder real data and is cheap to correct; no gain on the 10 GB/s cell
