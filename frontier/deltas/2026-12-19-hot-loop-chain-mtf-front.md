claim: hot-loop-chain-mtf-front
by: claude-code
outcome: done
evidence: docs/journal/2026-12-19-hot-loop-chain-mtf-front.md; research/explorations/hot-loop-chain-mtf-front/ (PLAN.md frozen at b5cd3c64 before timing, addenda before V5 and V1f; results/time-*, diag-*, spill-audit-*, mca/summary.tsv); kernel pin a3dff72abe; five frontier/dead-ends.tsv rows hot-loop-chain-mtf-front V1/V1f, V2, V3/V3b, V4, V5/V5w

**What was asked:** apply the elimination-chain method (copied kernel, compiled-loop audit, at least four variants against a verbatim copy in two builds) to `runs::front_avx2_u8`, the MTF/RLE2 front of every records-route block.

**What I found:** zero keepers. Ten exact arms of eight mechanisms were checked identical to the verbatim copy on 383 Wikidata and 52 text_x4 blocks and 21,000 synthetic blocks with refusals. None beat the copy in both builds (15 rotated paired rounds, Golden Cove-class VM). The 25-instruction hot path has no spill, no partial store forwarding and no reloaded loop state, which were the three hazards of the elimination step. Its time follows issued uops: base+displacement STEPS operands +0.6..8%, deferred counts +10..17%, branch-free tiled literal positions +25..34%, `cold_path` hints byte-identical code. A 3-shuffle move (alignr plus mask) was neutral here, where shuffles have two ports. Diagnostics: stores 16% of the front, list move 0.4%, Pass 1 8.6%, bit walk 65%.

**What changed:** the investigation directory, the journal, five dead-ends rows; claim done. No `src/` change.

**What's next:** two i9-only leads, deliberately not registered (the frozen rule registers a port only for a VM keeper). (1) V3b's 3-shuffle move: `llvm-mca -mcpu=skylake` models the hot path 8.74 -> 7.24 cycles, about 1.2% of 1T decode at best, near the i9 floor. (2) A `tzcnt` dependency-breaking `xor`: generic tuning emits none, and Skylake's false output dependency makes a 3-cycle loop-carried chain. Both need a kernel A/B with port-5 and `ld_blocks` counters on the i9 before any claim.

**Caveats:** this host is not the i9's Skylake core (vpshufb on two ports, no tzcnt false dependency, perhaps no un-lamination); llvm-mca models neither un-lamination nor false dependencies. Kernel-level timings only; whole decode was not measured.

**Incidents:** none
**Utility:** 2 | closes the front as a chain-breaking target on the VM with an audit and attribution, and names the two Skylake-specific levers that remain.
**Friction:** the claim's "233 Open blocks" is the elimination step's set; the front's input is the 383 records-route blocks (covering the 233), which I used.
