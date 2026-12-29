# Repair 1. Keep the reader's allocation in the reader

Registered after the screen's x1 reader medians of 0.9445 and 0.9452, with
the aligned upper endpoint 1.043 (so X cannot nominate), while the rest of
that screen runs. Keep every result. No new hypothesis about fresh decode.

**Mechanism.** X swaps the consumed reader block with inverse scratch before
it even knows if the next block can use ranks. This pays two buffer exchanges
per accepted block, changes which allocation is used for every fallback and
can grow both allocations on successive expanded blocks. The audit shows all
52 scale-16 text blocks, both runs blocks and 604 distinct blocks fall back.
Instead let Seq::fill use its consumed Vec as the rank front's workspace,
then settle there in place. Retain its initialized length until the scanner
has a block. Do not touch the sequential append function, caller-owned Vec,
read_to_end, threaded code, or the existing dense fallback. A failed attempt
must clear the partial destination before replay. An exhausted buffer stays
exhausted if scanning ends or encounters an I/O error. A CRC error must expose
neither unverified bytes nor an invalid cursor. No change to admission cutoffs.

**Charge and controls.** This has a distinct ownership contract from X.
Expect similar primary time to X, avoiding a second output-sized allocation
on the hot path and the churn on refuses. The prior 0.945 ratio leaves only
0.025 B for all remaining costs above a 3% improvement. Compare against a
separately compiled, unmodified master at the same source pin with identical
read harness. Full reader through EOF, including allocation and release, no
kernel-only decision. Only 64 KiB Read is targeted, no inference to other
APIs. Validate both layouts against independent bytes and error/prefix parity.
Check short reads, errors between valid members, mixed Read/read_to_end,
and the library tests. No unsafe edits.

**Decision.** Block randomization to handle the large VM drift (control read
range 504–883 ms without changing the file). Use CPU 4, which had the lowest
cumulative guest steal at registration. No sample trimming or migration.
One paired unit is a four-call ABBA or BAAB group, alternating order. Each
call runs from a new process with input prepared before the clock, measure
the same call as before. Ratio of sums within a group, median and paired
95% bootstrap over groups. 24 groups Wikidata, 12 text and each secondary,
6 distinct, per build. No warmup selection. Report all cells even on failure.
Record per-process CPU, peak and faults, not just API wall.
Require Wikidata median <=0.97 with upper <1, distinct <=0.97, text <=1.005,
secondaries <=1.015 in both layouts, peak median <=1.05 on Wikidata and
identical bytes and errors. Margins same as PLAN.md. If no gain or a material
regression is established, stop this mechanism. A noisy guard is still a
miss. Only a distinct costed change, never a retry, may advance.

## Diagnostic before the owned build

The old X reader missed onebyte at 1.3247 and 1.2458. Zero rank attempts on its
two expanded blocks. X swaps before it knows this, so the second block can
require another allocation instead of reusing the first. In addition to the
registered comparison, run five single-call processes per layout of the screen
with mode 3 only on onebyte. Compare peak and faults with base and owned from
the main independent measurement. The diagnosis predicts X's excess resident
pages are comparable to the smaller expanded block, and owned returns to base.
Use no new wall verdict and make no input-specific dispatch change.
