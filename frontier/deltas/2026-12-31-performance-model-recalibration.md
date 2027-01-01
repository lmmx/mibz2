claim: performance-model-recalibration
by: claude-code
outcome: done
evidence: `evidence` branch at 36d3fc91, recalibrate-model/run-20261231T065538Z.tar.gz (sha256 73c6f1afe1ee8e540d03a51c60a1de5defdd25bd2b52a5a5cd91b9a44b67f6d8), run bench-recalibrate-model-i9 at 5da18324bdb95eb75494b29df9fb5fa388510fc7; first run at b1239a71, recalibrate-model/run-20261231T050523Z.tar.gz (sha256 0972f4686503d7d73ef4b59a3fc32454c0111636eccd638377df2536e35fc2e9); PRs #4191, #4193, #4194; reviews 6570811278 and 6570868236

**What was asked:** make recalibrating the performance model routine after a release, and do it for 0.5.41.

**What I found:** the released build can be measured without patching it. `perf` samples it, and each address is
turned into a stage. On the i9, Wikidata x4 takes 107.07 ms [106.73, 107.62] in `decode_parallel` at ten threads,
138.07 ms through `BzReader::parallel` and 103.78 ms through `parallel_in_memory`; x1 takes 230.16 ms at one thread.
Spelling is the largest stage of `decode_parallel`, 38.6% of its processor time, and over half of that is the
kernel giving out fresh memory. Sampling 0.5.33 the same way agrees with December's counters within 1.4 points.

Two held-out files were predicted before they were timed: 8.3% mean error, 19.2% at worst, against 39.1% from
file size alone.

**What changed:** `research/cost-map/recalibration/` (planner, ledger, recipe, publisher), the step in
RELEASING.md §5d, `calibrations/v0.5.41/`, and the page, which opens on the newest measured release.
The queue row is retired.

**What's next:** the ten-thread predictions are all too fast, in both runs alike, so a term is missing there.
`plan.py` still prices with its 17 older entries, which stay stale until it is moved to these calibrations.

**Caveats:** the first run was PROVISIONAL and that stands; it is not published. The verdict changed because libc's
time is now credited to its caller and the reference is sampled freeing its output. Read by the first rule, the
second run's samples would differ in `whole` as the first's did (recalibration/README.md gives both readings).
The 2-point limit tests the large stages only. The validation is held out, not an independent replication.

**Incidents:** none
