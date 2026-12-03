claim: packed-word16-production-port
by: claude-code
outcome: partial
evidence: this PR's exact head and its CI paired bench against the merge base

# Port PackedWord16 into the shipped open kernel

The shipped `OpenCells` dictionary kept a 16-byte inline entry per code and a
parallel `lens` byte array, so each emitted word read two arrays at a random
code. The entry's last byte now holds the length (1..=15, or `LONG`); `lens`
is removed and exact 16-byte words take the existing spelled path. This is the
production-separable mechanism of #2396, whose repaired composition read
TRANSFERS on the physical i9 (#2435). Dense anchors and the whole-input
overlapping pool (#2391/#2422) do not map onto the streaming decoder in a
minimal change; their architecture question stays with #2428.

Both constructors (shipped and the feature-gated A6b redesign), the forward
and two-ended emitters, the four-lane walk, the `ideal-construction` record
and the tests change together. No unsafe code; public API unchanged.

Validation: full `cargo test --release` (223 lib tests and every integration
target) passes, including the arrow audit (now also asserting zero padding
and the `SHORT` bound), emit-versus-reference and the B5 tests; the A6b
redesign's open tests pass; clippy `-D warnings` on all targets and with
`a6b-endpoint-redesign,ideal-construction`; fmt. The head-built
`examples/windows` reproduced the 12-window Wikidata corpus (SHA-256
checked): 431 blocks identical in libbzip2, lbzip2 and every mibz2 route,
open forced included.

A local 4-vCPU VM A/B (9 rounds, indicative only, not evidence): the forced
open route on Wikidata at 1T measured 0.856 [0.735, 0.997] of base's default
against base's own forced open at 0.963 [0.839, 1.106]; at 4T 0.824 against
0.842. Default arms and text are neutral within wide intervals. Same bytes in
every cell.

The frozen stop test is PERFORMANCE-POLICY section 2 on this PR's CI paired
bench, applied unchanged. Next: read that bench; merge under the rule, or
record a scoped STOP with its cells.

Utility: 3 — a physically validated mechanism moved to production, safely.
