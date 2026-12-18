claim: whole-output-timing-fidelity
by: claude-code
outcome: done
evidence: examples/ab.rs (this PR); docs/notebook/2026-12-14-whole-output-timing-fidelity.md; research/whole-output-timing-fidelity/local-sweep.jsonl; recorded bundle 2027a69e (bench/release-decode-parallel/2026-12-14-…-0.5.26/cells.json)

**What changed:** `ab`'s whole-output arms (`mibz2-whole`, `mibz2-whole-append`, `mibz2-oneshot`) now record `read_s`, `api_s` and `verify_s`, and the streaming arms `last_byte_s`, inside the unchanged `wall` region and on the same clock. `wall`, `cpu`, `hash` and every scorer keep their meaning; no recorded verdict is reinterpreted.

**What it shows (local, indicative):** the serial hash of a 210 MB output costs ~37 ms (~5.7 GB/s) at every thread count, 4% of whole-output `wall` at 1T and 10% at 4T on a 4-vCPU cloud Xeon. Streaming teardown after the last byte is ~1 ms. On the i9, where the whole-output `wall` is 86 ms, the same DRAM-bound re-read is estimated at ~20–25% of `wall`: API return throughput ~3.0–3.2 GB/s against the 2.4 GB/s quoted. Estimate only.

**For the campaign:** state the boundary with every throughput figure: API return (`read_s + api_s`) or consumed (`wall`). Comparisons of whole-output and streaming architectures use one boundary for both. The next i9 run that uses `ab` reports the split directly; no new workstation recipe was registered. History can show the split once a bundle carries it (the History strand's paths, not this claim's).
