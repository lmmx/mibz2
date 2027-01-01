claim: decoder-composition
by: claude-code
outcome: partial
evidence: research/composition-probes/safe-deferred-runs/README.md; bench/cooperative/bench-safe-runs-i9.json

**What was asked:** do the held half of #4244 (the run CRC and deferred expansion) without new unsafe code.
**What I found:** it works. On a 4-core VM one-byte streams take 0.37 to 0.39 of 0.5.42's time and random-length runs 0.60 to 0.69, where the unsafe form takes 0.38 to 0.40 and 0.54 to 0.57. Wikidata is level, 1.003 [0.996, 1.011] over 40 rounds. Both forms slowed files of very short runs by about 30%; 64 bytes a run as a condition removes that. The review found runs of 50 to 76 bytes about 10% slower at one thread, because the sample asked for less than the rule did; they are level now.
**What changed:** src/crc.rs, src/rle.rs, src/lib.rs, src/parallel.rs, src/read.rs and src/whole.rs, with no unsafe added or changed. bench-safe-runs-i9 is registered, not queued.
**What's next:** independent review, then one i9 run. It has no primary gain, so it ships beside a change that has one, or by the owner's decision.
**Caveats:** VM timings only. The whole-block routes at high thread counts are unchanged.
**Incidents:** none
