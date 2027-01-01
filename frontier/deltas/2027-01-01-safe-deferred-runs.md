claim: decoder-composition
by: claude-code
outcome: partial
evidence: research/composition-probes/safe-deferred-runs/readback/README.md; research/composition-probes/safe-deferred-runs/README.md; bench/cooperative/bench-safe-runs-i9.json

**What was asked:** do the held half of #4244 (the run CRC and deferred expansion) without new unsafe code.
**What I found:** it works, and the i9 run gives PASS. Against 0.5.42, streaming, at 1, 4 and 10 threads, the one-byte file takes 0.359, 0.400 and 0.408 of the time and random-length runs 0.623, 0.592 and 0.599, with about half the peak memory or less. Wikidata is level (1.003, 0.999, 0.999) and so is text. `random` and `records` are about 1% slower, just beyond noise in four of their six cells.

Before that, on a 4-core VM one-byte streams take 0.37 to 0.39 of 0.5.42's time and random-length runs 0.60 to 0.69, where the unsafe form takes 0.38 to 0.40 and 0.54 to 0.57. Wikidata is level, 1.003 [0.996, 1.011] over 40 rounds. Both forms slowed files of very short runs by about 30%; 64 bytes a run as a condition removes that. The review found runs of 50 to 76 bytes about 10% slower at one thread, because the sample asked for less than the rule did; they are level now.
**What changed:** src/crc.rs, src/rle.rs, src/lib.rs, src/parallel.rs, src/read.rs and src/whole.rs, with no unsafe added or changed. bench-safe-runs-i9 ran once at 9ef35679 and its queue row is retired.
**What's next:** the owner's decision. PASS does not admit it: PERFORMANCE-POLICY section 2, rule 1, asks for a Wikidata or text gain and there is none. It ships beside a change that has one, or by his decision.
**Caveats:** one machine, one attempt, streaming only; `decode` and `decode_parallel` have VM timings only. The candidate includes #4248, which 0.5.42 lacks. The whole-block routes at high thread counts are unchanged.
**Incidents:** none
