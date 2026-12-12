# Tier phase and hybrid scaling: frozen exploration protocol

Question (journal T27): on the four-letter tier double cover, does a phase-first
compatible end-stretch policy prevent the observed growth of rounds/log2(n)?
This is a finite mathematical diagnostic, not an asymptotic proof or performance
qualification. Inputs and reference operations are pinned to master
`c3f6f0b5fb08df07b56e0ce61980139085f91b16`, in
`docs/journal/2026-12-08-routing-and-spelling/`.

Closest prior attempt: `phase_rounds_check.py` compares phases and best-of-16
random stretches through k=32. Its phase round ratio grows, and k=32 uses 748
productions versus 464 for stretches. This investigation extends k to 48 and 64,
implements the proposed hybrid, and verifies every first return and itinerary
against direct original-cycle walks. Searches for `tier_double` and `phase
rounds` found these journal sources and no applicable terminal verdict. The
programme's scoped failures concern different constructors and consumers.

## Exact contract and variants

Use itinerary-attached maximal bands, exact original row coordinates and the
single-cycle tier family `tier_double(k)`. All policies apply the reference
block operation first when self-atoms exist. A round is one block operation or
one simultaneous pair operation. Preserve original itineraries; do not merge
merely co-translating bands with different itineraries.

- `phase`: the journal's greedy phase selection.
- `stretch`: the journal's best of 16 independently sampled bipartitions,
  including interior stretches financed by whole selected segments.
- `hybrid`: first select journal phases, fix their source roles P and target
  roles Q, and independently fill each unused band's role with probability 1/2.
  For each of 16 completions, select all compatible stretches touching a segment
  endpoint (whole segments included), keeping every selected phase. Choose the
  completion removing most rows, with first trial winning ties. This is one
  simultaneous first-return operation, not an uncharged extra round. Hybrid
  roles cannot conflict. Its pair rounds must not increase itinerary band count.

Use k = 4, 8, 12, 16, 24, 32, 48, 64; random seeds 9, 19, 29. Phase is
seed-independent and run once per k. Report n, initial bands, production floor,
rounds, rounds/log2(n), sum bands/initial bands, max bands/initial bands,
productions and fallbacks, plus per-round rows/bands/removed mass/added hybrid
mass. Preserve all arms even if the hybrid adds nothing or loses.

## Decision rule and budget

At k=48 and 64, compare hybrid against phase and stretch for every seed, including
productions and cumulative bands. A finite extension supports further study only
if its largest-size ratio is no larger than the maximum through k=32, across all
frozen seeds. A failure means this proposed hybrid does not repair the observed
ratio growth in this screen; neither outcome proves or refutes O(log n).

Correctness is mandatory: on every measured state, direct first return to the
current kept rows in the original permutation reproduces both successors and
full itineraries. Each pair selection has disjoint P/Q roles, keeps at least one
row, and obeys band neutrality. Final itinerary spells one original cycle from
the final row. Compare control summaries against the imported reference runs.
Add exhaustive single-cycle binary columns through length 7 and ternary through
length 5 for all three policies (seed 9), and retain any minimal counterexample.

Finite budget: 90 minutes agent effort and at most 10 CPU-minutes of local Python
checks. No workstation job, timing comparison, Rust, production edits or adoption.
If all frozen cases finish cheaply, the remaining budget may support a documented
mechanistic explanation, not unregistered parameter expansion or a changed rule.

Record lives in this owned investigation directory rather than the journal's
suggested shared results tree, which is outside this programme's acquired paths.
