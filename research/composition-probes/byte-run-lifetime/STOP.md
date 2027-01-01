# STOP • large byte-run output on 0.5.42

**Do not allocate an i9 slot, promote a decoder patch or add a speed
API from this study.** The ordinary single-caller stage mostly writes
literals onto fresh pages. Returning a spent Vec makes repeated calls
cheaper, but changes the ownership requirement. No tested construction
meets the fresh-result goal together with the guards.

[Hour reassessment](REASSESSMENT.md) · [All ratios](results/summary.txt)
· [Pressure tests](results/pressure.txt) · [Reproduction](README.md)

## Decision and scope

* [Attribution](ACCOUNT.md). The original i9 clock assigns 45.595 ms
  CPU to byte-run expansion, 34.914 in the kernel. It records no fault
  count. The separate 9.531 ms CRC is outside this stage. On the VM,
  advance writes move 51,196 minor faults and almost all append system
  CPU into preparation. Returning touched pages avoids that bill.
  Reserve alone leaves it. The release already writes to the result
  without a whole-output initialization or a second assembly pass.
* [Prospective prices](PREDICTIONS.md). Saving 10% of 228.325 ms requires
  22.833 ms. Even deleting all user RLE1 and CRC leaves a 2.62 ms gap
  with kernel time held fixed. First writes are the only component
  here with credible scale on their own. An owned fresh Vec can outlive
  the decoder. Its pages cannot be used again by the next call unless
  ownership has ended and storage is handed back or retained elsewhere.
  Unbounded retention, allocation policy changes and extra workers
  get no credit. This is a decision on the measured routes, not an
  impossibility result for other allocators or the rest of the decoder.
* [Measurements and failures](RESULTS.md). In the first paired trial
  S cuts later x1 elapsed time by 21.9% and 22.1%, four calls including
  the first by 21.1% and 16.2%. Transfer to different windows holds.
  The same comparison against a released reader reusing output is
  inconclusive. Its io::Error wraps decoder errors for a slice, but
  the caller can already see earlier bytes. No measured advantage
  warrants an additional API. Fusion loses its advantage across
  layouts. The speculative variant misses the primary and reader
  gates. Ratio-specific, high-thread and memory guards also fail.
* **Do keep the tests.** Exact final capacity may still double when
  the scalar tail contracts after early expansion. Successful
  worst-case reservation may starve the next scratch allocation.
  These are distinct mechanisms. Peak RSS alone misses both. The
  follow-up allowance passes the 64 MiB case. Adding it to speculative
  R still fails 13/25 limits in D. No speed claim for the repair.
  Stable output reuse is most promising for callers already able to
  consume the previous value, who can budget capacity and accept the
  reader contract. The reader shares the exact-capacity hazard.

## Reproduction and boundary

Evidence commit f39d0d368b86c1d513eebfd67aea983ed85e4696.
Decisions d766932dc and 2435de144 precede the main comparisons.
8ad9b6ae9 registers R. 967115cca and 9ec627521 register the directed
checks. [Integrity](results/integrity.txt) covers the CSV processes.
The S/F library suite passed 409 tests with 7 ignored when pinned
to the quota. The unpinned run failed one CPU-topology assertion.

Both release tags peel to 139e39d32f452fc86df4fcc0b93f2b9b2301da32.
See the [runbook](README.md), patches [S and F](reuse.patch),
[R](R.patch), [tail allowance](tail.patch) and [raw results](results/).
No production edits, new unsafe code, queue changes, short-stream
experiments, C4 changes or pending streaming changes. The high counts
here are oversubscribed fallback tests, with no native direct-path
claim. The archive supplies the only workstation data.

This closes the experiment. Independent review is outstanding and
required before any later i9 proposal. A reviewer should reconstruct
both release tags and clock totals, separate first and later calls,
replay the two directed limits, and insist on new matched timings of
the exact code proposed. Reopen only for a materially different way
to avoid first-write work on ordinary fresh owned outputs, or a
separately motivated ownership contract with a memory argument and
a clear advantage over the released reader. No hardware or integration CI was requested.
