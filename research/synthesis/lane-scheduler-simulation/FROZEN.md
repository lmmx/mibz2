# Lane scheduler simulation (T3): question, contract and decision rule

Frozen 2026-12-08 at about 18:32Z, before the 233-block run. Base `04e37daf33`. One pilot block
(block 0) and the small exhaustive checks were run first, to test the simulator; their figures
are in the record and were seen before this was written.

**Question (T3, docs/journal/2026-12-08-routing-and-spelling, 16:52Z, with ChatGPT's 17:01Z
refinements).** With L lanes taking one-cell right-handed Rauzy steps from a shared induction,
free steps first and otherwise the largest ready paid cell, do free-first ordering and full
lanes coexist? Report steps per run (target about 1.28) and the busy-lane fraction.

**Contract.**
- Input: every block of `corpora/wikidata.bz2` (SHA-256 `82f65ace…c29915`) with at least 65,536
  rows: 233 blocks, numbered as MONODROMY numbers them.
- Geometry: MONODROMY 7's cartesian simulator (fixed rows; free = reducing). Exact identity
  checked per block and policy: steps = (r₂ − 1) + paid, and L·T = steps + idle.
- A tick issues at most L steps with pairwise disjoint participant letters, applied in issue order.
- Policies: g1 (global free-first, pay one cell only at global quiescence), g2 (free first, then
  fill the remaining slots with the largest disjoint paid cells), s (L row stripes, a lane's own
  free step, else a stolen free step, else its own largest paid cell), rp (in-order packing of
  g1's L = 1 sequence). L ∈ {1, 4, 8, 16, 32}.
- Busy fraction = steps / (L·T). Pooled figures sum over blocks and divide by Σr.
- This is a logical schedule: no instruction, memory or synchronisation cost is charged. It
  prices ticks at equal cost per tick, which is ChatGPT's accounting, not time.

**Decision rule.**
- *Coexist* at L if some policy reaches pooled steps per run ≤ 1.30 **and** pooled busy
  fraction ≥ 0.90. Report this at L = 4 and L = 8 (T3's question), and L = 16, 32 as extent.
- *Conflict* at L if no policy meets both.
- Ranking currency: pooled ticks per run, T/r (smaller is better), with the ideal
  (r₂ − 1)/(L·r) as its lower bound for any policy without two-handed moves.
- Budget: one full run of the simulator (about 2 minutes on one core); no tuning of policies
  after seeing the 233-block result. A distinct policy, if justified, is recorded as a new arm
  with its own reason.
