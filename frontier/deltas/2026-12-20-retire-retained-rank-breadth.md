claim: retained-rank-breadth
by: retained-rank-stack-integration
outcome: dropped
evidence: bench-retained-rank-breadth-i9/20261220T130454Z-ade042e7d380-batch-0000.tar.gz at 7691ca3c2, SHA-256 6582ad8fd54c1539bf7d3877419af00a9447c92adb10d29f06759fb1ee526435, pin ade042e7d38056de536488f0c09174d224df6cfd (#3804, queue #3806)

**Retired without rerun.** `bench-retained-rank-breadth-i9` (PR #3804, pin
`ade042e7d38056de536488f0c09174d224df6cfd`) measured `retained-ranks` on top of
`split-flatq`, which read back STOP in #3800 (Wikidata x4 +1.2%, below the 3%
gate; `runs` -14.6% at 10T and -9.5% at 1T on non-Open blocks; `l2_rqsts.miss`
flat at 0.9996x). Because its baseline includes a STOP change, it cannot ship
as configured.

Attempt `20261220T130454Z-ade042e7d380` (`origin/evidence` `7691ca3c2`,
`batch-0000.tar.gz`, SHA-256
`6582ad8fd54c1539bf7d3877419af00a9447c92adb10d29f06759fb1ee526435`) ended with
`exit 3` (`OVERRAN batch_seconds=900`, `effort_seconds=1720.24`), containing
metadata only and zero timing data.

**Do not rerun `bench-retained-rank-breadth-i9`.** It is dequeued and its
`ready/bench-retained-rank-breadth-i9` tag is retired. It is superseded by
`bench-retained-rank-stack-i9` (PR #3812, merged at
`90c711f875f14a39f96aa0f709f6cbe6b8cb3410`; B5 PASS `6431126795` / `6431254489`,
C6 FIT TO QUEUE `6431146818` / `6431254489`), which tests direct retained-rank
construction on the merged worker stack without FlatQ, carries all 5 breadth
guardrails (`text`, `runs`, `pattern`, `records`, `random` at 10T and 1T) plus
two unmultiplexed Comet Lake `perf stat` groups, and runs single-shot in
~8–10 min (`expect=15m`, comfortably below 900 s).
