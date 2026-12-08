# Registration: does collapsing literal chains change what a Φ-copy literal costs?

Investigation `decoder-composition--phi-literal-chain-units` (mechanism
`phi-literal-chain-collapse`, across `permutation-product-discovery`). Draws on
`decoder-composition--phi-copy-route-location` (#2772, `research/composition-probes/phi-copy-route-location/`
at `ee7c56da`) and, through it, #2749's Φ-copy spelling. Frozen before any count of the arms
below is computed. Counts only; nothing timed.

## Question

#2772 found that the Φ-copy scheme's dependent operations are bounded below by
`F = r = 0.0719 n`, one dependent `LF` step per literal, and that table self-location of copy
sources adds `T + S + O` = 0.079 `n` in its corrected arm A2 (`D = 0.1511 n` against `OpenCells`'
0.130 `n`). Its "next distinct question" asks for a scheme that changes what a literal costs. This
registration tests the cheaper of its two candidates: **consecutive literals on a head's reading
are collapsed into one unit whose rows are built in a batch from the run records.**

A literal position is an `L`-run start `z` (`z = 0` or `L[z] ≠ L[z − 1]`). For a run start `z`,
`LF z = C[L[z]] + rank_{L[z]}(z)` and the rank is the sum of the lengths of the earlier runs of
the same letter: one prefix scan over the run records gives `LF` at every run start, with no
dependent chain. Marking run starts (and `I` rows) in a bit vector gives, for every run start `z`,
the link `succ(z) = LF z` when `LF z` is itself a run start outside `I`. The links form disjoint
paths; pointer doubling gives each node its chain end and the chain's letters in
`⌈log2 L_max⌉` rounds of independent operations. A head reading that enters a run of `k`
consecutive literal positions then needs **one** dependent jump (load the chain end, step once)
instead of `k` dependent `LF` steps. The literals' letters are written at offsets from the chain's
first position, which are independent stores.

## Arms (held-out Wikidata, same corpus, admission, interval, heads and simulation as #2772 A2)

The simulation is #2772's corrected arm A2 (registered greedy deadlock policy, I-row-end
correction), code copied from `ee7c56da` with only the changes named here.

- **Arm C (registered, decides the verdict).** Dynamics identical to A2. Accounting change only:
  `F_C` = the number of maximal runs of consecutive literal positions within a head's reading,
  in place of `F` = the number of literal positions stepped. Intermediate literals keep A2's
  lookups (charged in `T`) and writes, conservatively: those lookups need only the precomputed
  row, not the chain jump. `D_C = F_C + T + S + O`.
- **Arm Cn (registered secondary, same rule).** The jump skips intermediate positions entirely:
  a literal step whose next position is also a literal performs no lookup and leaves the
  predecessor location unknown, so the next literal makes no write; the location is sought
  (A2's rule) only at the row after the chain's last literal. `D_Cn = F_C + T + S + O` of its own
  dynamics.

## Quantities

Per block and held-out totals: `n`, `r`, literals, `F` (A2's literal steps), `F_C`, `T`, `S`, `O`,
`D_C`, `W`, `C`, deadlocks; the chain-length histogram (1, 2, 3, 4, 5–8, 9+) and `L_max`; and the
batch work, reported and **not** charged in `D`: `B = r` (prefix scan, `LF` at run starts)
`+ lits` (links) `+ lits · ⌈log2 L_max⌉` (doubling).

**Parity (void condition):** `Σ r_D = 741,399`, `C_word = 34,522,200`, literals `= 7,508,693`,
and arm C's `T`, `S`, `O`, `W` equal to A2's held-out totals in #2772 (`data/census_summary_A2.txt`
at `ee7c56da`); `F` (uncollapsed) equals A2's `F`. In every arm `F + C + S + O = C_word − r_D`
holds with `F` the uncollapsed literal steps, and `F_C` equals an independent count of maximal
literal runs taken from the ground-truth rows. Any mismatch voids the census.

**Exhaustive check (before the census):** arms C and Cn on every column over `{a,b}`, `n ≤ 12`,
and `{a,b,c}`, `n ≤ 8`, with all of #2772's assertions plus the `F_C` cross-check; every head
must complete.

## Decision rule (frozen)

- **ROOM (lower bound only):** `D_C < 0.130 n` (13,571,850 on `n = 104,398,845`). Collapsed
  literal chains bring the Φ-copy route under `OpenCells`' pair updates, with the batch work
  `B`, head detection, copied positions, ranking, the chain table's memory and the doubling's
  scratch uncharged. It would earn a paid constructor question, not a decoder result.
- **OVER (scoped):** `D_C ≥ 0.130 n`. A scoped STOP for literal-chain collapse on top of table
  self-location; `F − F_C` reports how much of `F` chains can remove at most.

Arm Cn is decided by the same rule and reported beside C; C's verdict stands whatever Cn
returns.

## Prediction (made before any count)

On Wikidata literals are 22 % of head positions (#2772). If a position following a literal were a
literal at that base rate, about 22 % of literal steps would be chain-internal, `F_C ≈ 0.056 n`
and `D_C ≈ 0.135 n`: **OVER, narrowly**. ROOM needs more than 29 % of literal steps internal
(`F − F_C > 0.021 n`), i.e. literals clustered along readings well above their base rate.

## Budget

One session; the census is a few seconds per arm. No `src/`, catalogue, queue or workstation
change.
