claim: low-thread-worker-only-i9-queue
by: claude-code
outcome: done
evidence: origin/evidence 416fcbff79914a95768652133973922def4a2a99 (bench-low-thread-worker-only-i9/20261224T164423Z-79c7d5587375-batch-0003, sha256 fde7efb9d9376503d61b4272946842d6368420c5119f46ff3b4873409127741f) at 79c7d5587375e935f5a33a41297c9b1825e9d239, exit 0

# BzReader::parallel at 2 and 3 threads: 33% to 48% less time on Wikidata, PASS

`bench-low-thread-worker-only-i9`, PR #4028: candidate `1cbaeb38` against master `37155579` (the 0.5.36 decoder), i9-10900K, 24 paired rounds of 14 cells. All four batch digests match. `score.py` at the pin, rerun offline, verifies the final bundle, grid, registration and roles and returns **`PASS`**. Every cell is readable.

Ratios are candidate over base, geometric mean with 95% interval.

| input | threads | wall | CPU | peak memory (medians) | median wall, ms |
|---|---|---|---|---|---|
| Wikidata x1 | 2 | 0.582 [0.559, 0.605] | 0.633 | 0.543 | 165.4 to 96.4 |
| Wikidata x1 | 3 | 0.525 [0.503, 0.548] | 0.570 | 0.444 | 126.2 to 67.5 |
| Wikidata x4 | 2 | 0.584 [0.574, 0.594] | 0.636 | 0.613 | 640.4 to 370.5 |
| Wikidata x4 | 3 | 0.560 [0.553, 0.566] | 0.610 | 0.504 | 458.0 to 254.5 |
| 1,200 distinct blocks | 2 | 0.670 [0.655, 0.687] | 0.719 | 0.815 | 862.9 to 586.1 |
| 1,200 distinct blocks | 3 | 0.606 [0.595, 0.618] | 0.652 | 0.789 | 664.1 to 407.4 |
| text | 2 | 1.015 [1.001, 1.030] | 1.010 | 1.000 | 16.4 to 16.7 |
| text | 3 | 1.007 [0.991, 1.024] | 1.015 | 1.000 | 15.7 to 15.9 |

`runs`, `records` and `random` are level at both thread counts: every wall interval contains 1, and memory is unchanged.

**The one loss.** Text at 2 threads is 1.5% slower beyond noise, about 0.3 ms on a 16 ms call. PERFORMANCE-POLICY section 2 rule 2 accepts it: no Wikidata cell loses, and the conservative Wikidata x1 gain at 3 threads (45.2%) is about 30 times the loss.

**What decided it.** Wikidata x1 alone supplies the `PASS`. The gains on x4 and distinct blocks are reported and counted for nothing, as registered.

**Not covered.** The default `BzReader::parallel` plan only; explicit plans and windows keep their kernels. Release scaling's one-thread cell runs `BzReader::new`, which this does not reach. #3994 and #3923 are measured separately and nothing here includes or predicts their gain on top.

**What's next.** Merge #4028 under the registration's carry rule: `src/`, `Cargo.toml` and `Cargo.lock` unchanged from the measured candidate, the full checks green at the merge head, and the paired CI bench inside the same policy on all seven corpora.

incidents: none
