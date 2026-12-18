# Hand off an unfinished tour to the contiguous writer

Frozen 2026-12-16 before measuring the extension to #3481. The same
investigation, decoder-composition--bwt-interval-rle1-tilecrc-spell, has
194 recorded timing rows from its earlier stages. At most 56 further
timed children, 250 cumulative. Finish work before 15:48 UTC. No
workstation run, default change, or alteration of previous gates.

## Question and ceiling

Can the exact length earned by the BWT interval calculation transfer the
**right to spell** a block, instead of transferring a materialized block?
The scarce resource in 0.5.31 direct placement is a known *prefix* of
verified lengths. Keeping unexpanded OSF pages until that prefix is ready
makes those same pages the pending result. One ordered pass can spell
the sealed words into a permanent output slice and complete CRC tiles.
This removes the second half of the OSF in-place schedule, including
evacuation into dead links. There is no list of individual destination
offsets to acquire and no per-byte phase-boundary stitching.

The supplied-edit arm G_CRC and the fully earned census on the original
pin 7f060e134ec598cdba43ac40e6d804cee27eca76 already establish a
structural ceiling. Across 233 open blocks all 12,026 edits fit,
209,697,662 raw bytes become 209,691,304 output bytes. A grant for one
whole block can use this edited length independently of any spelling.
The existing tour visiting each retained vertex once makes the sum exact.
If the cycle does not cover them or the raw mass differs, decline.
At four copies that would remove 838,790,648 bytes of materialized
pre-output, its planning scan and reread for expansion, and the
evacuation of unread commands. It cannot remove first touch of the
838,800,784 returned bytes. These are logical opportunities, not DRAM
measurements or independent additive speedups. Persistent III's supplied
edit screen, #3430/#3486 and #3473 justify testing this joint handoff.
#3490 exposed the cost of moving faults earlier. Here construction uses
worker scratch and the first write to the result is its final content.
#3497 and #3498 own separate qualification work.

Before timing, require a structural witness that the existing earned
shape can bypass the pre-output for at least 95% of the raw bytes, and
verify actual coverage of the new route. The retained memory cost
includes page storage, page links, all pending dictionaries, the
BWT interval metadata, and every live allocation of the original pool.
An extra bounded tile may pay by avoiding overlapping fine stores to
newly faulted memory. A copy per tile would still use worker scratch,
but never a complete block.

## Matched VM screen

Use master 36f630fede3cc69cb7c5995becd1f69a59a372b8 (0.5.31), pinned
rustc 1.99.1 release optimisation, fat LTO, one codegen unit, no
target-specific flags, out-scratch-flat. Build isolated binaries under
target. Each fresh child gets resident compressed input, then calls the
real decode_parallel with 10 requested threads inside the repository's
parallel::with_machine(Machine::service_target()) to admit placement
on this VM. That is a routing override only. Record the effective width
and top-level refusals. Check unmodified native dispatch separately.
All variants retain original allocation and admission bounds, exact
block and combined CRC checks, chain validation and production replay.
No repeated member recognition or reused decoding results.

* S is unchanged 0.5.31 direct placement.
* B is direct placement plus the #3567 B3_movups spelling control.
* E earns #3481 interval edits, spells and checks CRC in the temporary
  buffer, then copies the final bytes on assignment.
* Q delays all spelling of accepted blocks through the existing queue.
  A checked final slice is the only destination of the decoded bytes.
* T has the same deferred handoff with bounded hot staging before bulk
  writes, to expose first-write costs.

Require full byte agreement on pinned Wikidata ×1 and ×4, guards,
edge inputs and exact public error parity on damaged and truncated
inputs. Check the active Open tests in the staged implementation. A
mismatch stops timing for the affected code. Preserve failures and
explain repairs. A structural miss stops the paid trial. All timed
children must return the expected byte count and a full-output fold.
No retries for performance.

Primary screen of 8 rounds × 5 arms, each round one seeded shuffle
(seed 34810531) on Wikidata ×4. Retain every observation. Compare
paired geometric means with two-sided Student t 95% intervals over
log ratios, including Q/S, Q/B, Q/E and T/S, T/B, T/Q. Screen Q and T
separately. Development requires API point ratio at most 0.95 vs S
and below both B and E, upper interval below 1 vs S, API CPU ratio
below 1 vs S and no unresolved exactness or memory issue. A candidate
at or below 0.90 on API against S with those conditions warrants a
separate frozen physical qualification plan. Failure to clear the
screen means hold that candidate. Report guard risks even if the main
screen fails. Four guard cases (text ×8, random, records, runs), one
observation per S,B,Q,T each, give 16 more children for gross
regression checks only. No tuning on this grid.

For every timing include API return, through-consumption wall, CPU,
peak RSS, minor and major faults and returned allocation size. Report
aggregate logical allocations separately. No workstation inference
from VM clocks. Preserve exact build/input pins and all raw rows.
