# Addressed words on the shipping worker

Frozen 16 December 2026, before timing or inspecting the new geometry. Continuation of
`decoder-composition--worker-survival-safe-stack`, #3499. This is exploratory.
Historical data and decisions in [the original protocol](../PROTOCOL.md) stand.
No reuse of decoded members, workstation spend, production edits or scheduling changes.

## Hypothesis and controls

The original H + I + S workers failed to compose. Do the disjoint costs disappear
when I and S use one representation? In the OSF first-return permutation each band
has equal spelling. An edge already needs an integer naming that spelling.
Make that integer the address of an executable word, keeping byte literals as
their own low numbers. The same high field survives first wiring, the sentinel
tour and evacuation. Drop the separate short-slot and length vectors, LONG hash,
copy-then-retract and per-nonliteral LONG indirection. Pay alignment, address
guards and a single live string arena. Compare with a variant retaining compact
ordinal references if padding or the first access loses.

The old VM attribution at f6c71f8d gives 210.1 summed worker ms to reduction,
64.3 to seal and 349 to spelling out of 1850.7. This is motivation only.
#3482 finds 81.58% literal visits. #3487 finds about 40% of LONG attempts
deduplicate. #3502's isolated spelling barely transferred in #3567. #3203
finds a penalty for keeping all intermediate strings live. Reclaim those
intermediates as stock OSF does. Count every seal byte and require the live
arena to be bounded. Keep #3481 W_SPELL_V4 as the literal grouping control.
The old model matrix is stale. No i9 estimate follows from it.

* First close the deferred JCC-32B check of #3499 on its own unmodified
  0afb91df harness and 9a8eecd7 library. Check stock and wspell through the
  public loan reader with two workers and Wikidata x4, six shuffled pairs,
  seed 3499, two-CPU affinity. The original guard misses remain misses.
  A standalone comparison cannot qualify the old combined arm.
* New arms use exact 36f630fede3cc69cb7c5995becd1f69a59a372b8 (0.5.31).
  **S** unmodified decoder, **W** #3499 wide mask, **A** executable addresses.
  Price **A** incl. all width contingencies, RLE1, CRC, fallback and allocation.
  Also test the ordered formation and reduction from #3499 with the new seal
  where the joint result warrants it. A selector cannot use unearned evidence.
  No unsafe operations will be introduced. The historical gated scanner is
  held fixed at stock in these comparisons, as #3499 found no positive
  interaction on this corpus.
* Geometry oracle before the constructor. Count total aligned record payload,
  maximum address in the available edge field, and visit-weighted widths
  on the first four benchmark windows. Proceed only if an encoding places
  at least 90% of the large blocks without an escape, at <=128 KiB of live
  dictionary each and <= 1.5 times aggregate stock dictionary payload.
  The previous census and stage prices scope the possible saving. No timing
  inference from a supplied representation.
* Development only on these four windows plus synthetic cases. Limit to
  three materially different versions and 30 interleaved development rounds
  total. Compare per-process CPU and API time. Preserve failures.
  Carry the strongest exact result to held-out windows and whole x4 once,
  even if the development saving is unresolved, to price delivery.
  No refitting against those outcomes.

## Checks and decision

Compile controls and candidates separately with rustc 1.99.1, opt 3,
fat LTO, one codegen unit, default features, matched JCC-32B and normal
alignment where applicable. Keep the shipped resource policy. Record actual
CPU/affinity/clock conditions. Use a shared measurement lock, retaining
all observations including host contention. Check library tests, complete
bytes versus libbzip2, stock success/error parity including CRC damage,
truncation, header fields and mixed streams, then timed length and full LE64
consumption. Require a separate observed dispatch and fallback census.
A mismatch blocks that arm pending repair and revalidation.

* Main transfer screen with fresh processes, eight randomized paired rounds
  of S, W and the chosen challenger, seed 163499, real contiguous
  `decode_parallel` x4 with the crate's service-target override (request
  10, test-only topology on the VM), and an unmodified local public
  dispatch check. Check held-out last eight windows and JCC-32B in at
  least four pairs each. Use the old #3499 pool route and small text,
  records, pattern, runs and random guards for discrimination.
* Record API return and through-sum wall, process CPU (user + system),
  peak RSS and faults separately. Use geometric paired within-round
  time ratios with pointwise two-sided 95% Student intervals on logs.
  Screen for a challenger/stock API point estimate <= 0.95 with upper
  bound < 1, beating W on API and CPU, no reversal on held-out data or
  JCC-32B, no >3% CPU loss on guards or >1% peak increase on x4.
  Keep the original Rule 1 separate. Require substantive physical
  justification before preparing any new i9 comparison. No signal or
  queue change. Stop on a scoped loss or finite boundary.
* Local budget to 15:42 UTC, about 85 minutes after freeze, no more than
  1800 CPU seconds for timing, reserving time for integration. Historical
  JCC confirmation remains pinned to two virtual CPUs. This new exploration
  may use the shared four-CPU-quota VM through all five visible CPUs.
  This is neither a 10-core workstation nor production qualification.
