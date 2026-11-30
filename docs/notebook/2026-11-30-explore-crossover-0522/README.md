# Explore: v0.5.22 against v0.5.21 across the two i9 crossover bundles

Cross-run, not paired: two separate `bench-crossover` runs on the i9-10900K, Wikidata (x1, 209.7 MB out), 10 rounds a cell, four arms (shipped `mibz2`, forced `workers-w`, `team2`, `team3`).

- base: `origin/evidence` ffc90f42, `crossover/run-20261130T002501Z.tar.gz`, sha256 `28f56408f0fb2666ba5ddfa83714bc8edad2ebbc698d2e17a64a33ff616d42af` (sidecar agrees), commit a9616449 (v0.5.21)
- head: `origin/evidence` c628a785, `crossover/run-20261130T054722Z.tar.gz`, sha256 `d8d604ef142b3cd4832fad7ba4b31c110a94cf2fc2046d59851214458abc245c` (sidecar agrees), commit 88178376 (v0.5.22)

`compare.py base/runs.jsonl head/runs.jsonl` gives `table.txt`: ratio head/base of median wall and CPU, with 95% bootstrap intervals on the medians (4000 resamples, seed 1). The two runs are independent, so these intervals are wider than a paired design's and describe between-run drift as well as the change. W is the count of `mibz2-N` worker threads observed.

## Readings

1. **Wikidata is null on the i9 at every shipped cell.** CPU ratios lie in 0.997-1.018 and every interval spans 1 (pinned 8T 0.997 [0.993, 1.000]; 10T 0.999 [0.991, 1.005]). This agrees with CI's "Wikidata neutral" for the raw-AVX2 RLE1 kernel and with the release preflight's 8T/10T 1.000. Wikidata's blocks have few RLE1 runs, so the stage's -45% is small in absolute terms there.
2. **The odd-count cliffs persist at 0.5.22, unchanged.** Shipped 5T 0.1130 s / 102 MB and 7T 0.1015 s / 126 MB, against 6T 0.0776 s / 40 MB. Both odd cells run W = t untrimmed. `pinned-trim-cliffs-rescue` (held) owns this.
3. **The rescue's 7T and 9T bars, priced on this bundle's own cells (derived, not measured; x1, not the bars' x4).** Six workers on 8 CPUs take 0.0646 s. Six on 7 CPUs should cost about 5% more (synthesis 37), roughly 0.068 s, or about 0.67x of shipped 7T, against a 0.75x bar. Its RSS should be about 41/126 = 0.33x, against 0.45x. Seven workers on 10 CPUs take 0.0582 s, against shipped 9T's 0.0580 s, so a 7-worker 9T predicts about 1.00x wall, against a 1.02x bar, and 45/51 = 0.88x RSS, against 0.92x. Both are consistent with #1282's measured 7T 0.670x. The 9T RSS margin is thin.
4. **`team2` spends CPU without bound under SMT.** It takes 4.60 s CPU for 0.279 s wall at 20T (9.9x shipped CPU), and 1.78 s at 12T. Both releases show it. It is a research arm already STOPped (`src/coop.rs` rows in `dead-ends.tsv`), so it is recorded and not pursued.
