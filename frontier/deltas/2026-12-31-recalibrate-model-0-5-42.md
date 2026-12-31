claim: recalibrate-model-0-5-42
by: claude-code
outcome: done
evidence: `evidence` branch at 9c132be1, recalibrate-model/run-20261231T132505Z.tar.gz (sha256 d7f3b30861674324aad33cb296d0c9eaf9eb32ca60f84f00d017f104c820b032), run bench-recalibrate-model-i9 at e98a3fbcb8816f1ab25e15450d2c1c039bedeafd; PRs #4209 and #4211

**What was asked:** recalibrate the performance model at 0.5.42 (RELEASING.md §5d), the first routine use of the workflow.

**What I found:** RECORDED, and sampling 0.5.33 AGREES with December's counters, within 1.6 points. On the i9,
`decode_parallel` takes 103.97 ms [103.75, 104.67] on Wikidata x4 at ten threads, against 107.07 ms at 0.5.41;
the other three routes are within 1% of 0.5.41. In `decode_parallel` spelling fell from 399.9 to 337.3 ms of
processor time and following the text rose from 139.2 to 179.7 ms. Nearly all of that rise is the kernel's
(2.8 to 40.9 ms): with the direct spelling of #4187 some of the output's pages are first touched there.

Two held-out files were predicted before they were timed: 9.0% mean error, 20.6% at worst, against 39.7% from
file size alone.

**What changed:** `calibrations/v0.5.42/` holds the calibration and validation, so the page opens on 0.5.42. The
queue row is retired.

**What's next:** every held-out prediction was too fast, `c02` at ten threads by 11% to 21%, as in both runs of
0.5.41. The model lacks a term that a smaller or different file shows.

**Caveats:** the two releases were timed in separate runs, 6.5 hours apart, so the differences between them are not
a paired comparison; the release's own paired runs are. That the moved kernel time is first touches is inferred
from the change, not measured. The 2-point limit tests the large stages only.

**Incidents:** none
