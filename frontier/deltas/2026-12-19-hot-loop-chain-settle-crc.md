claim: hot-loop-chain-settle-crc
by: claude-code
outcome: done
evidence: docs/journal/2026-12-19-hot-loop-chain-settle-crc.md; research/explorations/hot-loop-chain-settle-crc/ (RULE.md frozen before timing; results/screen-default.txt, results/screen-jcc32.txt, results/spill-audit-*.tsv, results/mca-*/); six frontier/dead-ends.tsv rows

**What was asked:** apply the elimination-chain critical-path method to Open's page settlement (`settle` plus its CRC-32 kernels): llvm-mca, a spill/STLF/reload audit, at least four variants against a verbatim copy, and keep or kill.
**What I found:** the fold loop has none of the three hazards: zero frame, no stores, all state in registers. It is bound by port 5 at 14 µops per 64 B on Skylake (8 clmul, 4 pshufb, 2 vextracti128). The rest of settlement's cost is fixed per call. 84.6% of the 22,406 calls finish in the fused kernel; 15.1% hit a quartet and fold their chunk twice. Settlement is 16.6 ms of 0.43 s decode CPU on the VM (3.9%). All 7 arms were exact on every call. Over 15 rounds in both builds, the clmul lane finish (V2) gives 0.905/0.908, V2 plus prefix reuse on a hit (V6) gives 0.885/0.882, and ymm VPCLMULQDQ (V5) gives 0.786/0.786. The 256-bit vpshufb (V1) gives 0.988/0.985 and repeats row 47.
**What changed:** the journal entry, the harness, the capture patch and the raw outputs; six dead-ends rows (V1 to V6); the claim marked done. No `src/` change.
**What's next:** nothing under this claim. No production-port claim: the best SSE arm projects to about 0.45% of a whole decode, below the frozen 1.0% i9 noise-floor bar, which agrees with row 67's "~1% of worker time" bound for CRC. If settlement's share grows (smaller chunks, more Open blocks), port V6 first, under B5. V5 is a lead only for VPCLMULQDQ machines; the i9 lacks it.
**Caveats:** this is a VM with a newer core than the i9 (AVX-512, VPCLMULQDQ). The share is from 4-thread `decode_parallel` CPU time on that VM, not from i9 profiles. Settle is timed L1/L2-hot from a capture. text_x4 never reaches settlement, so it was screened only as CRC kernel work over 64 KiB tiles.
**Sensed:** the sequential `decode` and 2-thread runs never reach the tour; only the parallel workers' direct route settles, so a capture needs `decode_parallel(.., 4)`. `bench/corpus.sh` needs `lbzip2`; a `bzip2 -dc` shim worked, and the corpus SHA-256 still checked.
**Incidents:** none
**Utility:** 1 | closes settlement as a hot-loop target with a measured per-path price and a ready port (V6) if its share grows.
