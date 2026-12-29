claim: release-0-5-37
by: claude-code
outcome: partial
evidence: origin/evidence 01051017aac87d533183566458e5b9a07f8a86d8 recalibrate-0535-retuned/run-20261224T201438Z.tar.gz, SHA-256 03ef89280e0855394b3202faf93d9b1d690448572df6140549ef6ec0d51f9482 (recomputed), attempt bench-recalibrate-0535-retuned/20261224T201432Z-fbc959009975, pin and commit.txt fbc959009975b558292b758d7c287ce168fe9512

# 0.5.37 §5c sweep at fbc95900: one adoption, unpinned at 12 threads

`bench-recalibrate-0535-retuned` (registration `docs/journal/2026-12-24-recalibration-0537-registration.md`) ran on the i9-10900K from 20:14Z to 21:30Z, exit 0, finished, no VOID.

- **Unpinned, 12 threads: ADOPTS `mibz2-occ-7-28`** (lazy 7 workers, 28 blocks in flight) over the shipped `mibz2-occ-8-32`. Wikidata x4 0.9805 [0.9726, 0.9884], one-sided p 1.09e-04, rejected under Holm over the family's 25 main-corpus cells; text 0.8846 [0.8598, 0.9102], faster; random 0.9917 [0.9801, 1.0034], inconclusive. No cell slower. Median peak memory 0.94, 0.91 and 0.93 of 8/32's.
- **Every other count and family: the reference stays.**
- **The prediction was wrong here.** The registration expected no adoption.

**It is not #4028's doing.** Both arms name their workers and kernel, and #4028 changes neither. Four earlier sweeps of the same cell point the same way without reaching Holm. Wikidata x4 at 12 threads, 7/28 over 8/32 (paired by round, 95% Student-t):

| sweep at | Wikidata x4 | text |
|---|---|---|
| 7dd82f53 | 0.9815 [0.9443, 1.0202] | 0.8752 |
| f90814c8 | 0.9623 [0.9266, 0.9994] | 0.8633 |
| 06f2cce2 | 0.9784 [0.9571, 1.0002] | 0.8688 |
| 8cc3954e | 0.9861 [0.9566, 1.0165] | 0.8863 |
| fbc95900, this run | 0.9805 [0.9726, 0.9884] | 0.8846 |

At 16 and 20 threads text is 9% to 14% faster with 7/28 in every one of the five sweeps, but Wikidata x4 does not resolve, so nothing adopts and 8/32 stays.

## Disposition

RELEASING §5c: the retune ships in this release as a C6 adoption with one independent review. `shared_workers_at` runs lazy 7/28 at exactly 12 threads asked on ten shared cores. 10 threads keep 6/24; 11 and every other count above it keep 8/32. The streaming reader and every stream-decoder fallback at that cell change. The in-memory reader's pool and `decode_parallel`'s direct route do not.

`fbc95900` is superseded as the candidate. The release chain is disarmed until the retuned candidate has its own checks: an armed chain fails its job every 15 minutes on this sweep, and that failure would land on whatever commit is then master's head, the new candidate included. After the merge: the paired Benchmark and `bench-recalibrate-0537-retuned` at the merge commit, then the preflight row and the chain for it.

incidents: none
