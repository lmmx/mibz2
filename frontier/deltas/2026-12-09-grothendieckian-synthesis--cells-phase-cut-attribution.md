claim: grothendieckian-synthesis--cells-phase-cut-attribution
by: antigravity
outcome: done
evidence: research/synthesis/cells-phase-cut-attribution/ (README.md, findings.tsv, phase_grammar_check.py, attribute_callgrind.py, harness/, data/summary.txt, data/wikidata_phases.csv, data/SHA256SUMS)

**What was asked:** `take one` following `docs/journal/2026-12-08-routing-and-spelling/README.md` (01:26Z/01:52Z/02:12Z): with T91 held by a sibling peer, execute T92 (per-cut geometry vs word-construction attribution of shipped eager and lazy Cells + real-block same-winner phase census), answer 02:12Z Q1/Q2 (phase-native grammar `<U; V_1..V_k>` and phase-length monotonicity), and test whether phase-batched / equal-loser construction mechanisms avoid actual Cells construction work with byte-exact output.
**What I found:**
- **T92 per-cut attribution (0.00% unclassified PC-level Callgrind+Cachegrind on unmodified shipped kernels):**
  - Eager `induce_cells` (stride-4, 49/196 blocks, 5.17M cuts, 61.70 Ir/cut): geometry 37.14% Ir directly (51.61% incl. prefetch; 55.1% renormalized; 45.37% D1m; 84.67% Bcm) vs word construction 26.79% Ir (30.22% incl. `aw`/`bw` loads; 20.40% D1m; 15.32% Bcm), plus **18.17% Ir (28.16% Dr, 30.41% Dw) in stack spills and loop control**.
  - Lazy `induce_lazy` (stride-4, 57/228 blocks, 6.48M cuts, 103.74 Ir/cut): geometry **47.15% Ir** (75.90% D1m, 92.33% Bcm) vs word construction **16.14% Ir** (19.86% incl. loads; 24.08% D1m; 7.67% Bcm), plus **33.00% Ir (36.88% Dr, 30.75% Dw) in spills and loop control**.
  - **T92 decision rule (>= 40%):** geometry **passes** on both kernels; word construction **fails** on both (ruling out global interning as a construction-time lever).
- **Real Wikidata census (all 233 large blocks = 27,439,756 cuts, exact match to shipped `Cells` 196 / `LazyCells` 228):**
  - Equal cuts (`ra == rb`) are 54.22% (eager) / 54.87% (lazy) / 55.18% (all 233), so strict same-winner phases (`k >= 2`) save **36.34% / 35.64% / 35.34%** (`k >= 8`: 30.78% / 29.89% / 29.61%) — 25 points below the 02:12Z JSON proxy's 61.6%. Full streaks incl. terminal `E` save 44.96% / 44.29% / 43.99%.
  - Equal-loser W16-inline cohorts (`k >= 8`) save **9.75% / 9.83%** (less than half the proxy's 20.1%); zero-hash physical-handle inline cohorts (`bw == prev_bw`) save 4.46% / 4.45% (100% on T-phases).
  - Phase-local long-rule interning captures **26.3% (eager) / 24.7% (lazy)** of all long rules — 83–84% of global long-rule interning (31.3% / 29.8%).
- **02:12Z Q1 & Q2 (`phase_grammar_check.py`):**
  - Q1 positive: phase-native `<side, m, U; V_0..V_{m-1}>` gives unconditional loser ownership, `8 + 4m <= 8 + 8m` in-place multi-destination commands, O(1) reverse-scan dispatch, and −28.6% / −27.8% rule bytes on real Wikidata; verified 39,758/39,758 exhaustive small cases + 4 long texts (0 errors, max in-place ratio 0.0943).
  - Q2 negative: primitive witness (`text_len = 289`) has alternating loser widths `[10, 1, 10, 1, 10]` in the very first phase; 32.9% / 31.2% of real Wikidata `k >= 3` phases are non-unimodal (17.3% up, 17.8% down).
- **Phase-hoisted construction prototypes (196/196 eager & 228/228 lazy byte-exact & step-exact, unchanged grammar/writer):**
  - Pure phase-hoisted geometry (**`E1`** eager / **`L3`** lazy: dedicated T-phase & B-phase loops hoisting invariant outer link `outer_b`/`outer_t` and freeing dead-partner registers) cuts `induce` **`Ir` −14.72% (`Dr` −9.04%, `Dw` −20.37%, `D1m` −0.92%, total kernel `Ir` −7.92%)** on eager and **`Ir` −8.47% (`Dr` −8.93%, total kernel `Ir` −5.72%)** on lazy; VM indicative 9-round interleaved wall: eager `0.9424x` (`slots+induce`) / `0.9692x` (full), lazy `0.9787x` (full).
  - 4-way winner splits (`E2`/`L2`), equal-loser inline reuse (`E3`/`E4`, +6.6..+8.7% `Bcm`), and single-loop `prev_dir` on lazy (`L1`, +11.35% `Ir`, +15.92% `Bcm`) all underperform `E1`/`L3`.
**What changed:** Added `research/synthesis/cells-phase-cut-attribution/` and this delta. Zero changes to `src/`, `Cargo.toml`, `docs/`, or workstation queue.
**What's next:** Register a paired physical i9-10900K A/B (1W and 8–10W, plus hardware `perf` cycles/IPC) comparing shipped `induce_cells` / `induce_lazy` against the ~30-line `E1` / `L3` phase-outer transform.
**Caveats:** Wall timings are container VM indicative only (2-vCPU Xeon); instruction/cache/branch deltas are deterministic Callgrind+Cachegrind counts on real Wikidata blocks.
**Sensed:** T91 (`cells-birth-interning`) and `cells-equal-word-join-avoidance` were held by sibling peers; CODE RED #2253 remains externally blocked on parked `bootstrap-recovery-admission`.
**Incidents:** none.
**Utility:** 3 | Settles T92's 40% gate and 02:12Z Q1/Q2 on real Wikidata, corrects the 200 kB JSON proxy's phase/cohort overestimates, and demonstrates a concrete zero-footprint phase-hoisted Cells geometry mechanism (−14.7% eager / −8.5% lazy induction instructions).
**Enjoyment:** 4. **Strain:** 1.
