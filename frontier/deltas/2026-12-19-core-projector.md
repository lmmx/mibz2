claim: core-projector
by: claude-code
outcome: done
evidence: 9b10511 (out-of-sample freeze), research/explorations/core-projector/{retro,oos,calibration,combine}/, docs/journal/2026-12-19-core-projector.md, PR #3726 (claim)

**What was asked:** add a core projector to research/projectors (loop extraction, an llvm-mca core model, an assembly hazard check, and core combined with memory), then validate it retrospectively, out of sample and against the i9's stage counters.
**What I found:**
- **Retrospective (in sample).** On the elimination screen it reproduces the spill counts exactly (A 89, B 54, V6 26). It flags the 2-byte-store/4-byte-load forward in A and B and not in V1, V3 or V6, and the inlined memmove calls in A and B. Its estimates are within −14% to +9% of measured cycles per step, and it ranks A > B > {V1, V3, V6} at 8.5%. That gap closed on the core side, through branch mispredicts from a Callgrind profile. The memory side adds at most about 4 cycles, to A only.
- **Out of sample (frozen in 9b10511).** Huffman and MTF-front were the two sweep screens with variants before timings, both measured on Emerald Rapids. The host-matched Golden Cove model missed both. The frozen Skylake model got the MTF classes right (Spearman +0.76) and over-separated Huffman.
- **i9 calibration.** Core-bound stages agree to 3–16%. The shortfall follows the backend-bound share (chase 0.51, CRC 0.73). Pass 1 is overpredicted (1.41). rle1's time is in libc.
- **Combine on Open's walk (block 85).** Core plus unhidden misses gives 382 µs (Skylake model) or 307 µs (Golden Cove model), against 311–405 µs measured; memory alone gives 254 µs. This is post hoc.
**What changed:** research/projectors gains `core` and `combine` (src/asm.rs, hazard.rs, core_model.rs), tools/branch_profile.py, tools/hot_loop_audit.py and a README section. There are records in research/explorations/core-projector/ and a journal entry. The claim is done, and its needs_louis holds the CI-comment proposal.
**What's next:** Choosing the CPU model is unresolved; score both models on the next sweep screens that push variants before timings. The tool needs a front-end model (µop cache, JCC alignment) and callee costs. uiCA needs installing somewhere it is permitted.
**Caveats:** The retrospective and the walk combine are post hoc. The out-of-sample record is two misses for the scored model. Mispredicts come from Callgrind's predictor. The static audit counts cold-path findings (all 8 of Huffman's are on slow-path calls).
**Incidents:** none
**Utility:** 2 | later screens can see spills, forwarding hazards and mispredict-bound loops before timing, and the walk's estimate now includes the core side.
