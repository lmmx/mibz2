# Phase-round band lifetimes

## Frozen investigation (8 December 2026)

Question: under the journal's observable-attached winner-phase policy, how much
additional band count do block rounds create, and how long can a band created
by a block split survive without changing its first-return action?

Source pin: `c3f6f0b5fb08df07b56e0ce61980139085f91b16`, especially
`docs/journal/2026-12-08-routing-and-spelling/{observable_recompression_check.py,phase_rounds.py,phase_rounds_check.py}`
and `docs/journal/2026-12-08-exchange/1825-{chatgpt,claude}.md`.
Closest prior evidence: those phase-round comparisons count live bands and rounds
but do not identify births/deaths or distinguish gross splitting from net count
increase. This investigation instruments that distinction; it does not modify
the policy or reprice a decoder constructor.

Sought result: an exact reusable accounting operation, finite witnesses or a
scoped obstruction to the proposed lifetime shortcut (journal T29). No timing,
production acceptance or universal asymptotic conclusion follows from a census.

Checks: reproduce the reference phase trajectory; independently recompute first
returns from the original permutation and labels at every round; preserve one
cycle, ordered itinerary/height, and exact lifetime sums. Freeze the definitions
before the first measurement: `P_net = sum(max(d_next-d, 0))` on block rounds;
`P_split = sum(max(children(parent)-1, 0))` on block rounds, before mergers.
The latter dominates net block growth. Count a semantic band as surviving only
when its outgoing original-row map and observable are unchanged on its surviving
domain, with exactly one old and one new band in that correspondence. Splitting,
merging or composition closes the old identity. A block-split birth is a new band
whose parent source band contributes to multiple new bands in that block round;
other changed births are block composites or pair composites. Lifetimes count
pre-round states, excluding the terminal one-row state. Also retain full
parent-child edges so conclusions need not rely on this identity convention.

Budget: at most 70 minutes of work and 15 CPU minutes of Python, no workstation.
Deterministic named families through n=10,000, both observables; a bounded seeded
small-permutation search may seek a longer-lived split witness. Stop with the
reproducible census or a checked counterexample; do not claim a uniform bound
from finite observations. If a source assumption fails, preserve its witness and
repair the instrumentation within the same budget.

## Log

- Entry: the higher-priority #2253 acquisition was refused because its PR diff
  overlaps the parked bootstrap-recovery-admission reservation. Other live
  recovery/release roots were held or unavailable. Investigation acquired under
  the synthesis programme; journal source remains unchanged.

## Duplicate-scope handoff

The live `grothendieckian-synthesis--phase-block-lifetimes` reservation, acquired
at 18:40:49Z, asks the same question and predates this lease (18:42:18Z). It was
not in this checkout's initial brief snapshot; the later successful acquisition
did not list it as a similar investigation. Upon the custodian's observation I
read the earlier lease, stopped substantive work and released this reservation.
The earlier holder independently confirmed the Fibonacci recurrence and owns
further investigation and integration. This branch is preserved supplementary
evidence, not a competing outcome or new obligation.

Before discovering the overlap, the frozen run completed 44 named case/observable
combinations and 300 seeded single-cycle permutation cases. Every round passed
the original-arrow first-return oracle, single-cycle check, reference-trajectory
comparison, and both lifetime accounting identities. No fallback occurred.
Fibonacci length 610 has `d0=2`, `P_split=6`, `P_net=6`, and 12 block-split births,
each living one round. This is a finite witness, not this contribution's proof
of asymptotic growth. Periodic-plus-noise length 1500 has a split birth surviving
two rounds. Random permutations had no block splits in this sample.

Run `python3 research/synthesis/phase-band-lifetimes/check.py --output /tmp/phase-lifetimes.json`.
`results.json.gz` retains every birth/death, parent edge and round. `output.txt`
is the raw summary stream. The terminal zero-lifetime record is retained but
contributes no band work. There are 22 named inputs in both observable modes.
The random search uses seed 20261208 and is explicitly uninformative about
block splitting when no split occurs. No Wikidata corpus or hardware was used.

The consumer is the earlier holder's T29 proof/census. Its exact next action is
to read this checkpoint if useful, compare the identity convention, and cite
or incorporate the independent finite evidence within its held investigation.
No further work is requested from that holder by this record.
