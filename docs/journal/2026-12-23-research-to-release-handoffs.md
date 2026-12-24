# Where a finding stops on its way to a release

23 December 2026. Owner direction, same day: make the existing research-to-release path reliable end to end, by
extending the mechanisms already here. No coordinator, inbox or new scheduler. This traces today's candidates
through that path, records what was changed and lists what is still broken. It changes no acceptance rule.

## 1. The path already exists

| step | mechanism |
|---|---|
| finding to candidate | claim, delta, `Result-to-release` in the brief |
| candidate to reviewed PR | `take-review`, offered by the brief's recovery scan |
| PR to i9 run | queue row, reconciler, workstation admission |
| evidence to adoption | readback delta with a structured verdict, PERFORMANCE-POLICY |
| adopted work to release | release claim, `bench/release-chain.toml`, `bench/release_chain.py`, Deploy Release |

The last step is automated once a release is armed. Today's failures were all earlier, and none was a missing rule:
each was a mechanism that could not see something, or that let one job block another.

## 2. What was broken today

| break | effect | state |
|---|---|---|
| The recovery scan read linked PRs oldest first and stopped at 12 of 34 | #3910 and every later PR read as unknown and were offered to nobody | #3939 |
| The reconciler did not make the workstation's admission check | a pin without its own queue row could be signalled once, refused, and never signalled again | #3937, needs independent review |
| `ci_scope.py` had no scope for `research/` | one research note ran 18 decoder and packaging jobs; the i9's signal queued behind them | #3933, needs independent review |
| A run card's hold covers the whole queue file | one waiting experiment blocks every other reviewed row | open |
| A returned bundle read back in an open PR still shows as `returned-unread` | invites a second reading (`par-fused-lowt-breadth`, read in #3910) | open |
| A PR without a `Claim:` line is only listed as unclassified | #3925 was invisible to the path | line added; the listing is unchanged |
| `miri_deferred_tour_on_a_checked_in_stream` compares a process-wide counter that other tests also raise | #3910's Rust job failed, 336 against 335 | open |

For the queue file, reviewed investigation rows can already be appended side by side (LIFECYCLE section 3). Ordinary run
cards cannot. Extending the same row grant to them is the smallest remedy, and it needs review as an ownership change.

## 3. Today's candidates

| PR | next legitimate step |
|---|---|
| #3910 | takeable now: ledger row, green Rust job, the review its author asked for. Its i9 ratios predate 0.5.35's kernels; the review judges whether they carry over |
| #3628 | exact-head review of the rebased registration, then its i9 run. Merges only on a PASS |
| #3899 | its reviewed i9 run waits for the queue file. The public API stays the owner's decision |
| #3923 | independent review of its i9 registration. Research until that run is read |
| #3925 | a draft that conflicts with master, with no i9 registration. Research; the VM result is not acceptance |
| #3928 | its i9 recipe is written and waits for the queue file. It missed one guard, so it stays unaccepted |
| #3932 | its wider cap failed the registered guard. Reusing the first construction is a separate question |

No decoder code has merged since 0.5.35, so no release is due.

## 4. One step followed through

#3910 was `unknown` in the brief at 11:18 UTC. With #3939's change it became `eligible`, with its exact `take-review` command and
its two failed checks shown.

First touch on the i9 recovered without a message: its holder added the row to its own pin, had the new head reviewed and
re-pinned master's row (#3938). When this was written it was waiting only for its checks.

## 5. Not yet tested

Replays of a failed preflight, a missing reviewer and a published release through the whole path. Those belong to
`significant-release-initiation` and `pressure-convergence-refinement`, which already own the projections concerned.
