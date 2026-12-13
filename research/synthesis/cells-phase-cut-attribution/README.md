# Cells Per-Cut Cost Attribution, Real-Block Phase Census, and Phase-Hoisted Geometry (T92 & 02:12Z Construction Follow-Through)

- **Investigation:** `grothendieckian-synthesis--cells-phase-cut-attribution`
- **Mechanism:** `cells-phase-geometry-vs-word-attribution`
- **Base commit:** `5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
- **Draws on:**
  - `docs/journal/2026-12-08-routing-and-spelling/README.md` (01:26Z, 01:52Z, 02:12Z; task T92)
  - `docs/journal/2026-12-08-exchange/0212-claude.md` & `0212-chatgpt.md`
  - `src/cells.rs`, `src/cells_lazy.rs`, `src/cells_lazy_induce.rs`, `src/cells_owned.rs`
- **Data & digests:** `data/summary.txt`, `data/wikidata_phases.csv`, `data/SHA256SUMS`

---

## Executive Summary & T92 Gate Verdict

1. **T92 per-cut cost attribution (unmodified shipped kernels, PC-level Callgrind+Cachegrind via `addr2line -i` + `objdump`, 0.00% unclassified):**
   - **Shipped eager `induce_cells`** (stride-4: 49/196 admitted Wikidata blocks, 5,173,263 cuts, `61.70 Ir/cut`):
     - **Geometry (front + branch/width + relink/stores):** **37.14% Ir** directly (`22.92 Ir/cut`), **45.37% D1m**, **84.67% Bcm** — plus **14.47% Ir** (`34.23% D1m`) in `ahead!`/`ahead_bottom!` prefetch = **51.61% Ir / 79.60% D1m**. Renormalized directly against word construction, geometry is **55.1%**.
     - **Word construction:** **26.79% Ir** build-only (**30.22% Ir** including `aw`/`bw` loads), **20.40% D1m**, **15.32% Bcm** — **below 40%**.
     - **Stack spills & loop control (`:0`):** **18.17% Ir** (`11.21 Ir/cut`), **28.16% of all `Dr`**, and **30.41% of all `Dw`**.
   - **Shipped lazy `induce_lazy`** (stride-4: 57/228 admitted Wikidata blocks, 6,484,802 cuts, `103.74 Ir/cut`):
     - **Geometry (front/stream/pool + branch/width + relink/stores):** **47.15% Ir** (`48.91 Ir/cut`, **above 40%**), **75.90% D1m**, **92.33% Bcm**.
     - **Word construction:** **16.14% Ir** build-only (**19.86% Ir** including `aw`/`bw` loads), **24.08% D1m**, **7.67% Bcm** — **less than half of 40%**.
     - **Stack spills & loop control (`:0`):** **33.00% Ir** (`34.23 Ir/cut`), **36.88% of all `Dr`**, and **30.75% of all `Dw`**.
   - **T92 frozen decision rule** (*prototype phase-batched geometry only if geometry ≥ 40%; global interning only if word construction ≥ 40%*):
     - **Geometry PASSES** cleanly (especially on lazy at 47.2% Ir / 75.9% D1m / 92.3% Bcm, and on eager at 51.6% incl. prefetch / 55.1% renormalized / 84.7% Bcm).
     - **Word construction FAILS** on both kernels (16.1–19.9% lazy, 26.8–30.2% eager): global interning is **not** justified as a construction-time lever.

2. **Real Wikidata same-winner phase & equal-loser cohort census (all 233 large blocks vs 02:12Z 200 kB JSON proxy):**
   - Exact step-for-step match with shipped `Cells` (196 eager = 20,456,299 cuts), `LazyCells` (228 lazy = 26,292,727 cuts), and the historical 233-large-block cohort (27,439,756 cuts; 8,176,313 long rules; 19,263,443 short products; frozen `w00#1` = 899,931 rows / 51,184 letters / 92,570 cuts).
   - **Equal cuts (`ra == rb`) are 54.22% (eager) / 54.87% (lazy) / 55.18% (all 233)** on real Wikidata. Strict same-winner phases (`k ≥ 2`) therefore save **36.34% / 35.64% / 35.34%** of cuts (`k ≥ 8`: **30.78% / 29.89% / 29.61%**) — ~25 percentage points lower than the 02:12Z JSON proxy (61.6%). Including the terminal `E` cut continuing the same winner (`T^{k-1}E` / `B^{k-1}E`), full streaks save **44.96% / 44.29% / 43.99%**.
   - **Equal-loser cohorts (`k ≥ 8`, `|UV| ≤ 16`)** save **9.75% (eager) / 9.83% (lazy)** on real Wikidata — less than half the 02:12Z proxy (20.1%). Zero-hash raw physical-handle equal-loser inline cohorts (`bw == prev_bw`) save **4.46% / 4.45%** (100% on `T`-phases, 0% on `B`-phases).
   - **Per-phase vs global long-rule interning:** On real Wikidata, a phase-local table (reset every phase) eliminates **26.3% (eager) / 24.7% (lazy)** of all long rules — **83–84% of global long-rule interning's 31.3% / 29.8%**.

3. **02:12Z Claude Q1 & Q2 settled (`phase_grammar_check.py`):**
   - **Q1 (Phase-native grammar `⟨side, m, U; V_0..V_{m-1}⟩`):** Exact one-scan writer extends cleanly. Every long loser `V_j` in a strict phase is exhausted at cut `j` and therefore **unconditionally owned** (zero later-use check). Long winner `U` is owned by entry `m − 1` iff `U != u_later` (next rule on same side), else all `m` uses emit one multi-destination command `(U, dsts[0..m])` occupying at most **`8 + 4m ≤ 8 + 8m` bytes** — strictly fitting in-place inside the consumed phase record. Across real Wikidata, **64.10% (eager) / 62.52% (lazy)** of all long rules lie in strict phases, removing **57.19% / 55.52%** of redundant 8 B `U`-slots (**28.60% / 27.76%** of rule-array bytes). Verified **39,758/39,758 exhaustive small cases** (binary to `n=10`, ternary to `n=7`, every primary row; 5,186 full-period) + 4 long structured cases with **0 mismatches, 0 ownership violations, max in-place ratio 0.0943 ≤ 1.0**.
   - **Q2 (Computing phase length `k` without reading `k` widths):** **No.** Constructive primitive-text witness (`text_len = 289`) produces alternating loser widths `[10, 1, 10, 1, 10]` in the very first phase; on real Wikidata `k ≥ 3` phases, **32.9% (eager) / 31.2% (lazy)** are not even unimodal, with symmetric up/down transitions (**17.3% up, 17.8% down**, 64.9% equal). Reading `k` widths is unavoidable without an auxiliary dynamic tree.

4. **Phase-hoisted geometry prototypes in actual W16 Cells (`E0..E4` eager, `L0..L3` lazy) — positive construction-work avoidance:**
   - **100% byte-exact and step-exact** against shipped `Cells` (196/196 eager blocks) and `LazyCells` (228/228 lazy blocks), with **unchanged grammar, unchanged one-scan writer, and zero extra working set**.
   - **Winning mechanism — pure phase-hoisted geometry (`E1` on eager, `L3` on lazy):** splits the unified loop into dedicated `T`-phase (`ra > rb`) and `B`-phase (`rb > ra`) inner loops, hoisting the invariant outer link (`outer_b = rd32(bb, bs)` on `T`-phases; `outer_t = rd32(base, ts)` on `B`-phases) and flushing it once on phase exit. This simultaneously eliminates `rd32 + wr32` on 36–45% of cuts **and** frees the dead-partner registers (`na/fa` during `T`-phases, `nb/fb` during `B`-phases), directly cutting the stack spills uncovered by T92:
     - **Eager `E1_phase_outer` vs `E0_control`** (stride-8 Callgrind, 25/196 blocks, 2,645,534 cuts): **`induce` `Ir` −14.72%** (`65.03 → 55.46 Ir/cut`), **`Dr` −9.04%**, **`Dw` −20.37%**, **`D1m` −0.92%**, `Bcm` +1.00%, **total kernel `Ir` −7.92%**; VM indicative wall (196 blocks, 9 interleaved rounds): **`0.9424×` (`slots+induce`) / `0.9692×` (full)**.
     - **Lazy `L3_phase_outer` vs `L0_control`** (stride-8 Callgrind, 29/228 blocks, 3,148,271 cuts): **`induce` `Ir` −8.47%** (`104.08 → 95.27 Ir/cut`), **`Dr` −8.93%**, `Dw` +12.86%, `D1m` +0.08%, `Bcm` +0.53%, **total kernel `Ir` −5.72%**; VM indicative wall (228 blocks, 9 interleaved rounds): **`0.9787×` (full)**.
   - **Negative ablations (cleanly separated):**
     - Winner 4-way specialization (`E2`, `L2`): no gain over pure phase-outer (`E2` −14.05% vs `E1` −14.72% `Ir`; `L2` +0.77% `Ir` / +23.93% `Dw` / `1.0635×` VM wall).
     - Zero-hash equal-loser inline reuse (`E3`, `E4`): trades `+6.6%..+8.7%` more branch mispredicts and register pressure for only ~1.8% extra `Ir`, finishing slower than `E1` on `slots+induce` VM wall (`0.955–0.970×` vs `0.942×`).
     - Single-loop `prev_dir` flag on lazy (`L1`): regresses `+11.35% Ir` / `+15.92% Bcm` / `1.0196×` VM wall due to register spills and extra flag branches.

---

## Detailed Tables

### 1. Real-Block Same-Winner Phase & Equal-Loser Cohort Census (12 Pinned Wikidata Windows)

Input: the 12 pinned byte-range windows from `origin/bench-data` (`bench/wikidata.json`, corpus SHA-256 `82f65ace…c29915`).

| Cohort | Blocks | Rows `n` | Letters `r` (`r/n`) | Cuts `S` | `T` / `B` / `E` (%) | Short / Long (%) | Strict phases `k≥2` saved (%) | Strict `k≥8` saved (%) | Full streak incl. `E` (%) | Equal-loser canon `k≥8` inline (%) | Equal-loser phys inline (%) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Eager-admitted** | 196 | 176,398,965 | 11,090,867 (0.0629) | 20,456,299 | 28.55 / 17.23 / 54.22 | 69.01 / 30.99 | 7,434,543 (**36.34%**) | 6,295,707 (**30.78%**) | 9,197,116 (**44.96%**) | 1,994,179 (**9.75%**) | 912,145 (**4.46%**) |
| **Lazy-admitted** | 228 | 205,197,794 | 14,427,171 (0.0703) | 26,292,727 | 28.50 / 16.63 / 54.87 | 69.97 / 30.03 | 9,371,330 (**35.64%**) | 7,858,315 (**29.89%**) | 11,646,259 (**44.29%**) | 2,584,555 (**9.83%**) | 1,170,120 (**4.45%**) |
| **Large (`n ≥ 65,536`)** | 233 | 209,697,662 | 15,141,618 (0.0722) | 27,439,756 | 28.33 / 16.49 / 55.18 | 70.20 / 29.80 | 9,697,495 (**35.34%**) | 8,124,305 (**29.61%**) | 12,069,731 (**43.99%**) | 2,680,876 (**9.77%**) | 1,214,986 (**4.43%**) |
| 02:12Z JSON proxy (200 kB) | 1 | 200,000 | — | 49,483 | — | 70.25 / 29.75 | 30,488 (61.6%) | 27,355 (55.3%) | — | 9,949 (20.1%) | — |

Word deduplication and phase-native long grammar on real Wikidata:

| Cohort | Fresh words (all / long) | Per-phase table (all / long; saved %) | Global interning (all / long; saved %) | Long cuts inside phases (% of long) | Redundant 8 B `U`-slots (% of long / % of rule bytes) |
|---|---:|---:|---:|---:|---:|
| **Eager (196)** | 20,456,299 / 6,339,139 | 15,628,778 / 4,674,132 (23.6% / **26.3%**) | 9,674,411 / 4,357,472 (52.7% / 31.3%) | 4,063,671 (**64.10%**) | 3,625,619 (**57.19%** / **28.60%**) |
| **Lazy (228)** | 26,292,727 / 7,895,827 | 20,213,079 / 5,949,108 (23.1% / **24.7%**) | 12,362,763 / 5,540,449 (53.0% / 29.8%) | 4,936,794 (**62.52%**) | 4,383,853 (**55.52%** / **27.76%**) |
| **Large (233)** | 27,439,756 / 8,176,313 | 21,160,481 / 6,188,561 (22.9% / **24.3%**) | 12,904,866 / 5,767,438 (53.0% / 29.5%) | 5,084,754 (**62.19%**) | 4,512,966 (**55.20%** / **27.60%**) |

### 2. T92 Exact PC-Level Cost Attribution (Unmodified Shipped Kernels, Stride-4 Callgrind+Cachegrind)

Every executed x86-64 PC (200 PCs in `induce_cells`, 512 PCs in `induce_lazy`) resolved through its full DWARF inline stack via `addr2line -i` and audited against `objdump -d` (`0.00%` unclassified).

#### Eager `Kernel::induce_cells` (49/196 blocks, 5,173,263 cuts; `61.70 Ir/cut`, `13.63 Dr/cut`, `11.38 Dw/cut`, `1.904 D1m/cut`, `0.2247 Bcm/cut`)

| Category | `Ir` | `Ir%` | `Ir/cut` | `Dr%` | `Dw%` | `D1m%` | `DLm%` | `Bcm%` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Geometry — front loads | 32,942,265 | 10.32% | 6.37 | 27.82% | 0.00% | 28.13% | 0.00% | 0.00% |
| Geometry — branch & width | 47,928,187 | 15.01% | 9.26 | 3.96% | 4.04% | 0.00% | 0.00% | 84.67% |
| Geometry — relink & slot stores | 37,697,962 | 11.81% | 7.29 | 7.33% | 40.71% | 17.24% | 0.00% | 0.00% |
| **Geometry subtotal** | **118,568,414** | **37.14%** | **22.92** | **39.12%** | **44.75%** | **45.37%** | **0.00%** | **84.67%** |
| Word — `aw`/`bw` loads | 10,938,846 | 3.43% | 2.11 | 13.40% | 2.52% | 1.27% | 0.00% | 0.00% |
| Word — construction (arena/rule) | 85,513,712 | 26.79% | 16.53 | 10.12% | 22.32% | 19.13% | 99.99% | 15.32% |
| **Word subtotal (incl. loads)** | **96,452,558** | **30.22%** | **18.64** | **23.52%** | **24.85%** | **20.40%** | **99.99%** | **15.32%** |
| Prefetch (`ahead!` / `ahead_bottom!`) | 46,200,825 | 14.47% | 8.93 | 9.19% | 0.00% | 34.23% | 0.01% | 0.00% |
| Register spills (`(%rsp)`) | 37,763,943 | 11.83% | 7.30 | 28.16% | 30.41% | 0.00% | 0.00% | 0.00% |
| Loop control / reg moves (`:0`) | 20,223,266 | 6.34% | 3.91 | 0.00% | 0.00% | 0.00% | 0.00% | 0.00% |

#### Lazy `Kernel::induce_lazy` (57/228 blocks, 6,484,802 cuts; `103.74 Ir/cut`, `19.53 Dr/cut`, `16.72 Dw/cut`, `1.988 D1m/cut`, `0.4794 Bcm/cut`)

| Category | `Ir` | `Ir%` | `Ir/cut` | `Dr%` | `Dw%` | `D1m%` | `DLm%` | `Bcm%` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Geometry — front, lazy streams & pool | 225,897,748 | 33.58% | 34.83 | 33.73% | 28.79% | 56.63% | 3.47% | 52.24% |
| Geometry — branch & width | 43,549,854 | 6.47% | 6.72 | 5.12% | 0.00% | 0.00% | 0.00% | 40.09% |
| Geometry — relink & slot stores | 47,707,038 | 7.09% | 7.36 | 9.65% | 27.63% | 19.27% | 11.89% | 0.00% |
| **Geometry subtotal** | **317,154,640** | **47.15%** | **48.91** | **48.50%** | **56.42%** | **75.90%** | **15.36%** | **92.33%** |
| Word — `aw`/`bw` loads | 24,984,845 | 3.71% | 3.85 | 7.45% | 0.86% | 5.31% | 0.00% | 0.00% |
| Word — construction (arena/rule) | 108,607,212 | 16.14% | 16.75 | 7.17% | 11.96% | 18.78% | 84.64% | 7.67% |
| **Word subtotal (incl. loads)** | **133,592,057** | **19.86%** | **20.60** | **14.62%** | **12.82%** | **24.08%** | **84.64%** | **7.67%** |
| Register spills (`(%rsp)`) | 80,035,564 | 11.90% | 12.34 | 36.88% | 30.75% | 0.01% | 0.00% | 0.00% |
| Loop control / reg moves (`:0`) | 141,932,149 | 21.10% | 21.89 | 0.00% | 0.00% | 0.00% | 0.00% | 0.00% |

### 3. Phase-Hoisted Prototype Comparison (`proto.rs`, Byte-Exact on 196/196 Eager & 228/228 Lazy)

Callgrind+Cachegrind+Branch-sim (stride-8: 25 eager blocks = 2,645,534 cuts; 29 lazy blocks = 3,148,271 cuts) alongside VM indicative interleaved wall times (9 rounds over all 196 eager / 228 lazy blocks; container 2-vCPU Xeon @ 2.30 GHz — **indicative only, not a physical i9 verdict**):

| Arm | `induce` `Ir` (`Δ%`) | `Ir/cut` | `induce` `Dr` (`Δ%`) | `induce` `Dw` (`Δ%`) | `induce` `D1m` (`Δ%`) | `induce` `Bcm` (`Δ%`) | Total kernel `Ir` (`Δ%`) | VM wall (`slots+induce` / `full`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`E0` control** | 172,033,720 (+0.00%) | 65.03 | 37.52M (+0.00%) | 26.85M (+0.00%) | 5.048M (+0.00%) | 593.6K (+0.00%) | 319.59M (+0.00%) | 1.0000× / 1.0000× |
| **`E1` phase-outer** | **146,714,210 (−14.72%)** | **55.46** | **34.13M (−9.04%)** | **21.38M (−20.37%)** | **5.001M (−0.92%)** | 599.5K (+1.00%) | **294.27M (−7.92%)** | **0.9424× / 0.9692×** |
| `E2` E1+winner-split | 147,871,483 (−14.05%) | 55.89 | 35.24M (−6.09%) | 21.47M (−20.04%) | 5.011M (−0.73%) | 610.4K (+2.83%) | 295.43M (−7.56%) | 0.9590× / 0.9659× |
| `E3` E2+eq-inline | 143,578,586 (−16.54%) | 54.27 | 35.25M (−6.07%) | 21.73M (−19.08%) | 4.976M (−1.42%) | 645.3K (+8.71%) | 291.14M (−8.90%) | 0.9553× / 0.9653× |
| `E4` E1+eq-inline | 149,200,899 (−13.27%) | 56.40 | 37.42M (−0.27%) | 21.36M (−20.46%) | 4.966M (−1.62%) | 632.8K (+6.60%) | 296.76M (−7.14%) | 0.9701× / 0.9720× |
| **`L0` control** | 327,685,405 (+0.00%) | 104.08 | 72.74M (+0.00%) | 53.73M (+0.00%) | 6.235M (+0.00%) | 1,497K (+0.00%) | 485.24M (+0.00%) | — / 1.0000× |
| `L1` single-loop `prev_dir` | 364,875,205 (+11.35%) | 115.90 | 80.56M (+10.76%) | 61.10M (+13.73%) | 6.234M (−0.02%) | 1,736K (+15.92%) | 522.43M (+7.66%) | — / 1.0196× |
| `L2` 4-way winner-split | 330,202,797 (+0.77%) | 104.88 | 68.91M (−5.27%) | 66.59M (+23.93%) | 6.249M (+0.21%) | 1,514K (+1.12%) | 487.76M (+0.52%) | — / 1.0635× |
| **`L3` phase-outer** | **299,944,035 (−8.47%)** | **95.27** | **66.24M (−8.93%)** | 60.64M (+12.86%) | 6.241M (+0.08%) | 1,505K (+0.53%) | **457.50M (−5.72%)** | — / **0.9787×** |

---

## Next Step Recommendation

- **Physical i9 hardware verification:** Because `E1` / `L3` cut −14.7% / −8.5% of induction instructions and −20.4% of eager induction stores with zero grammar, writer, or working-set change, the concrete next action is a paired physical i9-10900K A/B (1W and 8–10W, plus hardware `perf` cycles/IPC/MLP alongside T5's `cells-step-counters` baseline) comparing shipped `induce_cells` / `induce_lazy` against the ~30-line `E1` / `L3` phase-outer transform.
- **Do not pursue global interning for construction speed:** Under T92's frozen 40% gate, word construction is only 16.1–19.9% of lazy and 26.8–30.2% of eager induction instructions.

---

## Reproduction

```bash
# 1. Extract pinned Wikidata windows (from origin/bench-data)
git fetch -q origin bench-data:refs/remotes/origin/bench-data
git archive origin/bench-data windows/wikidata-20261019 | tar -x

# 2. Verify Q1 phase-native grammar & Q2 non-monotonicity witness
python3 research/synthesis/cells-phase-cut-attribution/phase_grammar_check.py

# 3. Build harness and run 233-block Wikidata census + byte-exact verification + VM bench
cargo build --release --manifest-path research/synthesis/cells-phase-cut-attribution/harness/Cargo.toml
EXE=research/synthesis/cells-phase-cut-attribution/harness/target/release/cells-phase-cut-attribution
CSV=research/synthesis/cells-phase-cut-attribution/data/wikidata_phases.csv
$EXE census windows/wikidata-20261019 $CSV
$EXE proto-verify windows/wikidata-20261019
$EXE proto-bench windows/wikidata-20261019 $CSV 9

# 4. Run T92 PC-level Callgrind+Cachegrind attribution on unmodified shipped kernels
valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*measure_shipped_eager*' \
  --dump-instr=yes --cache-sim=yes --branch-sim=yes --callgrind-out-file=/tmp/cg_eager.out \
  $EXE shipped-eager windows/wikidata-20261019 $CSV 4 1
valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*measure_shipped_lazy*' \
  --dump-instr=yes --cache-sim=yes --branch-sim=yes --callgrind-out-file=/tmp/cg_lazy.out \
  $EXE shipped-lazy windows/wikidata-20261019 $CSV 4 1
python3 research/synthesis/cells-phase-cut-attribution/attribute_callgrind.py
```
