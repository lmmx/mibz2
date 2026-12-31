claim: release-0-5-42
by: claude-code
outcome: partial
evidence: origin/evidence 09879ee3b8c7491d6e4d8bdd814940491ab221d7 recalibrate-0537-r3/run-20261231T091130Z.tar.gz, SHA-256 612c6c9316ca808b500f32d9e4dc879e2437fb7400741cee5a313aa8d808df84 (recomputed, equal to the receipt and sidecar), attempt bench-recalibrate-0537-r3/20261231T091125Z-159cae38f2df

# 0.5.42's §5c sweep adopts nothing

`bench-recalibrate-0537-r3` (registration `docs/journal/2026-12-31-recalibration-0542-registration.md`) ran on the i9-10900K from 09:11 to 10:27 UTC at 159cae38, whose `src/`, `Cargo.toml` and `Cargo.lock` are the candidate 970c8c7c's. Exit 0, finished, no VOID, the same input digests as 0.5.41's sweep.

- **Every count in every family keeps its reference.** The shipped worker counts stand.
- **Pinned, 6 threads, 4/16 over 5/20: a finding, not adopted.** Wikidata x4 0.9378 [0.9267, 0.9491], but text 1.0276 [1.0097, 1.0459], slower. Random 0.9982 [0.9914, 1.0051]. Peak memory 0.87, 0.82 and 0.91 of 5/20's.
- **Unpinned, 20 threads, 7/28 over 8/32:** unresolved on Wikidata x4, 1.0095 [0.9527, 1.0696].

**All three predictions held.** The 6-thread cell agrees with the pooled figures in `pinned6-lazy-4-16-retune` (0.956 on Wikidata x4, 1.026 on text), so 0.5.41's adoption there was the sweep in which the text loss did not resolve. That question stays with its own claim.

**One diagnostic failed, after the timing.** The DRAM counter step now runs, because `perf_event_paranoid` no longer stops it, and failed on `--events imc`, which `counters.py` does not accept. The recipe says that the verdicts stand, and they do not use it.

**Next:** the section 3.5 preflight. `bench-release-preflight` is signalled at 15d3d582, for 970c8c7c against v0.5.41. One attempt.

incidents: none
