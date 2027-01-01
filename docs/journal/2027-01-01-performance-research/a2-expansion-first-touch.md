# A2 — Single-worker output expansion and first touch

**1 January 2027 · Inquiry, no measured outcome yet.**

In the [0.5.42 single-worker release-stage account](https://lmmx.github.io/mibz2/benchmarks/performance-model/), Wikidata ×1 takes 228.33 ms. Expanding byte runs costs 45.59 ms CPU (19.97%), with 34.91 ms attributed to kernel time. Neither the stage label nor kernel time identifies its cause. Candidate explanations include allocation and first-touch faults, initialization, expansion and output copying. Establish the actual boundary and distinguish these with measured event counts and controlled changes.

Focus on ordinary large inputs at 1–4 workers, not a benchmark-specific shortcut for one-byte or runs. Price safe changes to storage lifetime, output construction or duplicate writes before implementing, preserving owned output, exact error semantics, memory bounds, C4 and streaming source. Target a credible ≥10% gain on the affected route, checked against varied expansion ratios and high-thread/constrained-memory controls. Do not hide a slowdown by attributing it to unrelated setup.

## Evidence and stopping rule

Start from the exact published release, pin the source and build configuration, and keep each investigation on its own branch. Record what was counted, what was measured, what is forecast, and what remains unknown. Freeze the forecast before a candidate or held-out timing trial. Use matched default and JCC32 layouts where appropriate, complete output/error parity and memory guards. Preserve negative results and existing frozen verdicts. Assess the best remaining mechanism after roughly 60 minutes; stop by 90 minutes if no material, falsifiable gain remains. Research that needs a physical measurement can finish with a dry-tested recipe and precise handoff instead of waiting for the machine.

A VM screen is not an i9 qualification. A model improvement is not a decoder speedup. A reviewed candidate must pass the normal independent review, registration, workstation and release process before adoption. Account for the shared workstation and do not disturb an active run; do not use a new research line to block a release already qualified. Ordinary engineering steps need no additional owner sign-off, but correctness and evidence integrity are non-waivable. Assess performance trade-offs proportionately and keep the originally scored verdict.

## Original investigation brief

Start from exact published mibz2 0.5.42. In its i9 single-worker stage account, byte-run expansion consumes 45.6 ms CPU (~20% of the total), including 34.9 ms attributed to kernel execution. Establish why: distinguish allocation/first-touch faults, actual run expansion, output copying and checksum work. Focus on ordinary large inputs, not the existing short-stream latency investigation.

Measure the affected operations and their costs, then prospectively price alternative output construction and storage-lifetime arrangements. Seek a general mechanism removing duplicate writes or unnecessary initialization while retaining safe Rust, exact output and error semantics, and bounded memory. Do not assume kernel time is all page faults. Preserve C4 and the pending streaming candidate. Screen 1–4 workers on matched layouts and varied expansion ratios, with high-thread and constrained-memory guards.

Target a credible ≥10% improvement in the affected single-worker route. Reassess after 60 minutes; stop by 90 if no material route remains. Push reproducible evidence, frozen predictions, exact code and a separate handoff or STOP; independent review before any i9 slot.
