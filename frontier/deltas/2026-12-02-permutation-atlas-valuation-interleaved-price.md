claim: permutation-atlas-valuation
by: claude-code
outcome: partial
evidence: protocol edb8b9e9 (frozen pre-data); research/permutation-valuation-probes/2026-12-02-opencells-price-interleaved/data/MANIFEST.sha256; frontier/atlas/valuations/2026-12-02-opencells-price-interleaved.md

**What was asked:** the review's correction cell for the production OpenCells price of top_3gram_flat_c32_1lane: alternating instrumented/uninstrumented binaries with persisted order, libbzip2 exactness, full memory boundary.
**What I found:** exactness passes (104,396,034 B, SHA-256 c26fa60a..., equal to bzip2 -dc); order balanced 4/4 per build over 8 rounds x 3 repeats; but all four timing cells are VOID under the frozen 1.25 spread gate. Isolated repeats reached up to 3.8x the 117.6 ms block median at guest load ~1.0, and the pinned vCPU logged 364 steal ticks against 100-107 on idle vCPUs, so hypervisor preemption is the mechanism. No price. Valid untimed memory boundary: online v2 paid footprint 3,136 KiB vs production OpenCells 832 KiB per worker (3.77x).
**What changed:** new probe dir (harness copy + export/mem subcommands, run.py, summarize.py, protocol, data), valuation receipt, claim checkpoint. catalog.json: no price or record; imported audited receipts #2175 (family top3gram-v3-level-bwt-stop + lever level-bwt-bfs-trie) and #2164 (family near-monge-permutation-partitions), each recomputed from raw data.
**What's next:** run the same frozen protocol/driver unchanged on a steal-free timing core; no unaudited atlas receipts remain.
**Caveats:** VOID medians are reported only as context, never as prices; host differs from the source receipt's Haswell VM; RSS counters batch (+/-~256 KiB) and sub-64 KiB allocations may reuse loader heap.
**Sensed:** a cloud guest with load ~1 can still be unquiet; check per-vCPU steal before treating a runtime as quiet for spread-gated timing.
**Incidents:** none
**Utility:** 2 | closes the review's control question as unmeasurable on this host and supplies the full peak_bytes boundary a future record needs.
