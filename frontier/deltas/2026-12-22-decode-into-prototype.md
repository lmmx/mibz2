claim: whole-output-provisioning
by: claude-code
outcome: partial
evidence: docs/journal/2026-12-22-decode-into-prototype.md; research/whole-output-provisioning/r4/

# A `decode_parallel_into` prototype keeps the output between calls and removes the small-text regression (VM)

- **Prototype, on a branch only:** `decode_parallel_into(data, threads, &mut OutputBuffer)`, with `release()`. It grows without decoding a block twice, on both routes and without `mremap`. `decode_parallel` is unchanged.
- **Small text (VM):** later calls go from 1.27 to 0.90 of v0.5.35 on the direct route, and from 1.13 to 0.94 on the general one. The cause is glibc's mapping threshold, which a kept output never raises.
- **Independent B5 review: objected, fixed.** A 6 KB faulty input made the buffer grow to 5.2 GiB before the error; it now peaks at 63 MiB, as `decode_parallel` does. No memory-unsafety found. The re-review accepted `8b40c17c39`.
- **Safety so far:** Miri, 5,193 fuzz cases on the final code, 550 damaged inputs with exact errors, 28 mutants rejected, address-space and writable-memory limits.
- **i9 (23 December):** later calls 0.845 on Wikidata x4, 0.895 on distinct blocks; the fallback without `mremap` SLOWER (first call at 4 threads 3.18). Read back in docs/journal/2026-12-23-decode-into-readback.md.
- **The fallback, fixed since (VM only):** that first call is 1.009 [0.975, 1.044]; not yet reviewed or run on the i9.

- **Physical-memory limits (23 December, VM):** 480 runs in a cgroup end as v0.5.35's do or are killed by it; a kept buffer needs 20 to 45 MiB more for files of different sizes. docs/journal/2026-12-23-decode-into-acceptance.md.

Next: independent B5 review of the fix, then `bench-decode-into-r5-i9`, then the owner's decision on merging and the version. Repeat calls only; no claim about fresh-buffer throughput.

incidents: none
