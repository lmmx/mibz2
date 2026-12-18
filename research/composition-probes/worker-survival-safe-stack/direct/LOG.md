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
* A and W matched the 13 development fixtures and the stock transcript of
  98 cases including exact Error diagnostics across the three decode routes
  and a reader-prefix transcript. The [separate audit](raw/audit-a.tsv)
  shows 81/82 training Open blocks on the address worker. The 65,112-row
  block is below its deliberate 65,536-row policy, although its addresses
  would fit. A evicts 19,484,672 tape bytes. To reach the cold cycle path,
  compress doubled training prefixes in one block. The [cycle audit](raw/cycles-a.tsv)
  shows the addressed fallback executed on all three cases. With the service
  override these small streams attempt direct, return no accepted placement
  and repeat the same work on the public fallback.
* Second executable B. Integrate the ordered formation and register-cached
  reduction of #3499. Keep a compact ordinal per band with a one-word
  descriptor (16-bit offset in two-byte units plus 16-bit extra length)
  and a 64-byte speculative write only where both bounds allow it. This is
  a joint alternative, not an isolated attribution to the ordinal alone.
  The 4,096 descriptors and body share the same 128 KiB worker limit.
* Third and final variant C, before development timing. With 3,140 nonliteral
  records at most in the 82 training rows, even 256 + 3,140 is below 4,096.
  Derive a 12-bit projected tape over B. A group already carries 16 output
  bytes and one 64-bit plane with one four-bit digit per visit. The same
  plane supplies both the positions requiring expansion and the missing
  high digit of the ordinal, with no second decoding of literals. Preserve
  the bounded page rollback but copy only still unread pages. Charge the
  extra work at production. Above 3,840 nonliteral records use the exact
  stock dictionary. All timing/selection rules remain frozen.
* B trained exact at the same coverage as A in the [audit](raw/audit-b.tsv).
  Its reported byte end includes the 16 KiB prefix reserved for descriptors.
  C implements the projected tape. Its producer writes full quanta including
  a padded last quantum. Only the certified live digits can activate.
  Fold each four-bit digit onto its own low bit, iterate those set bits,
  combine the high digit with that output position's existing low byte,
  and restore later literals after the expansion. On rollback, preserve
  physical page indices in dead links but copy just the remaining suffix
  of the logical path. Isolated projection tests passed for each of the
  4,096 codes at every position of the 32-code quantum and for all page
  tails from 1 to 256 before and after evacuation, including failed writes.
* On pinned 0afb91df / 9a8eecd7 full_safe with placed and pooled-division,
  the original release library suite completed with 272 passes, no failures,
  six ignored. CPU-intensive crafted permutations included. Keep this
  historical result distinct from the current safe scanner file.
* C matching all 13 development fixture hashes and 98 differential cases
  completes the functional screen. The [C audit](raw/audit-c.tsv) shows
  14,613,504 nominal tape bytes and 3,153,024 bytes copied into dead links
  over the same 81 training blocks. Per-armed byte hashes and differential
  transcript hashes are in [dev-check](raw/dev-check.tsv) and
  [cases](raw/cases.tsv). The phase-one projection is itself paid work.
  No wall estimate follows from a change in the page extent.
* The original standalone W and stock JCC verifiers agree bit for bit on
  the [22-case ledger](raw/legacy-check.tsv), including the typed errors.
  The independent comparison includes the entire 838,800,784-byte x4
  allocation on every success route. The safe-current H overlay also
  compiled through metadata generation in isolation.
* Large verifier outputs initially used a checked stdout pipe, then a
  temporary file to avoid excessive wakeups under contention. No paid
  executable changed. B and C Cargo invocations still queued behind
  the A build lock were replaced before compilation with independent
  library test builds from the same locked dependencies. The first
  manual C compile lacked CARGO_MANIFEST_DIR and failed to compile.
  The checked-in launcher sets it for both workers.
* Historical alignment confirmation closed at six pairs, CPU 1.0660
  [0.6880, 1.6517] for W/stock. Keep the contradictory per-round values.
  On current S/W/A/B/C, [eight training rounds](raw/dev.tsv) ranked A by
  CPU, with ratio 0.8323 [0.6155, 1.1255]. No code or selection changes
  against held-out observations. All paid cells keep their own clocks.
* A's full-output [dispatch](raw/dispatch.tsv) is direct with ten workers
  under the service override and conventional on this VM. Both reach 928
  addressed blocks out of 932. [Byte checks](raw/transfer-check.tsv) cover
  direct, native, lending, held-out windows and aligned direct release.
  B and C passed their isolated library suites. One initial W-only
  instrumentation build referenced the wrong local variable. The logged
  W counter now uses the length of the actual edge buffer. That change
  only affects audit builds. S writes 10,108,948 bytes, W 5,054,560 and
  C 3,153,024 to dead links over 81 matched training blocks.
* [Eight direct rounds](raw/direct.tsv) missed the primary transfer
  screen, A / S API 1.0543 [0.8772, 1.2673] and A / W CPU 1.0581
  [0.8890, 1.2594]. [Four alignment rounds](raw/jcc.tsv) favored
  A / S CPU at 0.8520 [0.7479, 0.9706] with unresolved API and A / W.
  These cells remain separate. Shared throttling and load are in each row.
  A post-selection [control audit](raw/control-dispatch.tsv) counted
  130,120,896 and 65,061,360 destination bytes in S and W respectively
  for the same page extent as A's 235,675,648. Exact full bytes again.
* Additional untimed boundary tests passed on a fresh instance of A's
  source. The seal test checks exact acceptance and rejection on either
  side of the weighted length, book, record and sentinel bounds. Two
  orbit tests use 65,536 ranks, maximum-size records, a forced page
  rollback and an explicit restored-link comparison on tour failure.
  The measured workers, admission rules and observations are unchanged.
* Corrected the original verification sources as well as using the new
  independent verifier. The historical runner now captures two 256 KiB
  descriptors in the regression test on both exit paths. A separate
  verification driver against the previously built historical placed
  library passes onebyte and text_x8 with six invalid inputs each. This is
  an untimed repair. The two previously misclassified mutations remain
  explicit successes in the independent verification ledger.
* The standalone ledgers.py check reconciles 85 complete byte observations,
  the archived 98-case transcript, activation and evacuation counters
  against the training geometry and the full ×4 matched block set.
* Completed all paid cells under the shared lock, acquired separately
  by cell. The primary and alignment launchers were outstanding at the
  same time. Held returns A/S API 0.9192 [0.2492, 3.3906], native 0.7761
  [0.3816, 1.5786], and the two-worker reader through EOF 1.0506
  [0.6321, 1.7463]. No causal interpretation of those wide intervals.
  The guard CPU point estimates on runs, pattern and onebyte exceed 1.03.
  The frozen score checked all 202 observations, 453.542 child CPU
  seconds including historical alignment. Stop on the transfer miss.
  No resampling, selection changes, receipt signals or workstation spend.
* The complete Cargo test build of A at opt 3 finished in 1787.28 s
  elapsed under load. All 282 active tests passed, including the 20,000
  crafted BWT permutations. Six existing tests were ignored. The isolated
  boundary tests are additional to this count.
