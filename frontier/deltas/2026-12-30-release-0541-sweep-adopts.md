claim: release-0-5-41
by: claude-code
outcome: partial
evidence: origin/evidence e45d9145b9e69d95d14c357de1c9f0e07f4e6cda recalibrate-0537-r3/run-20261230T010548Z.tar.gz, SHA-256 200d97179d9f06b0bb50ef938482853fc03a6a76ad7b9abb82f836eafbe25c4a (recomputed, equal to the receipt and sidecar), attempt bench-recalibrate-0537-r3/20261230T010543Z-61e7ae9c3b0c; Benchmark run 52648866778

# 0.5.41's §5c sweep adopts one retune, at 6 pinned threads, and the release stops for a decision

`bench-recalibrate-0537-r3` (registration `docs/journal/2026-12-30-recalibration-0541-registration.md`) ran on the i9-10900K from 01:05 to 02:21 UTC at 61e7ae9c, whose `src/`, `Cargo.toml` and `Cargo.lock` are the candidate 4e16f514's. Exit 0, finished, no VOID, the same input digests as before.

- **Pinned, 6 threads: ADOPTS lazy 4/16** over the shipped 5/20. Wikidata x4 0.9333 [0.9171, 0.9498], rejected under Holm; text 1.0148 [0.9972, 1.0327] and random 0.9974 [0.9898, 1.0050], both inconclusive. Peak memory 0.88, 0.83 and 0.92 of 5/20's.
- **Every other count and family: the reference stays.**

**The prediction was wrong on this cell.** It expected 4/16 to be refused again on text.

**The gain is not new, and neither is the text loss.** 4/16 has been faster on Wikidata x4 in all twelve sweeps since 21 December. Each earlier one was refused for a loss on text, random or both. This is the first in which neither loss resolved. Taking each sweep as one observation, 4/16 over 5/20 is:

| input | geometric mean of 12 sweeps | 95% |
|---|---|---|
| Wikidata x4 | 0.956 | 0.949 to 0.963 |
| text | 1.026 | 1.019 to 1.032 |
| random | 1.002 | 0.999 to 1.006 |

So text is probably still about 2.5% slower with 4/16. The adoption is the frozen rule applied to this run. On the pooled figures, a conservative Wikidata gain of 3.7% is less than three times that text loss, which PERFORMANCE-POLICY section 2 asks for above 1.5%.

**#4171 is unlikely to be the cause.** The streaming reader does not call the new constructor, and 4/16's lead was 5.6% and 6.3% in the two sweeps before it.

**Scope of the retune.** `TRIMMED_AT_SIX` would go from 5 to 4. It acts in the streaming reader at exactly 6 threads pinned one a core, and not in whole-output `decode_parallel`.

**The other gates.** Every check on the candidate passed. The paired Benchmark against v0.5.40 (EPYC 9V74, 10 rounds) shows no input slower beyond noise at 1, 2 or 4 threads. Text at two threads is 0.983 [0.927, 1.042], and Wikidata is level.

## Disposition

RELEASING section 3.4 ships an adopted retune in the same release. Louis asked for the front-only Z port alone in 0.5.41. The two conflict, so the choice is Louis's and has been put to them on 30 December 2026:

- **Recommended:** ship #4171 alone after its preflight, as a stated exception, and take the retune through its own qualification later. The shipped 5/20 is what 0.5.40 runs, so nothing regresses.
- **Or** put the retune in 0.5.41: a one-constant change with its C6 review, then CI, a repeat sweep and the preflight on a new candidate.

The preflight is not signalled and nothing is published until that is answered. The sweep is not run again on this candidate.

incidents: none
