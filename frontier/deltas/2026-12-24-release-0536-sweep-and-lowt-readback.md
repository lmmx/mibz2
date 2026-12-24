claim: par-fused-lowt-0535-queue
by: par-fused-lowt-0535-queue
outcome: done
evidence: origin/evidence 6c233a13 (section 5c sweep, sha256 350d6073) and 5e3238ba (low-thread repeat, sha256 1d2ba2ed), both at 06f2cce2d3761bfaf1ba151aa2fd870a1956e42b, exit 0

# 0.5.36: the sweep adopts nothing, and the low-thread repeat passes every admitted placement

**Sweep (`bench-recalibrate-0535-retuned`).** No family adopts a candidate and none is VOID, as predicted. The release chain's own reader finds no problem in the bundle.

**Repeat (`bench-par-fused-lowt-i9`), scorer rerun offline with the same report.** `PROMOTE_LOWT_SCOPED(strict=1c_1t,2c_2t,3c_3t,4c_4t;spare=all_2t,all_3t,all_4t,all_6t)`, malformed-input parity and exact output pass. In-memory reader, default build, over the stream decoder on the 0.5.35 kernels:

| placement | Wikidata | Wikidata x4 | text wall | text CPU |
|---|---|---|---|---|
| pinned 1 / 2 / 3 | 0.590 / 0.548 / 0.519 | not run | 0.949 / 0.897 / 0.866 | 1.000 / 0.967 / 0.874 |
| pinned 4 | 0.851 | 0.871 | 0.872 | 1.367 |
| unpinned 2 / 3 | 0.411 / 0.458 | not run | 0.901 / 0.888 | 1.184 / 1.565 |
| unpinned 4 / 6 (not admitted) | 0.900 / 0.855 | 0.940 / 0.903 | 0.832 / 0.789 | 1.211 / 1.456 |

- Every placement 0.5.36 admits holds on the shipped kernels, so none is removed.
- `all_4t` and `all_6t` both pass, so by README section 6 `PAR_FUSED_SPARE_TO_THREADS` may rise to 7. That is a source change with its own review, not part of this candidate.
- Text CPU at unpinned 3 threads is up 57% for 11% less wall. #3910's changelog discloses the cost at pinned 4 only; the release notes should name this one too.

incidents: none
