# Restore the same path in the guest's argv

26 December, after `5259eba6f`. The split worked on the toy (three
parts of 180 instructions, 43 conditional branches and 10, 8 and 7
misses respectively, no drain). The unsplit toy gave 540, 129 and 25.
The new trigger also worked on H. Its per-file totals match the
failed wildcard totals on all four H profiles. Both totals differ
from the **first cohort measurement** on three of the four. The
affected H versions have 190 fewer instructions and 97 fewer
conditional branches. The corresponding L differences are 418 and 98.
No reading discarded.

Found a collection error. The cohort profiles started
`$S/density/build/prof-{arm}/.../handoff` through a symlink.
The new launches used `$S/build/prof-{arm}/.../handoff` directly.
These have the same inode but different argv strings. The program
consumes `args_os`, so storage and allocator history can differ.
At this staging path the default control's name length was 82
instead of 74. The default trial's was 79 instead of 71. A small
change can cross an allocation class. This is a hypothesis.
The ×1 and held profiles should already use identical arguments.

* Restore the original invocation through the symlink for the
  three grid cohorts in both arms and both layouts, using the
  confirmed dump trigger. Check exact argv against each original
  profile. Require the original total and recovery events, output
  bytes and individual boundary checks in [the rule](INDIVIDUAL-RULE.md).
  Use only the matched path for the requested contrasts, even
  where the earlier split agrees. No repeated measurement on
  ×1 or held. Check **all** aggregates and component readings
  of each earlier split against its companion with the shorter
  path. Both path comparisons and all errors stay visible.
* Predict changing the invocation restores all twelve original
  totals, with no original/current discrepancies on the two real
  files. For the original versus shorter path comparison, expect
  all changes in Ir and Bc on H and L to occur under allocation
  functions. Check that against the inclusive cost of
  `<alloc::raw_vec::RawVecInner>::finish_grow` or the directly
  called allocation functions. Report misses outside that scope.
  Simulated conditional misses can change elsewhere when history
  changes. Do not identify every difference as allocator cost on
  the basis of argv alone.
* Retain the exact setup in reproductions. Absolute directory
  names may matter. No timing, hardware rerun, program edit or
  choice between readings based on their relative merit.
