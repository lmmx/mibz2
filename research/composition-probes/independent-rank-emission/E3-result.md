# Raw batches stop at generated code and direct service

1f392d296 forecast, 06ad19bec measurement. Both arms in one binary
per layout with the same feature flags and the same release emitter.
All 232 wiki and 136 h06 blocks checked on all rounds. One wiki block
is 16-bit and ran the original kernel. Same anchors, page chains, tails,
counts, exact bytes versus both the release and independent single-chain
walk, and CRC in all cases. This was an isolated replay. No claim of
malformed-input or fresh-call coverage for this rejected kernel.

| Input | Chase D / J | Entire direct stage D / J |
|---|---:|---:|
| wiki | 2.035 / 1.725 | 1.389 / 1.306 |
| h06 | 1.918 / 2.159 | 1.497 / 1.526 |

See [intervals](evidence/E3-score.txt) and [inner loops](evidence/E3-hot.txt).
The dependent loop shrank from 62 to 38 instructions for 12 lanes, with
no per-lane bounds check. The compiler did **not** vectorize extraction.
The new functions have 36 scalar shifts, including a fully unrolled
32-code conversion that spills temporaries to the stack. They issue no
packed right shifts or packed narrowing. The raw loop header moves with
layout (modulo 64 is 0 or 48 D, 16 J). This is not an isolated causal
price of alignment. Even the aligned D 17-bit loop serves a losing
aggregate. All timings include the unfavourable flush. A separate
implementation would have to eliminate the shared code buffer in that
flush before a new test is meaningful.
