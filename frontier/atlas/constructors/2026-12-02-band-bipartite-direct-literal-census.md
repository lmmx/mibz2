# Direct literal labels lose the sampled-census development screen

Claim: `permutation-constructor-golf`. **Scoped STOP for v10's paid u16 destination-label map.** Exactness passes, but the development census is 17–18% slower and single-lane C+E is 3.9–4.7% slower on both builds. The frozen development stop applies; no held-out invocation was run, and no held-out verdict or new constructor record is claimed. The v9 and earlier frozen verdicts stand.

## Contract and reproducibility

Registration: `359e4ee2687e48939d8561a9e7d546f890dfc4f1`, `research/permutation-constructor-probes/band-bipartite-f1a/protocol-v10.md`. Implementation and measured source: `99882be18064830cb2747a7b5b8cb752984adbb7`. The exact baseline is the v9 algorithm in that same binary, sharing a const-generic implementation; its source-level work is unchanged, while compiled layout need not be identical to earlier v9 binaries. This is a new local comparison, not a revision of historical prices.

For LitOnly, v10 fills a reusable u16 table indexed by original destination row with the literal code or sentinel 256. Every sampled row then reads that table instead of searching the 32-row band directory. It retains the exact sample lattice, marked-row exclusion, source-label eligibility, counts, cut order, dictionary, rollback, rank, wiring and consumer. FullShort deliberately retains the original lookup and provides an unchanged-work control. The map is online scratch, not a decoded transcript or persistent product. Construction/allocation is charged inside census time; its **retained capacity**, including after later early fallback, is added to the existing scratch estimator. The existing estimator still omits some other vector capacities and allocator overhead; it is not whole-process memory.

All code stays under the standalone probe's `forbid(unsafe_code)`; root production and the shared library/catalogue are unchanged. Commands, all raw phase repeats, environment, binary SHA-256 identities and process receipts are in `research/permutation-constructor-probes/band-bipartite-f1a/data/v10/`. `data/summarize_v10.py` replays per-repeat census, C and C+E before taking medians. `data/run_v10.py` documents the pinned invocations and refuses to overwrite a result.

Environment: Xeon Platinum 8573C cloud VM, five exposed CPUs/four-CPU quota, pinned single thread on CPU 2, Rust 1.99.1, baseline x86-64 and `-C target-cpu=native`. Development uses the first 117 admitted canonical Wikidata blocks, 105,298,817 rows, three rotating interleaved warm repeats with isolated reusable arm state. Corpus SHA-256: `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. No hardware-target inference, cold claim, i9 run or decoder-default result follows.

## Exactness and costs

Both builds pass 6/6 release tests: exhaustive legal small generic maps and invalid rejection, synthetic/multicycle and guard checks, existing directory boundaries, and the new direct-label test over every interval partition through n=12 with codes 0, 255, 256 and u32::MAX plus the empty domain. Direct v9/v10 parity passes **4,550/4,550 per build**: 4,310 canonical-corpus comparisons plus 80 each on runs/text/random. These compare output to the independent walk, contracted edge arrays, extra/lens dictionaries and every product metric except intentionally changed scratch, at forced and guarded cut settings. The synthetic differential test adds 130 comparisons per build. No corruption-handling implementation changed.

| Build / one-lane LitOnly | Census v9 → v10 (ms) | C v9 → v10 (ms) | C+E v9 → v10 (ms) | C+E ratio |
|---|---:|---:|---:|---:|
| baseline | 23.094 → 27.323 | 188.122 → 200.050 | 262.145 → 274.524 | 1.0472 |
| native | 23.434 → 27.465 | 199.914 → 206.576 | 278.595 → 289.444 | 1.0389 |

C+E ranges overlap: baseline v9 260.812–262.201 versus v10 261.332–289.800 ms; native 277.170–283.253 versus 277.661–301.359 ms. The measured medians justify the predeclared development stop, not a universal slowdown theorem. Four-lane LitOnly census also loses (1.1102 baseline, 1.1895 native); total ratios are 1.0376 and 0.9721 respectively. Unchanged FullShort total ratios range 0.9474–0.9913, exposing layout/scheduling variation; its apparent gains cannot be attributed to the direct-label mechanism.

Products stay identical: 10.602 M LitOnly visits, 414.3 KiB/block representation, zero one-use visits. Tracked peak scratch rises **1699.8 → 2401.9 KiB** baseline and **1643.3 → 2345.4 KiB** native, about **702.1 KiB** of retained map capacity. This materialisation buys no supported full-cost benefit in the primary development cells.

Both timing invocations exited zero and took about 19.24 s each. Baseline process receipt gives 18.633 s user + 0.588 s system and 300,456 KiB peak RSS across corpus and all arms. **Logger limitation:** native `user_s`, `system_s`, faults, context switches and peak RSS came from cumulative `RUSAGE_CHILDREN`, inherited when the shell exec'd its final Python command; they are not isolated native-run resources. Its monotonic wall, return code, binary identity and raw per-arm timers remain valid. The original receipt is preserved unchanged. The runner now uses child-specific `wait4` resources for future invocations; no timing was rerun or corrected into a new sample.

## Disposition and remaining question

The tested tradeoff writes two bytes for every destination row to answer only approximately one sampled query per 16 source rows, with a larger live footprint. The aggregate census timer does not separate fill cost from lookup savings, so that explanation is a source-grounded hypothesis, not an identified causal decomposition. No held-out spending is warranted for this candidate under the frozen screen.

A cold independent technical perspective agreed that sparse queries may not amortise full-table writes and suggested grouping sampled destinations by coarse bucket to share interval decoding. That is conditional on repeated bucket locality and on paying grouping costs; it was not a code audit or a measured rescue. The smallest distinct next operation is an untimed locality census on the existing sample stream before considering such grouping, or a byte-dense label map with an explicit 256-symbol fallback. Neither is registered as a proven saving. The recurring constructor claim remains open; this u16 materialisation candidate is stopped. No new claim, queue entry or unchanged retry is created.

Effort: approximately 30 active minutes including registration, implementation, tooling setup, exactness, development screen and readback, within the 90-minute bound. The frozen per-build development invocation budget is exhausted; held-out work is deliberately not entered. This receipt, code and negative raw evidence complete this bounded contribution.
