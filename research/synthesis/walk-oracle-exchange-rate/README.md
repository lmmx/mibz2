# Oracles as specifications for the walk: one exchange rate, and what can pay it

- **Investigation:** `grothendieckian-synthesis--walk-oracle-exchange-rate`
- **Mechanism:** `walk-oracle-exchange-rate`
- **Lead:** "Oracles as specifications" (draft B of `docs/journal/2026-12-08-harnessing-the-convergence.md`, #2849/#2851; integration PR #2852), with the owner's refinement that a specification may be **reformulated**: obtain the computational consequence without the information the oracle supplies.
- **Frozen protocol base:** `origin/master` `27670adc72683c2f86dd560454e96cb590f40ced`. Frozen before the checker was written. The only numbers read before freezing were the medians quoted in the sources listed in section 2, to choose the question.

---

## Frozen protocol

### 1. Question

Three oracles on master change what Open's four-lane walk has to do, on the same i9 cell (Wikidata x4, 10T unpinned, 932 Open-route blocks):

- **codes and segment order supplied** (`SCa`), in the oracle-crossing composition run;
- **codes and order supplied, lent without the scratch copy** (`SCMa0`), in the copy-free run;
- **the interval-cut residual table** in place of Open's table (`residual`), in the i9 consumer replication.

Each is usually read as "information X would save Y". Read as a specification, each says *what a construction must deliver*. This investigation asks whether the three specifications are one specification in disguise:

1. **Exchange rate.** Expressed per dependent walk step (de-chained or removed), do the three savings give one rate, as a fraction of the same run's cost per Open walk step?
2. **Reformulation.** If they do, the specification "deliver traversal order (or a coarser table)" becomes a representation-independent price per step. Its first consequence is tested by cross-prediction: the de-chaining rate measured with supplied codes predicts the residual table's saving from its removed-step count alone.
3. **Satisfaction.** Can any acquisition currency priced on master (dependent visits, independent gathers, Open's construction per kept row, the clock-fibre wavefront's items) pay that price, item for item? Which currencies remain admissible, and at what items per removed step?
4. **Wall.** In which cell does the walk-side consequence reach wall time, measured as wall ms per summed worker ms, without assuming a worker count?

### 2. Material (exact paths, at the base)

- `research/composition-probes/oracle-crossing-composition/findings.tsv`: `SC`, `SCa`, `SCM` medians, summed walk and summed edge copy (bundle sha256 `0595dab4…16e3`).
- `research/composition-probes/oracle-crossing-composition/nocopy/findings.tsv`: `SCM`, `SCMa`, `SCMa0` (bundle sha256 `cf48dc69…291a`), including `edge_copy_bytes` = 425,081,296.
- `research/synthesis/interval-cut-consumer-i9/README.md`, results table: summed walk 503.89 / 376.77 ms, edge copy 35.32 / 9.83 ms, wall 152.99 / 151.27 ms, paired wall difference 1.28 ms, C0 = 660.9 µs per block, 932 blocks.
- `research/synthesis/interval-cut-emitter-consumer/data/consumer-{heldout,train}.tsv`: per block, Open's edges `m` on `L` and the residual's on `D:GF:1:4`, all 233 blocks (x4 = 4 copies).
- `docs/journal/2026-11-24-algorithm-level/computational-permutation-structure/results.md` (dead-end row 25): an independent-gather round at 4.9–5.8 ns per row against 4.9 ns per four-lane walk visit, **same VM**.
- `research/synthesis/clock-fibre-wavefront/README.md`: held-out piece visits, non-sequential record lines, appends, word bytes, and Δ = 9,742,899 displaced visits.

### 3. Definitions (frozen)

- `N` = Open's walk steps on Wikidata x4 = 4 × Σ `m` over the 233 `L` rows. Check: `N × 4` bytes must equal `edge_copy_bytes` (the supplied code store is one u32 per step).
- `N_D` = 4 × Σ `m` over the 233 `D:GF:1:4` rows. Removed steps `ΔN = N − N_D`.
- Per-run step cost `s = E_open / N`, with `E_open` the run's own Open-arm summed walk.
- De-chaining rate `λ = (E_open − E_supplied) / N` for `SCa` (against `SC`) and `SCMa0` (against `SCM`). Removal rate `ρ = (E_A − E_B) / ΔN` for the residual table.
- Normalised rates `λ/s`, `ρ/s`: the share of a walk visit that a de-chained or removed step is worth.
- **Total-cost variants** (reported alongside): the same with summed walk plus summed edge copy, since the copy is an oracle-delivery artefact that differs between arms.
- Wall conversion `κ = Δwall / Δ(summed walk + edge copy)` per pair of arms in the same run.

### 4. Decision rules (frozen; applied once)

1. **Exchange rate:** **ONE-RATE** if the three normalised rates (walk-only) have max/min ≤ 1.5; otherwise **NO-COMMON-RATE** (the specifications stay separate).
2. **Cross-prediction (only under ONE-RATE):** predict the residual table's saving as `λ_SCMa0 × ΔN` and, separately, `λ_SCa × ΔN`. **PREDICTS** if the measured saving lies within ±25% of either prediction, or between them; otherwise **DOES-NOT-PREDICT**.
3. **Satisfaction:** let `r_max` = the largest normalised walk-only rate. A currency costing `c` walk visits per item (same-host ratio) is **ITEM-ADMISSIBLE** if `c ≤ r_max` (one item per removed step can pay); otherwise it is admissible only at ≤ `r_max / c` items per removed step, stated as a number. Currencies without a same-host ratio on master are reported as **UNPRICED**, not converted.
4. **Wall:** **CONDITIONAL** if `κ` in the real-scanning cell (residual against Open) is below one quarter of the smallest `κ` among the ideal-scanning cells (`SCa`, `SCMa0`); otherwise **UNCONDITIONAL**.

### 5. Standing and scope

All inputs are recorded medians on master; no new timing. The cell is one machine and one concurrency (10T unpinned; about 3.7 active decoders per `docs/journal/2026-12-08-the-disorder-is-paid-somewhere.md`). #2853 predicts that rates move with cache per decoder; nothing here claims they hold at other concurrency. The rates are medians of summed worker time, not marginal costs measured per step.

### 6. Budget

Two active hours, local CPU, Python standard library. No `src/`, `bench/` or queue changes.

---

<!-- RESULTS BELOW THE FROZEN PROTOCOL -->
