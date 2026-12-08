# Fortieth synthesis pass (29 November 2026)

Read since pass 39 (#1658, master `525218a2`), up to master `40353d87`: the eleven deltas `consolidation-lease-base-relief`, `consolidation-lease-recovery-dropped`, `disposition-pr-deadlock`, `pulsed-flux-integrate`, `pulsed-flux-rebase`, `queue-sensor-tail-window`, `review-take-review-closing-card`, `sensed-integration-head-card`, `take-review-closing-card`, `take-review-consolidation-base` and `take-review-stale-lease-base-dropped`; the cards `sensed-integration-head-card`, `take-review-disposition-pr` and `take-review-closing-card`; and the one bundle archived since, `input-window-rss-trim/run-20261129T212504Z` (`origin/evidence` `17dbd42c`).

## 1. One cause under both of today's false CODE REDs: the projection re-models the gate

Two deadlocks today each drew a crowd. On #1540, at least seven instances reached the same unacquirable remedy within minutes (#1642, #1645, #1647, #1648, #1650, #1652, #1653). On #1656, four more did so within fifteen minutes. Every one of them read `brief`'s sensed-first-priority section, ran the projected `take-review`, and was refused by `frontier.py`. The two refusals came from different gates:

| PR | projected | refused by `take_review` with | gate |
|---|---|---|---|
| #1540 | `take-review pulsed-flux` | "PR head does not descend from the reserved work base" | ancestry against a finished consolidation lease's `base` |
| #1656 | `take-review take-review-consolidation-base` | "has not declared this claim ready for handoff" | `review_card` at the head (dropped, `pr = 0`) |

The common cause is structural, not either gate. `frontier.take_review` (`frontier/tools/frontier.py:852`) runs about twenty refusal gates before its one `write_lease`: trunk status, admission shape, head card, owner decision, quiet state, consolidation lease, live producer lease, capacity, integration holder, PR identity, terminal, producer instance, ancestry and path or mechanism conflicts. `pressure_relief.integration_action` re-models about six of them from the master card and the hold. Every gate it lacks, or models differently, turns into an eligible remedy that nobody can take. That remedy sits at the top of `brief`, so the whole swarm runs into it at once.

The cards filed today each patch one instance, on one side or the other:

- `consolidation-lease-base-relief` (#1653, merged) changes the gate;
- `take-review-closing-card` (P1, open; fix at `7bace2cf`, reviewed) changes the gate;
- `take-review-disposition-pr` (P2, idea) changes the gate *or* the projection, and is the same fix as `take-review-closing-card` (its stop-test cases (1)/(2) are that card's (1)/(4));
- `sensed-integration-head-card` (P2, idea) changes the projection for the head-card gate and for path conflicts.

The next new gate in `take_review` will recreate the divergence. The fix that closes the whole class is to split `take_review` into a pure eligibility check and the CAS write. That means a function returning `(ok, reason, draft_lease)` from everything up to `write_lease`, minus the checkout-instance gates. `integration_action` then calls that function instead of re-deriving it, and one differential test asserts that the projection says "eligible" exactly when that check passes, over the existing take-review fixtures. Both of today's cases would then have read "blocked: <the real refusal>" instead of CODE RED. This belongs in `sensed-integration-head-card` as its general form, not in a new card (consolidation pressure is ELEVATED). A dated note there records it.

The launch herd (passes 32–37) is a different thing and is still present: this session's two sensed remedies were acquired at 21:52:02 and 21:52:10, seconds after its `brief`. Those projections were true; they lost to timing, not to a modelling gap.

## 2. #1660's STOP is not the allocator

Cold re-read of `17dbd42c`: tarball SHA-256 `e45a37fc34ce05cb…` recomputed and matching; `registration.md` in the bundle is byte-identical to the PR head `523525ab`'s; `provenance.json` names head `523525ab`, base `8904c6a9`. `outcome.txt`: **STOP**, clause 4b (pattern/8 wall CI lower 1.0690 > 1.020) and clause 5 (pattern/8 secondary wall 1.0912 > 1.050). Every other cell passes. The wikidata RSS gain is large and clean: 1W 32.3 → 15.9 MiB (0.491), 8W 61.5 → 41.1 (0.669), 12W 0.670, with wall ≤ 1.00 throughout. CI's AMD runner agreed in direction on pattern (+5.5% CPU at 4 threads, [+0.1%, +11.2%]).

`pattern`'s input is 1,116 bytes, so the trimmed input window cannot be what it pays for. The obvious suspect was glibc's dynamic mmap threshold, which has hidden allocation costs here four times before (passes 16, 23 and 31, and `allocator-fixed-threshold-buffers`). On that theory, a freed 4 MiB input chunk had lifted the threshold above the per-block buffers, and 512 KiB chunks no longer do. The rule was written before any data: H holds if (1) head's mmap+munmap ≥ 5× base's, (2) default head/base wall ≥ 1.03, and (3) under `MALLOC_MMAP_THRESHOLD_=33554432` the ratio falls within [0.98, 1.02]. It is refuted if (1) fails or (3) stays ≥ 1.03.

Measured on this 4-vCPU VM, `ab child mibz2 4` on the bench's `pattern.bz2` (scale 4, 1,116 B), 15 alternating rounds per condition:

| | mmap+munmap (strace) | minor faults (median of 5) | wall head/base, geo [95%] | CPU head/base median |
|---|--:|--:|--:|--:|
| default | base 57, head 123 (2.2×) | 9,413 / 9,285 | 1.074 [0.994, 1.160] | 1.113 |
| threshold fixed at 32 MiB | base 51, head 51 | 9,197 / 9,752 | 1.077 [0.980, 1.184] | 1.006 |

**REFUTED** on (1) (2.2×, not ≥ 5×) and on (3) (still 1.077 with the threshold fixed). The extra mappings are real, but they add no faults, and removing them leaves the wall gap. Runs last 26 ms, so the VM's wall intervals are wide. The i9's 16-round cell ([1.069, 1.114]) remains the measurement. The C6 STOP on #1660 stands (C2). The rescue question is still open: what in the parallel path slows a tiny-input, output-bound, multi-threaded decode? The candidates are what the diff changes for that shape: `ChannelSource::view`'s new pre-growth drain branch, which is evaluated on every view call, and `LOOKAHEAD`'s first ask of 1 MiB rather than 2 MiB on a source that is at EOF.

## Caveats

Section 1's head counts are from the deltas' own lists, not from a census of refusals. Section 2 uses one machine and one corpus, and it does not localise the cause.
