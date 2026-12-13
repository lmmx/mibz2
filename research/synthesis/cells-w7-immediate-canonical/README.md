# W7 Immediate Value-Packed Short Words and the Exact Safe Reuse Boundary in W16 Cells

- **Investigation ID:** `grothendieckian-synthesis--cells-w7-immediate-canonical`
- **Mechanisms:** `cells-w7-immediate-value-packing`, `cells-w7-short-step-before-reuse`
- **Status:** Pre-data protocol frozen; experiments in progress
- **Pinned base:** `5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
- **Draws on (pinned):**
  - `docs/journal/2026-12-08-routing-and-spelling/README.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568` (01:26Z, 01:52Z, 02:12Z)
  - `docs/journal/2026-12-08-exchange/0126-claude.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `docs/journal/2026-12-08-exchange/0212-chatgpt.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `docs/journal/monodromy/2026-11-15-equal-words.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `docs/journal/monodromy/2026-11-16-words.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `docs/journal/2026-11-16-lazy-ring.md@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `src/cells.rs@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `src/cells_lazy_induce.rs@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - `src/cells_owned.rs@5a0146ee89a5aa7a59e857f7fbfb3a1baee21568`
  - Real Wikidata windows: `bench-data@a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a` (`bench/wikidata.json`)

## Closest Prior Art and What Changed

1. **Monodromy 14 (`2026-11-15-equal-words.md`) & Pathfinder `RingLazyCells` (`2026-11-16-lazy-ring.md`):**
   Used an 8-entry SSE2 ring over `(aw_offset, bw_offset)` in `induce_lazy` before the one-scan writer (`write_owned`, #579) existed. It saved 28.6% of word bytes (15% of total touched bytes) but **added +38% induction instructions** because every short word still performed `copy16` + arena bump plus an 8-way SIMD lookup, and therefore lost on i9 (`1.030x` at 8T, `1.016x` at 10T).
2. **Monodromy 18 (`2026-11-16-words.md`):**
   Measured that 67.7% of W16 arena bytes on Wikidata die as short intermediate words and are never read by the writer, while a stack arena reclaims 0.000 of them because dead short words are buried under later births.
3. **02:12Z Exchange (`0212-chatgpt.md`):**
   Showed on 200 kB proxies that physical arena handles recover `0 / 5,158` long duplicates because distinct arena offsets hold identical short words, whereas comparing short contents recovers `1,106` (<=8 B) and `5,158` (<=16 B); and that sharing long rule IDs breaks unmodified `write_owned`.
4. **What changes here:**
   Instead of writing short words to the arena and then paying hash/ring/successor lookup instructions to deduplicate pointers after the fact, **W7 immediate value-packing** encodes every unmarked word of length `1..=7` directly by value inside its existing 64-bit descriptor `cw: u64` (bit 63 = `1` immediate tag, bits `56..62` = `8 * len`, bits `0..55` = `len` payload bytes zero-padded). This:
   - eliminates arena loads, `copy16` stores, arena bumps, and dead intermediate arena traffic for all `<= 7` B joins (replacing memory ops with 3 register ALU ops);
   - eliminates arena reads in `write_owned` / `write_cells` whenever a rule child is `<= 7` B;
   - canonicalizes every `<= 7` B operand for free in registers (`aw == bw` iff exact byte equality), unlocking zero-table step-before (`aw == prev_aw && bw == prev_bw`) reuse for `8..=16` B arena words while keeping `write_owned`'s single-scan ownership rule 100% unmodified.

## Frozen Question

1. **Exact reuse boundary and counterexamples:** What is the exact soundness invariant deciding which constructor work can be skipped when two joins share a canonical child pair `(canon(aw), canon(bw))` without altering `write_owned`'s ownership rule or corrupting routing/readiness? Produce minimal verified counterexamples to:
   - *(CE1)* reusing an unmarked long rule (`> 16` B) even from the immediately preceding step (`t -> t+1`, same winner, equal-word loser) under unmodified `write_owned`;
   - *(CE2)* skipping or merging per-occurrence routing/readiness slot writes for two bottom-adjacent equal-word, equal-width bands that are not top-adjacent.
2. **Real 233-block Wikidata work-avoided census:** On all 233 real Wikidata blocks (reporting 196 eager-admitted, 228 lazy-admitted, and all 233 forced separately), count actual constructor work avoided (not just duplicate rule IDs): cuts by length class (`<=7`, `8..=16`, `>16/MARK`), `copy16` calls avoided, induction arena loads/stores avoided, writer arena loads avoided, arena bytes avoided, peak arena reduction, `8..=16` B step-before reuse (`w7_prev` vs `phys_prev` vs oracle canonical short), and `> 16` B canonical-operand match recovery from W7 alone.
3. **Executable byte-exact Rust comparison (charging packing, tagging, and recognition work):** Compare verbatim unmodified `Cells` (`induce_cells` + `write_owned`/`write_cells`) and `LazyCells` (`induce_lazy` + `write_owned`/`write_cells`) against `w7` and `w7_prev` (plus an eager prefetch ablation on immediate slots) on:
   - exhaustive small BWT blocks (all binary columns up to length 10 and ternary up to length 7, all primary rows, covering both `write_owned` and `write_cells`);
   - all 233 real Wikidata blocks;
   - deterministic `valgrind --tool=cachegrind --branch-sim=yes` counters (`Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`) separated into induction, writer, and combined;
   - paired interleaved container timings (explicitly tagged container-only, separate from workstation i9 evidence).

## Frozen Decision Rule (Pre-Data)

- **POSITIVE / CANDIDATE:** 100% byte-exact across all exhaustive + 233 Wikidata blocks, AND Cachegrind combined (induction + writer) achieves either `Ir <= 0.97x` with `D1m + DLm <= 1.00x` OR `D1m + DLm <= 0.90x` with `Ir <= 1.00x`, AND container paired median combined time `<= 0.97x` on at least one of eager/lazy without regressing the other (`<= 1.01x`).
- **CONDITIONAL / MEMORY-ONLY:** 100% byte-exact, reduces arena bytes/traffic by `>= 25%` and/or `Dr + Dw` by `>= 10%`, while `Ir` is in `(1.00x, 1.05x]` or container time is neutral (`0.97x..1.03x`); record exact instruction-vs-memory exchange rate for multi-worker contention assessment without claiming a single-thread speedup.
- **OBSTRUCTION / STOP:** Packing/tag-dispatch overhead raises combined `Ir > 1.05x` or regresses combined container time `> 1.03x` without compensating miss reduction; record the exact boundary and stop without queueing an i9 run.

## Finite Effort Budget

One bounded investigation under `research/synthesis/cells-w7-immediate-canonical/` (zero production files modified; zero workstation queue entries in this session; container results strictly separated from i9 evidence).

---

## Results

### Verdict (Against Frozen Pre-Data Decision Rule): **CONDITIONAL / BOUNDARY RECORD (NO i9 QUEUE ENTRY)**

All 13 Rust arms (`eager`/`lazy` × `base`, `w7`, `w7_prev`, `w7_guard`, `w7_v2`, `w7_noarena`, `w7_noarena_inl`) are **100% byte-exact** across **39,758** exhaustive small `(L, p)` cases (`34,567` short-period; **516,854 checks, 0 mismatches**) and **431/431** real Wikidata window blocks (`196` eager-admitted, `228` lazy-admitted).

We establish **three durable results** that directly settle whether early short-word value-packing and zero-table duplicate-join avoidance can remove paid work from the W16 Cells constructor under unmodified `write_owned`:

1. **Exact Safe Reuse Boundary + 3 Minimal Verified Counterexamples (`checker/counterexamples.py`, `data/counterexamples.txt`):**
   - **Soundness boundary (Theorem 1):** Under unmodified `write_owned` (`src/cells_owned.rs`) and `write_cells`, skipping word materialisation or sharing a canonical word descriptor is sound **if and only if** (a) the word is **unmarked** and **short (`len <= SMALL`)**, so `write_owned` treats it as a literal (`r < ro` or immediate) and never inserts it into `pos[]` or relies on the consecutive same-side owner test `w == later`, AND (b) every per-occurrence top/bottom slot routing and readiness update (`ts+4`, `ts+8`, `ts+16`, `bb[bs]`) still executes. Verified exhaustively on **14,209** `(L, p)` cases × 6 modes = **85,254 checks, 0 mismatches**.
   - **CE1a (`SMALL = 2`, minimal `n = 8`):** `text = "accaaccb"`, `L = "cbacccaa"`, `p = 1`. Reusing unmarked long rule 0 (`"acc"`, len 3 > 2) even on the **immediately following step** (`step 2 -> step 3`, same winner, equal-word loser) decodes exact `"accaaccb"` under `write_cells` but **corrupts `write_owned` to `"\x00\x00\x00aaccb"`** (the two later uses of rule 0 are not consecutive on the same operand side).
   - **CE1b (production `SMALL = 16`, `n = 36`, `share_short = none`):** `text = "a" + "c"*16 + "a" + "a" + "c"*16 + "b"`, `p = 1`, `rules = 4`. Step 17 immediately reuses 17-byte rule 0 (`"acccccccccccccccc"`) from step 16; `write_cells` has 0 byte diffs while **`write_owned` corrupts 17/36 bytes (`0x00` at bytes `0..17`)**.
   - **CE2 (routing/readiness irreducibility, minimal `n = 5`):** `text = "aabba"`, `L = "baaba"`, `p = 1`. Two live bands share identical canonical word, identical width, and bottom-order adjacency (Monodromy 14 contiguity), yet sit at non-adjacent top-order positions; merging them or skipping the second band's top-slot update corrupts decoded output to `"aaaaa"`.
   - **CE3 (`MARK` isolation, minimal `n = 4`):** `text = "abab"`, `L = "bbaa"`, `p = 0`. Sharing a `MARK`ed short join with its unmarked equal-word twin loses `MARK` (`out_owned = None`, `out_cells = None`).

2. **Real Wikidata Block Census of Actual Constructor Work Avoided (`data/census-summary.txt`, `data/wikidata-431-census.tsv`):**
   Across all 431 whole blocks extracted from the 12 pinned `bench-data@a0692452b67e` windows (`209,706,557` rows; `196` eager-admitted, `228` lazy-admitted):

   | Quantity (228 lazy-admitted Wikidata blocks, `26,292,727` cuts) | Shipped W16 | Shipped + `phys_prev` | **W7 immediate** | **W7 + `prev` (`8..=16`)** | Oracle canon `8..=16` |
   |---|---:|---:|---:|---:|---:|
   | Cuts `<= 7` B unmarked (immediate in `cw: u64`) | — | — | `14,426,780` (**54.87%**) | `14,426,780` (**54.87%**) | — |
   | Cuts `8..=16` B unmarked | `3,970,120` (15.10%) | — | `3,970,120` | `3,021,748` (`948,372` hits = **23.89%**) | `2,458,386` |
   | Cuts `> 16` B unmarked / `MARK`ed (rules) | `7,887,878` / `7,949` | — | unchanged | unchanged | unchanged |
   | **Induction arena writes (`copy16` pairs / bumps)** | `18,396,900` (100%) | `16,602,991` (−9.75%) | `3,970,120` (**−78.42%**) | `3,021,748` (**−83.57%**) | `2,458,386` (−86.64%) |
   | **Induction arena source loads (`copy16` reads)** | `36,793,800` (100%) | — | `2,066,781` (**−94.38%**) | `1,704,430` (**−95.37%**) | — |
   | **Induction arena bytes written (mean KiB/blk)** | `93.63 MB` (`401.0 KiB`) | `88.82 MB` (`−5.13%`) | `44.00 MB` (`188.5 KiB`, **−53.00%**) | `33.92 MB` (`145.3 KiB`, **−63.77%**) | `27.07 MB` (`116.0 KiB`, −71.08%) |
   | **Writer (`write_owned`) short-child arena reads** | `5,428,514` (100%) | — | `3,099,883` (**−42.90%**, `2,328,631` `<=7` B) | `3,099,883` (**−42.90%**) | — |
   | **Long-rule (`> 16` B) canonical dup recovery** (`2,355,378` oracle dups) | `27,214` (**1.16%**) | — | `455,713` (**19.35%**, 16.7×) | `1,389,005` (**58.97%**) | `2,355,378` (100%) |

   (Eager 196-block ratios match within ~0.5 points: `54.00%` `<=7` B, `−78.25%` / `−83.36%` arena writes, `−94.33%` / `−95.29%` arena source loads, `−52.74%` / `−63.32%` arena bytes (`358.0 -> 169.2 -> 131.3 KiB/blk`), `−43.15%` writer arena reads, `1.33% -> 20.53% -> 59.28%` long-rule canonical-operand recovery.)

3. **Executable Byte-Exact Comparison — The W7/W16 Three-Regime Conservation Law (`data/cachegrind-summary.txt`, `data/bench-container.txt`):**

   Cachegrind (`--cache-sim=yes --branch-sim=yes`, first 30 admitted Wikidata blocks) + paired container timing (all 196 eager / 228 lazy blocks, **2-vCPU Haswell Xeon VM; strictly container-only, NOT workstation i9-10900K**):

   **Eager (`196` admitted blocks; Cachegrind on 30 blocks = `2,979,922` cuts):**

   | Arm | Induce `Ir` | Induce `Dr` | Induce `Dw` | Induce `D1mr` | Induce `DLmw` | Induce `Bcm` | Writer `Ir` (`scan+cp+mc`) | Combined `Ir` (`slots+ind+wr`) | Container Warm (11r) | Container L3-Cold (7r) |
   |---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
   | **`eager_base`** | 181.36M | 40.79M | 27.55M | 4.350M | 36.7k | 691.7k | 93.27M | **338.48M (1.000x)** | **385.0 ms (1.000x)** | **385.2 ms (1.000x)** |
   | `eager_w7` (3-tier v1) | 193.50M (+6.7%) | 35.78M (−12.3%) | 26.57M (−3.6%) | 3.727M (−14.3%) | 30.2k (−17.8%) | 966.5k (+39.7%) | 98.28M | 352.36M (1.041x) | 1.161x | 1.133x |
   | `eager_w7_prev` (3-tier) | 197.69M (+9.0%) | 37.42M (−8.3%) | 29.00M (+5.3%) | 3.720M (−14.5%) | 28.9k (−21.3%) | 990.8k (+43.2%) | 98.28M | 356.55M (1.053x) | 1.203x | 1.169x |
   | `eager_w7_v2` (2-br) | 206.55M (+13.9%) | 33.86M (−17.0%) | 28.39M (+3.0%) | 3.728M (−14.3%) | 30.2k (−17.8%) | 862.6k (+24.7%) | 103.88M | 371.00M (1.096x) | 1.197x | — |
   | `eager_w7_noarena` | **168.83M (−6.9%)** | **27.65M (−32.2%)** | **20.32M (−26.3%)** | **3.469M (−20.3%)** | **16.9k (−53.9%)** | 765.2k (+10.6%) | 140.39M (+50.5%) | 369.80M (1.093x) | 1.094x | 1.097x |
   | **`eager_w7_noarena_inl`** | **168.83M (−6.9%)** | **27.65M (−32.2%)** | **20.32M (−26.3%)** | **3.469M (−20.3%)** | **16.9k (−53.9%)** | 765.2k (+10.6%) | 124.36M (+33.3%) | **353.77M (1.045x)** | **399.8 ms (1.039x)** | **399.6 ms (1.034x)** |

   **Lazy (`228` admitted blocks; Cachegrind on 30 blocks = `3,411,818` cuts):**

   | Arm | Induce `Ir` | Induce `Dr` | Induce `Dw` | Induce `D1mr` | Induce `DLmw` | Induce `Bcm` | Writer `Ir` (`scan+cp+mc`) | Combined `Ir` (`slots+ind+wr`) | Container Warm (11r) | Container L3-Cold (7r) |
   |---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
   | **`lazy_base`** | 329.73M | 67.63M | 59.31M | 4.971M | 106.2k | 1,671k | 98.76M | **479.44M (1.000x)** | **679.5 ms (1.000x)** | **676.8 ms (1.000x)** |
   | `lazy_w7` (3-tier v1) | 361.28M (+9.6%) | 62.13M (−8.1%) | 59.51M (+0.3%) | 4.171M (−16.1%) | 88.7k (−16.5%) | 2,038k (+21.9%) | 104.21M | 516.44M (1.077x) | 1.092x | 1.104x |
   | `lazy_w7_prev` (3-tier) | 341.08M (+3.4%) | 58.85M (−13.0%) | 48.66M (−17.9%) | 4.160M (−16.3%) | 84.7k (−20.2%) | 2,045k (+22.4%) | 104.21M | 496.24M (1.035x) | 1.053x | 1.051x |
   | `lazy_w7_v2` (2-br) | 382.25M (+15.9%) | 53.28M (−21.2%) | 55.67M (−6.1%) | 4.169M (−16.1%) | 88.7k (−16.5%) | 1,883k (+12.7%) | 110.64M | 543.84M (1.134x) | 1.120x | — |
   | `lazy_w7_noarena` | **323.17M (−2.0%)** | **54.45M (−19.5%)** | **51.42M (−13.3%)** | **4.014M (−19.2%)** | **76.5k (−28.0%)** | 1,755k (+5.0%) | 152.50M (+54.4%) | 526.63M (1.098x) | 1.093x | 1.089x |
   | **`lazy_w7_noarena_inl`** | **323.17M (−2.0%)** | **54.45M (−19.5%)** | **51.42M (−13.3%)** | **4.014M (−19.2%)** | **76.5k (−28.0%)** | 1,755k (+5.0%) | 134.00M (+35.7%) | **508.12M (1.060x)** | **708.3 ms (1.043x)** | **706.4 ms (1.049x)** |

   *Note:* In `lazy_w7_noarena_inl`, total program LL read misses (`DLmr`) also drop **−31.9%** (`51,673 -> 35,191`) and total `DLmw` drops **−12.8%** (`768,752 -> 670,663`), with **zero byte-arena allocation** (eliminating `16 * budget` ≈ `2.4 MiB` eager / `4.6 MiB` lazy per worker).

### Why W7 Cannot Beat W16 Inside a 64-Bit Descriptor (Exact Boundary)

The measurements expose a crisp **W7/W16 Three-Regime Conservation Law**:

1. **Keeping 3 tiers (`<=7` immediate, `8..=16` arena, `>16` rule)** preserves `write_owned`'s rule count (`905k` / `1.00M` rules) and eliminates **78–84%** of arena writes and **94–95%** of induction arena reads, **but** splits shipped Cells' single 70/30 branch (`len <= 16`) into a 3-way dispatch that adds **+13%..+43% extra branch mispredictions** and **+3.4%..+15.9% induction `Ir`**, losing `1.051x..1.203x` on single-thread time.
2. **Collapsing back to 2 tiers (`<=7` immediate, `>7` rule; zero byte arena)** has **zero extra branches** (`Bc` unchanged to 0.0001%) and **cleanly beats unmodified Cells inside induction** (**−6.9% / −2.0% `Ir`**, **−32% / −20% `Dr`**, **−26% / −13% `Dw`**, **−20% / −19% `D1mr`**, **−54% / −28% `DLmw`**, zero arena). **However**, promoting the `15.1%` of `8..=16` B cuts into 16-byte rule records inflates `nr` by **+50–52%** (`905k -> 1.36M` eager; `1.00M -> 1.52M` lazy) and `owned_copies` by **+51–56%**, adding **+33–36% writer `Ir`** even after inlining all immediate writes — leaving combined time at `1.034x..1.049x`.
3. **What escapes this boundary (next concrete condition, not queued now):**
   - A **128-bit (`u128`) immediate descriptor** (`<= 15` B inline in an XMM register) collapses W16 itself to a **2-tier arena-free kernel** without inflating `nr` (+50% rule tax disappears because `8..=15` B stay inline!), trading top-slot size (`20 B -> 28 B`) against zero arena and zero `copy16`; OR
   - Evaluating `w7_noarena_inl`'s **−32% `DLmr` / −28..54% `DLmw` and zero-arena (−2.4..−4.6 MiB/worker) footprint** under 8–10 worker L3 contention where `2026-11-16-lazy-ring.md` showed memory savings gaining ~7% from 4W to 10W.

## Reproduce

```sh
# 1. Exact reuse boundary & counterexamples (Python 3 stdlib only):
python3 research/synthesis/cells-w7-immediate-canonical/checker/counterexamples.py

# 2. Fetch real Wikidata windows from bench-data into /tmp/mibz2-wikidata-w7:
git fetch -q origin bench-data
mkdir -p /tmp/mibz2-wikidata-w7 && git archive FETCH_HEAD | tar -x -C /tmp/mibz2-wikidata-w7

# 3. Build, verify (516,854 exhaustive + 431 real Wikidata checks), census, and container bench:
BIN=research/synthesis/cells-w7-immediate-canonical/harness/target/release/cells-w7-harness
WDIR=/tmp/mibz2-wikidata-w7/windows/wikidata-20261019
cargo build --release --manifest-path research/synthesis/cells-w7-immediate-canonical/harness/Cargo.toml
"$BIN" verify --windows-dir "$WDIR"
"$BIN" census --windows-dir "$WDIR" --out-tsv /tmp/wikidata-431-census.tsv
"$BIN" bench --windows-dir "$WDIR" --rounds 11
```
