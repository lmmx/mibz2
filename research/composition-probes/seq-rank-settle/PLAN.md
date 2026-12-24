# Can a sequential reader settle straight from rank queues?

Frozen before timing. Branch experiment on db20935fbd58a85f7134feb48366f389027abe8d
with only the constructor dependencies of c92ce3b1f27f572753a54b6eeae244112be843b9
(#3940, proposed). No change to parallel dispatch, no new unsafe, no corpus decisions.
The endpoint is BzReader::new + 64 KiB Read through EOF. Separately test decode
(fresh Vec, allocation inside, disposal outside). Same decompression, member order,
CRC, prefix and error location. Include creation, scanner, all attempts and retries,
checks, consumption and scratch destruction. No simultaneous workstation request.

Two related STOPs, one factorial. Preserve their verdicts.

* dead-ends.tsv mtf-fold-batch-measure (line 59 at base). Text paid the whole
  fold on 28/28 refusals (1.4743 default, allowed 1.02), runs paid an expanded
  scratch swap (up to 1.3193). The new producer checks symbol share BEFORE
  constructing and declines on the bitmap before queueing dense literals. Take
  its thresholds unchanged, including the 16% screen previously selected after
  a runs failure, so runs is a regression check only. No fold batch or unconditional
  expanded swap. R uses the rank constructor with ordinary walk and finish. Count
  accepts, late failures and bytes. Current inequality for a non-Open guard is
  probe + failed work + changes in fallback < 0.02 B, where B is the paired
  current full call. For the 172.5 ms historical reader text that was 3.45 ms.
  Test the tighter guard below. An eliminated dispatch need not eliminate a late refusal.
* single-thread-fused-settle (line 243 and PLAN addenda 3–4). The swap S alone
  missed 0.97 at 0.9806 default, needing another 1.06% of B (2.58 ms on
  243 ms), while fresh append missed by 3.83 points. RS uses the same queued
  ranks directly in the S* fused walk and delivers the verified block. Only
  accepted blocks get this treatment. On the reader keep the already initialized
  destination, avoiding a new 900 KB clear at each swap. On fresh decode charge
  the append. Compare RS/S as well as RS/B and RS/R. The necessary additional
  saving on each current cell is S - 0.97 B, including all changed costs.

#3940 journal §2 gives a cross-route plausibility check, in M cycles per x1 on
its VM. 70.8 - 0.5 - (96.2 - 69.0) = 43.1 before other changes. Credit neither
the 11M Program node refund (already retained here) nor first touch. The old
catalogue CRC 13.09 ms and reference copy 11.87 ms per x1 are paid work,
not additive savings. No current i9 time inferred. #3628 removes the second
decode on large direct outputs and has zero effect on these sequential calls.
Do not use an obsolete whole-file baseline to subsidize a constructor.

## Decision

One binary per layout, Rust 1.99.1 release and release with branches within 32 B.
One pinned CPU. 16 balanced rounds after warmup on Wikidata x1 and text. Primary
prediction RS/B 0.89–0.96, R/B 0.92–0.98. Nominate reader RS if median <=0.97
both, paired 95% bootstrap median upper <1, text <=1.005 both, remaining guards
(records, random, onebyte, pattern, runs) <=1.015 both, exact outputs, no material
memory loss (peak RSS <=1.05 on primary), and distinct prefix median <=0.97 both.
Same independent screen for fresh decode. Use 12 rounds secondary, 8 distinct
(B vs RS), 5 fresh processes for peak. If RS fails or R alone is faster, apply
the same gates to R (including distinct if advanced). Max two further structural
repairs with new freezes. Inspect separate shipped vs candidate binaries before
any nomination. No i9 or production claims from this screen. Malformed parity
on at least 1000 deterministic edits, concatenations, truncation, CRC, short reads
and library tests. Stop immediately for incorrectness and repair before timing.

## Input clarification before wall samples

The small guard files already tracked in research are useful for byte checks
but are **not** the scale-16 files of the original swap screen. The text there
is 15,875,364 bytes versus 55,563,809. Use `ab gen DIR 16` (pinned v0.5.22)
for all timed guard cells and their byte checks. Keep the small-file hashes
under small.sha256 and label their diagnostics separately. Both Wikidata inputs,
all thresholds, comparison counts and arms are unchanged. Use one process per
separate-binary sample, including initialization and scratch disposal in-call.
As a safeguard, flag any separate-build primary above 0.97, any guard above its
screen limit, or a primary peak ratio over 1.05. No rescue by selecting a layout.
