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
## Results

Reproduce with `python3 -I research/synthesis/walk-oracle-exchange-rate/check.py` from the repository root (standard library, under a second). It reads the files of section 2, checks that every constant quoted from prose occurs verbatim in its source, and prints `report.txt`; `--check` compares. The frozen rules were applied once, to the output below.

### 1. One exchange rate (ONE-RATE)

`N` = 106,270,324 Open walk steps on Wikidata x4, which is exactly the supplied code store (425,081,296 bytes = 4 N). The residual table has 30,074,428 steps, so it removes 76,195,896 (71.7%).

| cell (same run, same machine) | Open walk per step `s` | saving | rate per step | rate / `s` |
|---|---:|---:|---:|---:|
| `SCa` against `SC`: codes and order supplied (de-chained) | 4.915 ns | 128.00 ms | 1.204 ns | 0.245 |
| `SCMa0` against `SCM`: the same, lent, no copy (de-chained) | 5.105 ns | 163.20 ms | 1.536 ns | 0.301 |
| residual table against Open's (removed) | 4.742 ns | 127.12 ms | 1.668 ns | 0.352 |

Max/min of the normalised rates is 1.436, inside the frozen 1.5: **ONE-RATE**. With the edge copy included the rates are 0.194, 0.351 and 0.395; `SCa`'s fall because its supplied store is copied (the 425 MB scratch copy that the copy-free run removed), and the other two rise because their arms copy less.

**Reading.** Three oracles that supply different information (425 MB of codes in traversal order; the same lent in place; a coarser table of return words) have one consequence: each dependent step of Open's walk that is no longer exposed is worth about **0.25–0.35 of a walk visit**, about 1.2–1.7 ns on this cell. Removing a step entirely (the residual table) is worth only about 1.1–1.4 times de-chaining it: the residual's shorter walk pays most of its non-dependent step overhead back in a 7× larger dictionary and more `LONG` copies (`interval-cut-emitter-consumer`).

### 2. The reformulation and its first consequence (PREDICTS)

The specification "deliver the traversal order" reformulates to "make ΔD dependent steps unexposed", priced at about 0.3 of a visit each, whatever representation does it. Its first consequence is a cross-prediction between independent receipts. From the supplied-code oracle alone and the residual's step count:

| prediction of the residual table's saving | ms | measured 127.12 ms |
|---|---:|---:|
| `λ(SCMa0) × ΔN` | 117.01 | +8.6% |
| `λ(SCa) × ΔN` | 91.78 | +38.5% |

The measurement is within 8.6% of the copy-free prediction: **PREDICTS**. The interval-cut residual table's consumer saving, measured on the i9 on 7 December, is what supplying codes would have given on its removed steps. Its value lies in the dependent steps it removes, not in the derived BWT as an object, and any other representation that removes the same steps has the same consumer value, to this precision.

### 3. What can pay it (every priced random-access currency is SUB-ITEM ONLY)

`r_max` = 0.352 of a visit per removed step. A construction that keeps Open's construction and adds acquisition must therefore spend at most that much per step it removes.

| currency (same-host ratio to a four-lane walk visit) | cost per item | items per removed step it can afford |
|---|---:|---:|
| a dependent walk visit | 1.000 | 0.352 |
| an independent gather round (dead-end row 25; VM, same host as its walk) | 1.000–1.184 | 0.297–0.352 |
| Open's construction per kept row (i9, 660.9 µs over 114,023 rows = 5.80 ns) | 1.222 | 0.288 |
| streamed pass item, stable-partition append, word byte | unpriced on the i9 | — |

No random-access currency priced on master can pay item for item: an acquisition that spends one gather, visit or Open-rate construction item per step it removes loses 2.8–3.5× on this cell. Acquisition must touch fewer than about one item in three of the steps it removes, or be streamed and cheap.

The clock-fibre wavefront (#2845), as an addition to Open's full construction, spends per removed step 0.155 non-sequential line fetches, 0.688 piece visits, 0.846 appends and 1.069 word bytes (held-out). Pricing its fetches at one visit uses 44% of `r_max`, which leaves at most **0.076 of a visit (about 0.36 ns) per streamed item**. That is the additive bar. The replacement accounting of #2851 (the builder displaces Open's construction on the cut: about 8.2–10.8 ns per piece within C0 + g = 812.1 µs per block) is a different and more generous contract, and it remains the one for `interval-cut-wavefront-builder`. The two agree that the jumps must stay rare.

### 4. Wall (CONDITIONAL)

| pair (same run) | wall saved | summed walk + copy saved | κ |
|---|---:|---:|---:|
| `SCa` against `SC` (scanning and construction ideal) | 10.83 ms | 110.20 ms | 0.098 |
| `SCMa0` against `SCM` (scanning, construction, MTF/RLE2 ideal) | 25.12 ms | 207.20 ms | 0.121 |
| residual against Open (real scanning and MTF; construction replayed) | 1.72 ms (paired 1.28) | 152.61 ms | 0.011 (0.008) |

With scanning real, a summed-walk saving reaches the wall at about one tenth of the rate it does with scanning ideal: **CONDITIONAL**. The walk-side specification has a wall value only after the scanner leaves the critical path. In composition terms, the order in which consequences are acquired matters: S before the walk.

### What this changes in the programme's picture

- **One specification, not three.** Supplied codes, supplied order and the interval-cut residual are one consequence, ΔD, at one price on this cell (0.25–0.35 visit per step), cross-validated to 8.6%. New walk-side representations report ΔD and are valued by it before any timing. That is the paper estimate the programme standard asks of a bridge, made numerical.
- **The information is not the point.** The 425 MB code oracle and the residual table carry very different information and buy the same thing. Reformulations should aim at exposed dependent steps, not at reproducing any oracle's information.
- **Satisfaction by random access is closed on this cell.** Any construction that pays one gather, visit or construction item per removed step loses about 3×. What remains is acquisition at under a third of an item per removed step: a by-product of work already paid, or streamed passes at under about 0.36 ns per item as an addition (or within #2851's replacement budget).
- **The wall value waits on scanning.** At 10T with real scanning the walk-side consequence reaches the wall at κ ≈ 0.01.

### Caveats

- One machine, one concurrency (10T unpinned). #2853 predicts the rate moves with cache per decoder; this record says nothing about 4 to 9 active decoders. Draft A's representation-under-contention test and #2853's kernel grid are the measurements that would move it.
- The rates are ratios of medians of summed worker time across different runs and host states (s ranges over 4.74–5.11 ns), not marginal per-step costs. The 1.5 and ±25% thresholds were frozen before computing.
- The gather ratio comes from a VM (dead-end row 25, same host as its walk); Open's construction ratio is i9. Streamed-item costs on the i9 are unpriced, so the wavefront's bar is a bound to meet, not a verdict on it.
- `SCMa0` and `SCa` keep every step and its word copy, so their rate isolates exposure; the residual also changes words. The agreement in section 2 is empirical, not a theorem.

### Handoff

No engineering claim is opened: no bridge passed a paper estimate here. Two numbers are now available to every walk-side investigation: **0.30 ± 0.05 of a visit per removed dependent step** as its consumer value on the i9 10T cell, and **κ ≈ 0.1 / 0.01** for converting summed walk time to wall with scanning ideal / real. `interval-cut-wavefront-builder` should report its streamed-item cost on the i9 against 0.36 ns (additive) and #2851's per-piece budget (replacement).
