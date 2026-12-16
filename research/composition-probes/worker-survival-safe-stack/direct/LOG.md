# Worker continuation log

* The [scope](PROTOCOL.md) was frozen at cbe52bfb5. The original H file in
  0afb91df carried three unsafe BMI2 wrappers and unsafe calls despite
  the safe-core description. Keep all old evidence at that exact pin.
  Remove these local target-feature annotations and calls from the current
  research tree. The three bodies use ordinary safe slice operations and
  now forbid unsafe. H at this revision has no claim on the old codegen
  results. This change does not touch the library. Original H+I+S did
  not satisfy Rule 1 even before the missing JCC cell, e.g. text x8 CPU
  1.047 > 1.03. No workstation comparison is earned by standalone W.
* Geometry on the first four windows (raw rows in [geometry.tsv](raw/geometry.tsv)).
  The direct path selected ten workers under the test topology and matched
  libbzip2 byte for byte. 82 Open blocks, 73,799,270 bytes, 8,775,312 visits,
  1,648,677 wide visits of which 224,672 exceed 64 bytes. Stock compact
  payload 4,805,175 logical bytes. Eight-byte units, two length bytes per
  record and one 64-byte tail per block place **82/82**, 4,915,808 bytes
  (1.0230), peak 73,912 bytes. Four-byte and two-byte units place 81 and
  70 respectively. Select eight. This is a geometry observation. It omits
  allocated slack, lookup cost, delay and CPU. No speedup is inferred.
* Pinned historical verification hit two defects in the untimed driver.
  On the 49-byte onebyte stream, flipping byte 16 by 0x55 (inside
  `orig_ptr`) still produces exactly 5,000,000 'a' bytes under libbzip2.
  `expect_err` printed a 20 MB vector into an undrained pipe before
  `wait4` could finish. The first half of text_x8 is likewise four valid
  concatenated members. Preserve both as success cases. Use a separate
  verifier on the same staged libraries for exact hashes, every byte
  and deliberately broken bitfields including selectors and code lengths.
  Run the original pinned timing executables unchanged.
* First executable A. One 128 KiB retained arena replaces the inline
  slots and separate widths on the addressed path. Check the sentinel
  limit at construction, before modifying links. A tour must take all
  retained rows and form a single cycle. Additionally check the
  multiplicity-weighted length against the output. A rejected seal falls
  back to the original dictionary over the intact list. A rejected tour
  falls back to a bounded marked walk. On success, expand 16-code groups
  with speculative literal projections. Every exception overwrites
  itself and restores the remaining projection at the displaced address.
  A page touching unread tape rolls back to its first output byte.
  Copy the tape to the dead links once and complete with the same loop.
  The extra full-tape transfer is charged.
* For development selection on this heavily shared VM, rank by total
  child CPU geometric ratio to S over matching rounds. Also show API
  and full wall, memory and faults. Use the frozen transfer gate even
  on a noisy or negative development result.
