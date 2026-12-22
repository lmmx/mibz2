claim: whole-output-provisioning
by: claude-code
outcome: partial
evidence: docs/journal/2026-12-22-decode-into-prototype.md; research/whole-output-provisioning/r4/

# A `decode_parallel_into` prototype keeps the output between calls and removes the small-text regression (VM)

- **Prototype, on a branch only:** `decode_parallel_into(data, threads, &mut OutputBuffer)`, with `release()`. It grows without decoding a block twice, on both routes and without `mremap`. `decode_parallel` is unchanged.
- **Small text (VM):** later calls go from 1.27 to 0.90 of v0.5.35 on the direct route, and from 1.13 to 0.94 on the general one. The cause is glibc's mapping threshold, which a kept output never raises.
- **Safety so far:** Miri, 4,430 fuzz cases, 550 damaged inputs with exact errors, 19 mutants rejected, address-space and writable-memory limits. B5 review is next.
- **i9:** `bench-decode-into-i9` is registered, not run.

Next: independent B5 and design review of the exact head, then the i9 run, then the owner's decision on the API. Repeat calls only; no claim about fresh-buffer throughput.

incidents: none
