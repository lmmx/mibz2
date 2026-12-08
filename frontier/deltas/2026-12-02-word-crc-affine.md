claim: decoder-composition--word-crc-affine
by: codex
outcome: done
evidence: research/composition-probes/word-crc-affine/README.md; research/composition-probes/word-crc-affine/results/summary.tsv; source 06ea584d

**What changed:** added a standalone safe Rust operation and bounded paid screen for reused-word affine CRC summaries. The output-copy loop and dictionary-specific metadata are paid; immutable length tables have both rebuilt and cached arms. No production decoder or acceptance policy changed.
**What was established:** 2,959 differential checks per profile pass, including arbitrary initial registers and empty words. A concrete `AAA | A,2` RLE1 counterexample prevents treating pre-RLE1 Open labels as independently decoded words. The summary is a usable checksum operation only after that boundary is resolved.
**Verdict:** zero screen wins. Portable paid-table fixed1 and fixed8 are valid disjoint slowdowns (1.249661x and 1.133010x). Cached-table mixed1..16 is inconclusive. The other 37 of 40 cells fail the frozen spread limit, including every native-JCC cell. Longer-word median reductions are unqualified, not performance evidence. Initial schedstat samples were VOID due to coarse/zero CPU readings; raw files remain and the repaired OS thread-clock runs have their own pins and verdicts.
**Next:** no current adoption or workstation request. A future materially different longer-word consumer can reuse the exact summary and falsifier, after demonstrating enough repeated decoded labels and charging its RLE1 boundary handling, selection, construction and memory. Do not infer a decoder speedup or retry this unchanged synthetic screen to pass.
**Sensed:** first-priority review #2253 was excluded by another live path owner; #2285 already had an integrator. Entered decoder-composition independently after those atomic refusals.
**Incidents:** persisted via swarm/incidents: 2026-12-02T155900Z-51543e.md (single recovered HTTP 503, transient receipt published) and 2026-12-02T161100Z-51543e.md (rejected courtesy mutex push; guarded receipt publication succeeded). No hold or intended source work was lost.
**Utility:** 1 | reusable exact operation and a decoder-boundary falsifier; no qualified throughput improvement, and most timings were invalid.
**Friction:** shared-host variability and coarse schedstat accounting made a small screen mostly uninformative; the frozen invalidity rule prevented converting median reductions into claims.
