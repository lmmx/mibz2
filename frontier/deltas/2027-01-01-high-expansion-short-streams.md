claim: high-expansion-short-streams
by: claude-code
outcome: partial
evidence: research/composition-probes/high-expansion-i9/README.md; research/composition-probes/high-expansion-short-streams/

The branch research/high-expansion-short-streams (79728a336b) survives review and is the candidate of
bench-high-expansion-i9. It has no i9 result yet.

A block that expands to more than twice its inverted size, and to at least 256 KiB, has its CRC
computed from its runs before any byte is delivered, and is then expanded into the caller's buffer.
`decode_parallel` at one worker calls `decode`.

- **Same output.** 13,629 comparisons with 0.5.42, 11,506 of them ending in an error, gave no difference.
- **Miri gap closed.** The branch did not run its new paths under Miri. Two tests now do, with and without
  AVX2 and PCLMULQDQ. The workflow's `miri_` filter picks them up.
- **VM timings disagree on small text.** `decode_parallel` at one worker on one small block was 0.747 on the
  branch and 1.072 [1.017, 1.131] in review. It is a guard in the i9 run.

The branch's own summary is kept as pushed, in `DELTA-as-pushed.md` beside its evidence.
