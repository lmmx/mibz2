# Registration: can the Φ-copy scheme locate its own copy sources?

Investigation `decoder-composition--phi-copy-route-location` (mechanism `phi-copy-self-location`,
across `permutation-product-discovery`). Draws on `permutation-product-discovery--phi-copy-spelling`
(#2749, record `research/permutation-product-probes/phi-copy-spelling/INVESTIGATION.md` at
`aec91bad`). Frozen before any count is computed. Counts only; nothing timed.

## Question

#2749 proved that reading an `L_D` run head's return word backwards along `LF`, copying from the
SA-predecessor row while the `L` letters agree, needs literals exactly at the `L`-run starts
(`N_pred = r = 0.0719 n` held-out). It left the **copy-route location cost** uncharged: after a
literal the new source row is `z_{p+1} − 1`, and the scheme must know where that row's reading
lies. #2749 priced that as the full run-boundary certificate (Φ at the `r` run starts, 1.68 `r`
induction steps, 0.121 `n`), which puts the route at 0.220 `n` against `OpenCells`' 0.130 `n`.

The question here is whether the scheme needs that certificate at all. If position `p` is a
literal (`L[z_p] ≠ L[z_p − 1]`), then `z_{p+1} = LF z_p` and its predecessor is
`z_{p+1} − 1 = LF w`, where `w` is the last row above `z_p` carrying `L[z_p]` (or, if none, the last
row of the largest smaller letter): always an `L`-run **end**. And at every literal the
predecessor `z_p − 1` is a run end whose location the scheme already knows, because it is the row
being copied from. So each literal can **write** the location of one run end into an `r`-entry
table, and each later post-literal stretch can **read** its source from that table. If the
writes come before the reads, the scheme locates every copy source without any suffix-array
sample. The census measures whether they do, and what breaking the cycles costs.

## Model (exact, per admitted block; `I = I(top_3gram)` and heads as in #2749)

Every row on an `LF` cycle meeting `I` has a location `loc(z) = (y, j)`: the `I` row `y` whose return
contains it, at offset `j`. A non-head `y`'s rows are its head's rows shifted by `y − head(y)` (chain
first-hit theorem). Each head `x` resolves positions `p = 0 .. ret(x) − 1`, row `z_0 = x` known.

- **Literal step** (position `p` literal): `z_{p+1} = LF z_p`, one dependent `LF` step (`F`).
- **Copy step** (position `p` not literal): `z_{p+1}` = the row at `loc(z_p − 1)` advanced by one,
  plus one. It requires the predecessor location to be **known** (state `K`) and the source
  reading resolved: `head(y)` has resolved offset `j + 1` (or is complete, if `j + 1 = ret(y)`,
  where the source passes into the next `I` row). Copied positions are counted (`C`), not
  charged as dependent steps; they are independent row reads and letter compares.
- **`K` after a step:** at `p = 0`, `K` iff `x − 1 ∈ I`. After a copy, `K` carries. After a literal
  step, `K` iff `z_{p+1} − 1 ∈ I`, or the table holds `w` (`LF w = z_{p+1} − 1`): one **lookup**
  (`T`). After a walk step (below), `K` carries if it was known, else `K` iff `z_{p+1} − 1 ∈ I`.
- **Write:** at a literal with `K` and `z_p ≥ 1`, `table[z_p − 1] = loc(z_p − 1)` (`W`, stores).
- **Waiting:** a non-literal position without `K` right after a literal waits for `table[w]`; one
  with `K` waits for its source reading. A literal position never waits (it proceeds and skips its
  write if it lacks `K`). A non-literal position without `K` and without a pending `w` (after a
  walk) walks immediately: **orphan walk** (`O`, one `LF` step).
- **Deadlock:** when no head can advance, the waiting head with the smallest row index takes one
  walk step (`S`, one `LF` step), and propagation resumes. Worklist order is FIFO, seeded with
  heads in row order.

Dependent operations `D = F + T + S + O`. Every copy is checked against the ground-truth walk
(`z_{p+1}` equals the source row plus one) and every table entry against `loc`; any mismatch, or a
head that never completes, voids the census.

## Quantities (held-out totals and per block)

`D`, `F`, `T`, `S`, `O`, `W`, `C` and deadlocks, plus the parity pins. Every advance is exactly one
of literal, copy or walk step, so `F + C + S + O = C_word − r_D` (asserted).

**Parity (void condition):** `Σ r_D = 741,399` and `C_word = 34,522,200` on the 116 held-out
blocks (#2749's pins). Literal positions counted by the simulation must equal
#2749's `N_pred = 7,508,693`.

Corpus and admission identical to #2749: `wikidata.bz2` SHA-256 `82f65ace…9915`, 233 admitted
blocks, held-out = last 116, `n = 104,398,845`; `open_core.rs` byte-identical.

**Exhaustive check (before the census):** the simulation runs on every column over `{a,b}`,
`n ≤ 12`, and `{a,b,c}`, `n ≤ 8`, with the same assertions; every head must complete.

## Decision rule (frozen)

- **SELF-LOCATES (ROOM, lower bound only):** `D < 0.130 n` (13.57M). The scheme names and locates
  run-head spellings without the certificate in fewer dependent operations than `OpenCells`' pair
  updates. Uncharged: the head-detection pass (cited `Σ(h+1)` = 0.105 `n` steps, which copying
  turns into independent compares, reported as such), the copied positions `C`, derived-letter
  ranking, and the table's `r` entries of memory.
- **OVER (scoped to this policy):** `D ≥ 0.130 n`. Recorded as a scoped failure of table
  self-location under the registered greedy deadlock policy, with `S` and the deadlock count as
  the size of the cycle problem; not a STOP for copy location in general.

Also reported, not decided on: `S + O` against the certificate's 0.121 `n` (how much of the
certificate the cycles actually need), `T` against #2749's 0.0226 `n` copy stretches, and the per
block distribution.

## Addendum (frozen after arm A's result, before any arm-B count): rescue B

Arm A (the policy above) returned OVER: `D = 0.1590 n`, with orphan walks `O = 0.0636 n` the
largest charged term after `F` and only 1,606,473 of `r` table writes made. A deadlock walk of a
table-blocked head loses its location for good, so the head orphan-walks to its next literal and
skips that literal's write, which starves the table further. Rescue B changes one thing, the
deadlock choice: walk the smallest-row **source-blocked** head (its location carries, so it loses
nothing) if any exists; only otherwise the smallest-row table-blocked head. Everything else,
the assertions and the decision rule (`D < 0.130 n` SELF-LOCATES, else OVER) are unchanged.
Arm A's verdict stands whatever B returns; B answers whether the overshoot was the policy.

## Addendum 2 (after arm B's result; diagnostic only, decides nothing)

Arm B returned OVER (`D = 0.1726 n`). One post-hoc diagnostic, reported and not decided on: the
same simulation with every run end's location supplied before the start (the certificate in
`I`-relative coordinates, free). Its `D = F + T` separates the scheme's lookup cost from the
cost of its write/read cycles (`S + O`).

## Addendum 3: model correction (found reading the oracle diagnostic, before any corrected count)

The registered model writes the table only for run ends outside `I` but, after a literal step,
reads it for every run end `w`. When `w ∈ I`, `LF w` sits at `(w, 1)` by definition, so the
location is known without any table; under the registered model such a head waits for a write
that never comes and is resolved only by a deadlock walk. Arms A, B and the diagnostic keep
their registered results and verdicts. Corrected arms A2, B2 and oracle2 change only this rule
(no lookup is charged for it), under the same decision rule; they are reported beside, not
instead of, the frozen ones.
