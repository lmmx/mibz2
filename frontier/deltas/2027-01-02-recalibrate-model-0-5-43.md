claim: recalibrate-model-0-5-43
by: claude-code
outcome: done
evidence: `evidence` branch at 4476063c, recalibrate-model/run-20270102T063438Z.tar.gz (sha256 bbeba0178471574de968f7db8cfbd122ab5638225bb5115ca99d6d9876feb00e), run bench-recalibrate-model-i9 at 21fc0c74f40e119c08e68b84c8ba30e001a1aa75; PRs #4277 and #4278

**What was asked:** recalibrate the performance model at 0.5.43 (RELEASING.md §5d).

**What I found:** RECORDED, and sampling 0.5.33 AGREES with December's counters. All four routes take the time they
took at 0.5.42, within 1%: `decode` 229.6 ms at one thread on Wikidata, and at ten threads on Wikidata x4
`decode_parallel` 103.9 ms, `BzReader::parallel` 138.1 ms and `BzReader::parallel_in_memory` 103.5 ms. That is
what the release predicts. Its gain is in `parallel_in_memory` at 2 to 4 threads, which this run does not time.

Two held-out files were predicted before they were timed: 9.1% mean error, 20.9% at worst, against 39.7% from file
size alone. Seven of the eight predictions were too fast, for a signed bias of -9.0%. The eighth, `c05` at one
thread, was right to 0.1%.

**What changed:** `calibrations/v0.5.43/` holds the calibration and validation, so the page opens on 0.5.43. The
queue row is retired.

**What's next:** the bias is the one already traced: stage costs measured on one input do not carry to another at
ten threads (bench-service-cost-i9), and most of the extra processor time comes from other cores decoding
(bench-busy-neighbours-i9). The planner (`research/cost-map/release_account.py`) still holds 0.5.42's prices and
refuses 0.5.43's source. Moving it needs its own review and a new pin.

**Caveats:** 0.5.42 and 0.5.43 were timed in separate runs, so the differences are not a paired comparison; the
release's own paired runs are. The 2-point limit tests the large stages only.

**Incidents:** none
