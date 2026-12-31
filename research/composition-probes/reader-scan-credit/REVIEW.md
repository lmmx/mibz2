# Independent read-only review

Reviewed the release patch and historical evidence separately from the
implementation. This is a diagnostic review only. No adoption or queue
authority is claimed.

* fbfb61d20 introduced a magic lookup on the lent streaming route without
  changing its routing assertion. It could rescan 128 KiB for every short
  item. 49a8f519e updates the expected lookup and adds a 16 KiB watermark.
* A speculative compact block initially escaped the advertised slot bound.
  2e25d665a reserves a place inside both counts. The reviewer checked the
  per-take unconditional wake of a waiting scanner. Reserving unconditionally
  costs an ordinary credit (24 → 23, capped 8 → 7), including no-hit paths.
* Review identified the tiny-block pairing obstruction and the leading
  tiny span skipped by the watermark. See pairs.py and the pre-data addenda.
  Final review of c3e5143fb against 2e25d665a found safe paired-window
  indexing and intact single-request and exact bit/level checks. No
  stream order, precedence, safety or cancellation defect was found by
  inspection. EOS probes may still suppress a following member's first
  opportunity. No permission to adopt follows from source inspection.
* The independent check confirmed all six physical archive digests,
  successful row counts, x1 wall and EOF intervals and stock src tree
  89a1343d5f. The final archive of each series is cumulative.
* The initial scanner diagnostic checked aggregate lengths and metadata.
  Added an untimed differential of every compact symbol, patch position,
  alphabet and block field before the timed loop. This resident-slice
  diagnostic deliberately excludes channel seams. The ordinary feeder
  coalesces short reads, so check.rs separately writes arbitrary chunks
  to a real six-worker, six-slot StreamDecoder from another thread.

One scratch, input copy of at most 128 KiB, one bounded vector of hits
and one extra thread are live when engaged. The compact buffer can hold
900,100 bytes and up to 900,100 u32 patch indices (4.29 MiB logical
before capacity rounding). Do not treat +5 MiB as a hard allocation bound.
The helper takes immutable copied bytes, never touches source or ordering
state and returns only successfully decoded, non-overrun blocks. Pending
work cannot certify an offset. The serial path checks the bit and level
and commits all CRC and index transitions. At most one send is outstanding
and the reply channel holds one, so closing input and joining needs no
reader to make room for the final reply. The path leaves existing workers,
fallback inversion, output recycling and C4 untouched.

### Follow-up diagnostic boundary

The single-binary paired scan transferred 49.87% of compact bytes on x1
and 49.50% on x4. Accepted starts met the count test but elapsed ratios
1.6993 and 1.6063 failed the frozen .85 gate. There will be no second
paid candidate and no physical request. To distinguish search/copy from
exposed waits without changing the verdict, collect a separate local
instrumented resident scan on x1, x4 and h06, four observations each. Count
search bytes and copied bytes, time receipt wait and total time inside the
hint path with monotonic clocks. Remaining elapsed time includes ordinary
parse, accounting and drop. Compare these with the observed loss as a
scale check only. These timings cannot price the physical i9.

### Untimed applicability check after the local stop

An isolated resident scan cannot establish that the reader ever used
its result on text or distinct blocks. In a private diagnostic copy,
count probes, copied bytes, requests, hits and accepted symbol bytes
through the actual file-backed reader. Run once for each of the ten
10T inputs and a 2T x1 negative control. Compare all bytes again.
No times, parameter changes, new arm, score adjustment or i9 request.
