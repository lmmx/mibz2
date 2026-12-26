# How much paid recovery reaches a published Program?

26 December. This checks the attribution of **S**, including the
cost when a completed rank writer does not lead to a Program.
It does not reopen the [difficult-block stop](../difficult-block-fallback/README.md),
change admission, rescue an unsuccessful capture or build a fourth
candidate. Searches included `ProgramCaptured`, `capture refused`,
`wasted construction`, `rank fallback`, `throwaway`, `rank refusal`
and `front repeated`. The older evidence says 12 refused captures
in 9,849 full blocks across a dump and none on the benchmark.
The first 60 MiB of that dump had a different pattern.

[Original counts](S-COUNTS.md) are known. At ×4 928 of 932 full
blocks pay for sparse recovery. On the [new stress set](DENSITY-RULE.md)
100 blocks pay but only 40 eventually yield a Program. A later
Program could come from the ordinary branch after a rank refusal.
Counting only the output representation misses that possibility.

* Use the same sequential [block harness](blocks.rs) and instrument
  its safe Rust paths on fresh temporary sources. Record, in order,
  the call to the rank front, a populated rank table, rank plan
  attempts, rank wiring, and the result of capture. Count entries
  to the ordinary front, its successful output and its own plan
  and capture. Distinguish entry checks, length refusal, length
  result or code bound and record refusal without moving any of them.
  Keep the rank writer's checks, the exact bytes, every block and
  all of the original stable columns unchanged. Keep these logs
  separate from any timing or instruction counts. Cover the same
  four arms/layouts at the original pin.
* Inputs are ×1, ×4, distinct, held 256, six original controls
  and all 240 new members. Compare each stdout to the existing
  audited output from the matching executable without these marks.
  Require the same ordered marks across arms and layouts. No
  synthetic frequency extrapolated to production. Report actual
  symbols, links and bands on any discarded wiring. A mismatch
  invalidates dependent results and must be investigated.
* Predict 232 and 928 successful rank captures with zero discarded
  wiring on ×1 and ×4, the remaining full blocks taking ordinary
  capture. On distinct and the held subset expect at most 12
  discarded wirings each. On the controls expect none. On the
  constructed members expect all 40 final Programs on the first
  route, 60 unsuccessful captures followed by an ordinary front
  and a second capture attempt in at least 50 cases. Predict
  at least 30 of the failures occur at the length edit. Expect
  zero cases anywhere with successful ordinary capture after an
  unsuccessful **wired** rank attempt. For a failed prediction,
  retain the complete distribution, including sibling outcomes.
* A symbol fed through two entry points does not prove two full
  passes. A refused front may not have consumed the whole stream.
  Charge repeated full front work only when wiring completed,
  the ordinary call returned successfully and both feed the same
  compact block. Include a separate count of untouched and
  declined paths. Successful capture on all wired ×4 blocks
  closes this as a source of additional ×4 wall savings.
