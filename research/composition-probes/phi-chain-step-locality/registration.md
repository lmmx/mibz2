# Registration: what does a Φ-copy chain step cost against an `LF` step?

Investigation `decoder-composition--phi-chain-step-locality` (mechanism
`phi-chain-successor-walk-timing`, across `permutation-product-discovery`). Draws on
`decoder-composition--phi-literal-chain-units` (`research/composition-probes/phi-literal-chain-units/`
at `b292ca46`), whose "next distinct question" this is, and on the warm-map timing protocol of
`decoder-composition--packed-pair-walk-l3`. Frozen before any timing below is taken. Exploratory
timing on a session VM; nothing here prices the i9 or changes `src/`.

## Question

The chain-units census put the Φ-copy route's dependent count at `D_C = 0.0952 n`, under
`OpenCells`' 0.130 `n`, but only by moving each chain-internal literal step (`F − F_C = 0.0560 n`)
onto a compact successor array over `L`-run starts, plus a scan and links (`B_lin = 0.1998 n` in
all). With `κ` the cost of one compact step in units of one `LF` step on the decoder's `n`-entry
array, the route earns a paid constructor comparison only if

- `κ < 0.62` (chain walk alone charged; scan and links folded into the existing run-record pass), or
- `κ < 0.174` (all of `B_lin` charged at `κ`).

**What is `κ` inside a research copy of the real walk, on held-out Wikidata blocks?**

## Structures (per held-out block, built untimed)

- `L` = the block's BWT column (pre-RLE2 `ll`, as the census loads it); `I = [lo, hi)` its
  top-3-gram interval, by the census's `lf_and_interval`, byte for byte.
- **Reference array** `tt[i] = (LF i) << 8 | L[i]`, `u32`, `n` entries: the decoder's inverse-BWT
  vector in bzip2's layout.
- **Compact array** over run starts `z` (`z = 0` or `L[z] ≠ L[z−1]`), indexed by run number `j`:
  `sc[j] = (j' << 8) | L[z]` where `j'` is the run number of `LF z` when `LF z` is a run start
  outside `I` (a link), else a terminal sentinel `0xFFFFFF << 8 | L[z]`. `r` entries.
- **Chains:** maximal link paths, walked from their starts (run starts with no incoming link),
  starts taken in row order, the order a pass over the run records produces them.

## Arms (one thread, pinned, warm maps)

Each arm does one dependent load and one byte store per step, with `k` lanes interleaved.

- **`R_k` (reference, `LF` on the `n`-entry array).** The inverse-BWT walk over `tt`: `k` lanes
  started at `k` equally spaced points of the walk from `orig_ptr` (found untimed), each emitting
  its segment's bytes at its own output offset. `n` steps per block.
- **`C_k` (chain walk on the compact array).** Each lane takes the next chain start, follows
  `sc` until the sentinel, storing each letter at the next output position, then takes the next
  start. Steps counted = links (chain-internal steps); chain switches are charged inside the arm.

`k ∈ {1, 4, 8}`. **Primary: `k = 4`** (the shipped walk's four lanes). Nine rounds, arms rotated
each round; every timed walk follows an untimed read of its own array (warm maps, as packed-pair
amendment 3). Per round, an arm's time is the sum over held-out blocks; reported value is the
median of nine. `κ_k = (t(C_k) / links) / (t(R_k) / n)`.

## Exactness (gate 0; any failure voids)

`R_1`'s output equals the inverse BWT computed independently through `F`/`FL`; `R_4`, `R_8` equal
`R_1`. Every chain's emitted letters equal a naive walk of `LF` on the full arrays from its start
until the next position is not a run start outside `I`. Every link is visited exactly once per
walk; link count per block reported beside the census's `F − F_C` (a structural count over all
run starts versus the census's per-reading count; reported, not gated).

**Spread (void condition):** if `R_4`'s max/min over the nine rounds exceeds 1.25, the run is VOID
and is retried once, the void kept.

## Decision rule (frozen, on `κ_4`)

- **ROOM-ALL:** `κ_4 < 0.174`. A compact step is cheap enough to charge all of `B_lin`; the
  Φ-copy route earns a paid constructor comparison against `OpenCells`.
- **ROOM-WALK:** `0.174 ≤ κ_4 < 0.62`. It earns one only if the scan and links fold into the
  run-record pass that already exists; that fold is the next question, not a result.
- **CLOSED:** `κ_4 ≥ 0.62`. The route is closed in operation units under table self-location
  with chain collapse; scoped STOP.

`κ_1` and `κ_8` are reported beside it and decide nothing.

**Caveat frozen in advance.** `D` counts an `LF` step at an `n`-entry array and an `OpenCells`
visit as one unit each. `OpenCells`' retained map is much smaller than `n` entries, so its visit
can be cheaper than `R`'s step; any ROOM here stays a lower bound until a paid comparison against
`OpenCells` itself.

## Prediction (before any timing)

The compact array (`r ≈ 65k` entries, about 260 KB) sits in this VM's 2 MiB L2; `tt` (3.6 MB)
does not. Chains are short (mean 4.5), so the chain-switch branch and the next-start load cost
roughly one extra step per chain. Guess: `κ_4 ≈ 0.45` (**ROOM-WALK**), with `κ_1` lower than
`κ_4` because one lane exposes the full L3 latency in `R_1`.

## Budget

Session VM only, about one hour of wall time; one retry on VOID. No i9 time, no queue entry.

## Amendment 1 (before any timing or count)

"Chain starts" means run starts with an outgoing link and no incoming link, i.e. paths of at
least one link. Run starts with neither link (zero-link paths) are not walked: there is no
successor to learn there, and the census's `B_lin` charges compact steps only for chain-internal
literals. Their number is reported (`singletons`). Lane segment starts for `R_k` are taken from
the single `n`-cycle of `LF` from `orig_ptr`; a block whose `LF` from `orig_ptr` is not one
`n`-cycle stops the run (assertion), it is not skipped.

## Outcome of the registered protocol: VOID twice (recorded before the rescue below)

Attempt 1: `R_4` spread 2.488 (VOID); attempt 2 (the one retry): 2.207 (VOID). Both kept
(`data/timing_summary_attempt{1,2}_void.txt`, per-block TSVs beside them). Exactness passed on
116/116 blocks in both. The registered rule therefore returns **no verdict**. The noise is on
the `n`-entry reference arm only (the compact arm's spread is 1.05-1.09): whole rounds of the
reference sweep slow by up to 2.5x, which is interference on this shared VM's memory hierarchy,
not a property of either walk. Diagnostic only (decides nothing): medians gave `κ_4` = 0.334 and
0.330.

## Rescue P (distinct protocol, frozen before it runs)

Cause addressed: an arm sweeps all 116 blocks before the next arm runs, so a burst of
interference lands on one arm. **Change: block-paired timing.** In each round, each block runs all
six arms back to back (order rotated by round and block), so `R_k` and `C_k` of a block are
timed within milliseconds of each other.

- 15 rounds. Round value `κ_k(round) = (Σ_blocks C_k / links) / (Σ_blocks R_k / n)`.
- **Primary:** `κ_4` = median of the 15 round values. Same decision bands as above.
- **Void:** max/min of the 15 round values of `κ_4` above 1.25 voids the rescue (no retry);
  the registered protocol's arm spreads are still reported.
- Also reported, deciding nothing: `κ` with `R` at its per-round minimum over the 15 rounds (the
  least-interfered reference, the conservative direction for ROOM-ALL).

Standing: a rescue after two voids, so its verdict is weaker than a first-attempt verdict and is
stated as such.

## Outcome of rescue P: VOID (recorded before rescue Q)

Round `κ_4` spread 2.205 (VOID, no retry); exact on 116/116. Pairing did not remove the noise
because it is not a burst on one arm: only the `n`-entry reference slows (rounds at up to 2.3x),
while the L2-resident compact arm stays within 1.05 throughout. Least-interfered rounds gave
round `κ_4` 0.46-0.48 (`κ_4` with `R` at its minimum 0.491); `κ_8` 0.65-0.69. Decides nothing.

## Rescue Q (distinct question and unit, frozen before it runs)

Two things change. (1) **The unit.** The 0.130 `n` threshold is `OpenCells`' retained visits,
so the comparison that decides whether the route can undercut `OpenCells` prices a compact step
against an `OpenCells` visit, not against an `n`-entry `LF` step. (2) **Stability.** `OpenCells`'
per-block retained map is L2-resident on this VM, like the compact array, so the ratio avoids the
memory-hierarchy interference that voided three runs.

- New arm `O_4`: `OpenCells`' shipped four-lane walk (`walk_perm`) on its retained map, research
  copy from `decoder-composition--packed-pair-walk-l3` (`open1.rs`, `open2.rs` byte-identical at
  `b292ca46`, constructed untimed with `Open1Kernel::construct`, limit 16), warm edges, as that
  probe's `ctrl4`. Its output must equal the block's inverse BWT (gate 0).
- Block-paired, rotated, 15 rounds, arms `O_4`, `C_1`, `C_4`, `C_8` only.
- `κ_O(round) = (Σ C_4 / links) / (Σ O_4 / visits)`, `visits = Σ m` (the retained rows walked).
  **Primary:** median of 15. Void: max/min of the 15 round values above 1.25 (no retry).
- **Bands (same algebra, in `OpenCells`-visit units):** ROOM-ALL `κ_O < 0.174`; ROOM-WALK
  `0.174 ≤ κ_O < 0.62`; **CLOSED** `κ_O ≥ 0.62`. Every other term of `D_C` is charged at one
  `OpenCells` visit, though it is an `n`-entry `LF` step or a table access, which is optimistic
  for the Φ route: so CLOSED here is decisive and ROOM stays a lower bound.

Prediction: the packed-pair probe measured `ctrl4` at 3.95 ns per visit on a sibling VM; compact
steps ran 2.4-2.7 ns per link here, so `κ_O ≈ 0.65`: **CLOSED, narrowly**.
