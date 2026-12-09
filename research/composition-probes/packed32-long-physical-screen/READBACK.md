# PackedWord32 and inline LONG physical readback: VOID

The one frozen screen finished **VOID**. The identical `packed-b / packed-a`
control ratio at `onebyte/8` is **1.276230**, outside the registered [0.97,1.03]
validity band. Its 95% interval is [0.868948,1.874407]. The whole-attempt validity
failure precedes candidate scoring: **both long16 and packed32 remain unvalidated
on the physical target**, with no adoption gain or regression established.

## Exact attempt and verification

| Item | Verified evidence |
|---|---|
| Ready pin | `1a3196ee3c5019f46bbd77bc61e0f8daea785802` |
| Receipt attempt | `bench-packed32-long-transfer/20261203T124037Z-1a3196ee3c50` |
| Evidence commit | `e0bd104117479668ec0b5b9a8650a69994c1c979` |
| Bundle | `packed32-long-transfer/20261203T124042Z.tar.gz` |
| Bundle bytes | 66,504,468 |
| SHA-256 | `92fba938130bf05ee000892d5e9949e0d536138d8123c553bd7d0b7ce097dc39` |
| Start / end | 12:40:37 / 12:55:16 UTC, 3 December 2026 |
| Host | i9-10900K, 10 physical cores, all 20 CPUs allowed, explicit unlimited quota |
| Toolchain / profile | Rust 1.99.1; exact-pin standalone release profile matches root fat LTO |

The bundle digest and immutable sidecar agree. All ten dependency object pins,
six recorded source hashes and the registration hash independently match the ready
commit. All seven archived compressed inputs and their decoded SHA-256/lengths
independently verify, including all 838,800,784 Wikidata bytes. Every one of the
120 full-output parity receipts matches those references. The complete 20-cell,
six-arm, nine-round grid contains 1,080 unique timed rows and passes the frozen
row/repetition/worker checks before reaching the A/A rejection.

The exact-pin `physical.py --score` exits 1 with `the attempt recorded VOID;
preserve its disposition`. Calling its unchanged `analyse(rows)` on every raw row
independently reproduces `A/A geometric mean ratio differs by more than 3%`.
The frozen scorer, registration, raw rows and historical #2434 obstructions are
unchanged. No candidate panel was scored with the validity guard disabled.

## Validity and resources

Only `onebyte/8` leaves the frozen A/A band; all 20 A/A ratios and intervals are
preserved in `physical-readback-verification.json`. In that cell the identical
controls have median per-decode elapsed times 4.305 ms and 5.935 ms. The registered
geometric-mean ratio is 1.276230; medians are descriptive and do not replace it.
The large interval is uncertainty, not a supported candidate speedup or loss.

The corrected total-thread ledger is confirmed. At budgets 1/4/8/10/12, all six
arms report totals 1/4/8/10/12 in every applicable cell, accounting for shipped
feeder/scanner/consumer and research scanner/consumer. Every timed row stays
within its bound. The archived explicit quota is unlimited; unavailable telemetry
is not imputed to zero. Input loading precedes timing; decoder construction, scan/decode/CRC, ordered
output and teardown remain under the registered paid contract.

All primary wall, secondary wall and RSS measurements remain in the immutable
bundle. Because the entire attempt is invalid, neither primary no-loss nor
secondary/RSS trade-off acceptance can be inferred. The readback does not promote
apparently favourable raw subsets or relax the A/A threshold.

## Disposition and shortest future decision

Defer both production candidates for lack of valid target transfer evidence.
This is a validity obstruction, not evidence that either mechanism is intrinsically
slower. No unchanged rerun, selective rejection, sample extension or extra physical
attempt is authorised by this readback. The consumed queue row is retired and the
one-attempt run is done. Its exact ready tag remains historical because the existing
workflow has no guarded expected-pin retire operation; broad clear is not used.

Keep the separate PackedWord16 production-port STOP (#2457/#2458): its representation
alone showed no primary CI gain, and is not to be re-ported as though untested.
Inline LONG's next distinct minimal landing point, if later justified by valid
new evidence, is the existing long-word copy in `src/open/lanes.rs::run` (and its
fallback emitters), without requiring the failed representation-only change.
The research whole-input pool and dense-anchor architecture remain with the
preserved #2428 crossover handoff. Neither research CPU gains nor this invalid
full-pipeline screen substitutes for a paid current-source production comparison,
ordinary correctness/safety/adoption gates, calibration or release validation.
