# Packed-word elapsed adapter: bounded implementation

Claim: `decoder-composition--packed-word-wall-adapter`.

Freeze before implementation and any timing: expose the exact #2396
`P1_full_k8_s32_w8` versus `C2_co12_s16_s8` pair through the existing
#2408 elapsed-driver CLI/TSV contract. This owns only this research directory;
it neither changes the held screen, registers workstation spending, nor queues a run.
The previous `packed-word-transfer-review` establishes 24 complete-output checks
and the #2404 allocation prerequisite. Reuse its code pin: root master
`c70915b1bb9dd27d294d0d3f9f11f757908f8f00` includes that repair.

Budget: at most 90 minutes of adapter implementation, correctness checks and exact
handoff; no VM performance comparisons or new statistics. Add only safe Rust.
Use `decode_seq_sink` at 1T and `decode_parallel_sink(..., SafeF4)` above 1T,
appending every output chunk into the same reused vector for all arms. This matches
#2408's output contract, rather than the earlier review proposal's allocating
`decode_parallel_vec`. The difference is explicit and prospective: scanner,
worker construction, decode, scratch destruction, ordered output delivery and
copying are inside `Instant`; file I/O, initial output capacity, digest verification
and final reusable-output destruction are outside. Both P1/C2 share this contract;
shipped `BzReader` uses the same output vector for context only.

Require pre-timing complete SHA-256 and length parity for every arm; a failed
oracle emits no RUN rows. Freeze accepted arms to ship/P1/C2. Unknown flags,
duplicate flags/arms, empty arm sets, unsupported thread counts, malformed digests,
overflowing capacity and malformed streams must fail closed. Rotation and output
rows match the existing driver. `--rounds 0` runs parity only; bounded smoke timings
check mechanics and never establish physical transfer.

Validation: cargo fmt/check, clippy with warnings denied, and an executable CLI
check at 1/4/8/12 threads over mixed block levels, text-like output and dense RLE.
Check wrong digest, truncation, unknown arm and argument rejection. Archive checks
and hashes. Stop on a parity/safety failure; no production adoption claim.

Next ordinary run owner: import the adapter under the existing C5 recipe or freeze
a separate short follow-up if #2408's budget is full. Use the previous review's
physical primary/guard grid, include the affected 8/10T knee, and register exact
source/input digests, rounds, validity and elapsed decision before data. Any
supported primary wall loss vetoes a port; missing/invalid primary cells are
inconclusive. No #2398 arm is included. Ready signalling and queueing remain with
their legitimate holder. Physical wall-time evidence stays UNKNOWN until the
exact returned bundle is read; this executable is only the missing implementation.
