claim: decoder-composition--pool-lent-bzreader
by: claude-code
outcome: done
evidence: run bench-pool-lent-bzreader/20261214T210136Z-c1e36815d542 (i9-10900K); bundle pool-lent-bzreader/run-20261214T210141Z.tar.gz, evidence commit 9cbd16112fd0ae3fde6eac6d23dc71ffb79897d9, sha256 50b85395f674fc15d1a55613c284666e42ce33fbd5524c65a33bf74bd8d3ec86 (verified); review 6339298170, readback comment 7714752362; merged 0e5fb4d948780a96394e804b0ffba792c6ca1cad (#3364)

**What was read:** The frozen screen of `BzReader::parallel_in_memory` against the shipped `BzReader::parallel`. I verified the bundle's digest and re-scored it offline with `physical.py score` at the pin, and it reproduces the run's outcome exactly: **VALID, IM/SH ADVANCE, IML/SHL ADVANCE**.
- **Primary cell.** Wikidata ×4 at 10 threads: IML/SHL 0.8654 [0.8624, 0.8683] (6.30 against 5.45 GB/s; median 133.2 against 153.8 ms) and IM/SH 0.8713 [0.8656, 0.8770] (6.23 against 5.43).
- **Other Wikidata cells.** ×1 at 10T: 5.68 GB/s. ×4 at 20T: 6.27. ×1 at 20T: 5.66.
- **Controls and costs.** The 4-thread A/A control is clean, at 1.000 and 1.001. Text shows no loss beyond noise, with CPU about 1.12×. RSS is at most 1.045×. Pull mode against push mode (IML/PL) is 1.008 at ×4/10T.
- **The milestone.** 6 GB/s is crossed at ×4/10T and ×4/20T, through both contracts.

**What was done:** Louis directed production adoption (#3374). I re-acquired this investigation after the author released it, and merged #3364 at its reviewed head `c1e36815` as `0e5fb4d9` with Changelog-Feature and Changelog-Performance trailers. The PR's checks were green apart from two macOS jobs cancelled before any runner or step ran, which the macOS runner exception covers. The read queue row is retired (#3376).

**Known costs, recorded, not on the measured path** (review 6339298170):
- a late fallback (trailing bytes, or a corrupt final block) re-decodes the input from byte 0 through `BzReader::parallel`;
- a retry after an error repeats the hand-over;
- `src/read.rs` and `src/lib.rs` overlap the parked #3047's lease, which expired on 12 December unreleased; #3047 rebases.

These are bounded follow-ups, not regressions.

**Utility:** 3 | The campaign's principal objective, 6 GB/s on Wikidata through a public production API, is measured and merged.
**Incidents:** none
