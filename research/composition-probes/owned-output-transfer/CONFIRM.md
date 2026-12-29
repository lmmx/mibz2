# VM falsification before any held-out call

Source and first four iterations frozen at 596ecde36. These tests are
mechanism checks, not timing qualification. Ubuntu-like Linux Xeon VM,
four CPUs of quota, one forced direct call in a new process. Default
features and 1.99.1, local codegen 16 units without LTO, no performance
transfer to i9. No new variant fitted to these data.

* **R** = ring. Compare on x4 (same distribution and repeated x1, no
  independence claim) and d1200 (new distinct blocks). Require x4 median
  tape + 2 × copied + array initialization + packet allowance <= 50% of
  base tape and fewer median minor faults. No targeting d1200.
* **G** = coverage. New alerts and trail fixtures, changing field widths,
  stream sizes and order. At least one must remove >=1 MiB and >=50%
  of baseline eager + twice relocated bytes. Neither may add over 1 MiB.
  Include decoy and mixed as risk guards.
* Only if the composition passed training, **J** = both unchanged.
  Require both of the above on J. No adding savings from other arms.
* Nine calls per arm on each targeted file and d1200. Also nine on
  decoy, mixed, stair, boundary and the other primary files for each
  candidate. Rotate order. All positive outputs must match independent
  references byte-for-byte. Any failure, major fault or missing result
  invalidates that comparison. Require median peak <=1.05 of base on
  each file, no >5% increase of median faults on x4/d1200. Flag >10%
  median CPU regressions on x4/d1200 for explicit physical guarding.
  No timing claim or VM speed gate at this stage. Report actual worker
  counts. Supplemental small files, malformed cases and all-candidate
  ownership/lifetime checks separate. Keep any STOP. No i9 dispatch.
