claim: release-0-5-37
by: claude-code
outcome: partial
evidence: origin/evidence c8b2d680cf108315153cb739ce75057e783c9e1e recalibrate-0537-retuned/run-20261225T012817Z.tar.gz, SHA-256 1b293c29efec7be6ac97a8ab401fe6c22e85d587f2ef8cd726463e9b9213cd79 (recomputed), attempt bench-recalibrate-0537-retuned/20261225T012812Z-6ea9d4e0bc38, commit.txt 6ea9d4e0bc38cecf38baa075ea9140d6bd8f2e3d

# 0.5.37's second §5c sweep, at 6ea9d4e0: one adoption, pinned at 10 threads

`bench-recalibrate-0537-retuned` (registration `docs/journal/2026-12-25-recalibration-0537-retuned-registration.md`) ran on the i9-10900K from 01:28Z to 02:44Z, exit 0, finished, no VOID.

- **Pinned, 10 threads: ADOPTS `mibz2-occ-6-24`** (lazy 6 workers, 24 blocks in flight) over the shipped `mibz2-occ-7-28`. Wikidata x4 0.9946 [0.9924, 0.9969], one-sided p 1.33e-04, rejected under Holm over the family's 14 main-corpus cells; text 0.9066 [0.8767, 0.9376], faster; random 0.9936 [0.9841, 1.0032], inconclusive. No cell slower. Median peak memory 0.96, 0.89 and 0.92 of 7/28's.
- **#4046's retune held.** Unpinned at 12 threads nothing beat 7/28: 8/32 took 1.0144 [0.9820, 1.0479] of its wall on Wikidata x4 and 1.1542 [1.1026, 1.2081] on text.
- **Every other count and family: the reference stays.** At 6 pinned threads 4/16 is a finding, not an adoption: Wikidata x4 0.9549 [0.9431, 0.9668], random 1.0065 [1.0029, 1.0100], slower.
- **The prediction was wrong on this cell.** The registration expected every other count to keep its reference.

**The Wikidata gain is small and did not show in every sweep; the text gain did.** 6/24 over 7/28 at 10 pinned threads:

| sweep at | Wikidata x4 | text | random |
|---|---|---|---|
| 8f0c0224 | 1.0008 [0.9970, 1.0045] | 0.9310 | 0.9980 |
| 7dd82f53 | 1.0003 [0.9897, 1.0109] | 0.9203 | 1.0014 |
| f90814c8 | 0.9978 [0.9898, 1.0059] | 0.9195 | 1.0073 |
| 06f2cce2 | 0.9944 [0.9904, 0.9984] | 0.9345 | 0.9982 |
| 8cc3954e | 1.0016 [0.9929, 1.0103] | 0.9400 | 1.0125 [1.0056, 1.0195], slower |
| fbc95900 | 0.9991 [0.9928, 1.0055] | 0.9201 | 1.0034 |
| 6ea9d4e0, this run | 0.9946 [0.9924, 0.9969] | 0.9066 | 0.9936 |

Text is faster beyond noise in all seven, and peak memory lower in all seven. On Wikidata x4 the two counts are level: taking each sweep as one observation, the seven give 0.9984 [0.9957, 1.0011] (computed in #4052's independent review, 6503579041). The adoption rests on the frozen rule applied to this run; the user-visible benefit is on text and in memory.

## Disposition

RELEASING §5c: the retune ships in this release as a C6 adoption with one independent review. `TRIMMED_WORKERS` goes from 7 to 6, the only change to code that ships. The streaming reader and the stream-decoder fallbacks change at exactly 10 threads pinned one CPU a core on 10 cores, and nowhere else: from 11 pinned cores the plan is teams, which this trim does not touch. 9 pinned threads keep 7 workers, unmeasured.

`6ea9d4e0` is superseded as the candidate and its paired Benchmark, 51701333026, flagged no wall-time loss (Wikidata at 2 threads −29.3% (−30.4%, −28.2%), `pattern` at 4 threads +1.0% (−10.1%, +13.4%), on a 4-core AMD EPYC 9V45). The release chain is disarmed until the new candidate has its own checks.

After the merge: the paired Benchmark and the checks at the merge commit, `bench-recalibrate-0537-r3`, then the preflight row and the chain for it. Whether this release should instead skip the repeat sweep, or leave this retune to 0.5.38, is an owner's exception and has been put to Louis; without an answer the rule as written applies.

incidents: none
