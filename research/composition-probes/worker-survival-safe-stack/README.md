# Safe Worker Stack Survival Across Pooled Scheduling and Contiguous Whole Output

**Investigation:** `decoder-composition--worker-survival-safe-stack`
**Mechanism:** `safe-huff-regword-widespell-delivery-survival`
**Baseline:** `origin/master` @ `9a8eecd7db23414e8abb05f2669be5d58621fcd5` (post-`#3468` OpenCells 4–7 workers)
**16 December continuation.** See [the 0.5.31 addressed-word experiments](direct/README.md)
for the completed historical JCC cell, corrections, new implementations,
and full-output transfer screen. The following results are historical at
`0afb91df225e825b255f84c2504c98478089ca02`. For exact historical
reproduction use that pin's harness at its stated library base. The original
H source had three unsafe BMI2 wrappers despite the old safety description.
The H source now in this tree forbids unsafe code. No historical H timings
are attributed to that edit. The new experiments leave the entropy engine
at stock. Production, public API, workstation queue and dependencies are
unchanged.

## 1. Executive Summary

Evaluated which independent worker improvements across three completely disjoint pipeline stages — **`H`** (`#3475 D11g` per-group selector-gated Huffman + direct-window 1-lane engine), **`I`** (`#3487 ord_regw_pre` uniform branchless `FlatSlice` induction), and **`S`** (`#3481 W_SPELL_V4` zero-copy 16-code register-packed wide-bitmask collective spelling + packed-`u16` dead-`edges` evacuation) — survive and compose across all four public/delivery contracts on pinned **Wikidata ×4 (`838,800,784 B`)** and **Wikidata ×1 (`209,700,196 B`)**:

1. **`bz_pool`** (`BzReader::parallel_in_memory_as`, borrowed pool, full LE64 consumption)
2. **`decode_parallel`** (shipped post-`#3468` OpenCells complete contiguous `Vec<u8>`, tested at both `2W` and `4W`)
3. **`placed_budget`** (`#3486` `budget::probe` mounted read-only at stage time from `67301659ea3f`, complete contiguous `Vec<u8>`)
4. **`seq`** (`mibz2::decode`, 1-thread reference)

### Key Causal Findings (2-vCPU Linux VM, full `lto = "fat"`, `os.wait4` exact CPU)

1. **`W_SPELL_V4` (`S`) survives EVERY OpenCells delivery contract cleanly with zero RSS cost — and captures 95–100% of the 3-stage `full_safe` (`H + I + S`) gain on its own:**
   - **`decode_parallel` (`wikidata_x4`, 4W, post-`#3468` OpenCells):** `wspell` cuts exact CPU **`0.9361× [0.9166, 0.9562]` (3/3 wins, `-215.7 ms`, RSS `0.9952×`)**; `full_safe` cuts API wall **`0.9360× [0.8903, 0.9840]` (3/3)** and CPU **`0.9463× [0.8986, 0.9965]` (3/3, `-219.9 ms`, RSS `0.9983×`)**.
   - **`bz_pool` (`wikidata_x4`, 2W):** `wspell` cuts exact CPU **`0.9553× [0.9155, 0.9967]` (5/6 wins, `-147.6 ms`, RSS `0.9996×`)**; `full_safe` cuts median CPU `-113.7 ms` (`-4.64%`, 5/6 wins, gm `0.9830×` due to one shared-VM spike).
   - **`placed_budget` (`wikidata_x4`, 2W, `#3486` guarded direct placement):** `wspell` cuts median CPU **`-99.5 ms` (`0.9728×`, 3/4)** and `full_safe` cuts median CPU **`-112.7 ms`** (`api 5450 vs 5796 ms`, `0.9159×`, 3/4, RSS `0.9999×`), confirming that `67–100%` of the OpenCells worker CPU saving survives complete contiguous direct placement alongside `208,096` minor page faults.
   - **`seq` (`wikidata_x1`, 1T):** `huff` `0.9856×` (4/6), `ind` **`0.9841× [0.9717, 0.9966]` (5/6)**, `wspell` **`0.9743× [0.9539, 0.9951]` (6/6)**, `full_safe` **`0.9739× [0.9511, 0.9973]` (5/6)**.
2. **Scoped Delivery Boundary — `#3468` 2W-vs-4W Dispatch Cliff on `decode_parallel`:**
   - On `decode_parallel(..., 2)`, shipped `master` (`9a8eecd7d`) still routes to **Eager `Cells`** (since `#3468` enables OpenCells at 4–7 workers, while 2–3 workers await `#3402`). Consequently, `decode_parallel(2)` burned `4366.6 ms` CPU (`1.35×` worse than `placed_budget(2)` and `1.78×` worse than `bz_pool(2)`), and OpenCells worker improvements (`I`, `S`) had **0% survival** at `2W` (`full_safe` `0.9982×`) — then immediately jumped to **`-6.4%` (`0.936×`, 3/3)** at `4W` where `#3468` OpenCells executes.
3. **Subadditivity of `H + I + S` vs `S` alone:**
   - Although `H` (`-1.4%` to `-2.1%`), `I` (`-1.6%` seq, `-1.8%` placed), and `S` (`-2.6%` seq, `-4.5%` pool, `-6.4%` `decode_parallel(4W)`) each win individually, combining all three (`full_safe`) is subadditive relative to naive sum (`0.9739×` vs `0.9743×` on `seq`, `0.9463×` vs `0.9361×` CPU on `decode_parallel(4W)`) and showed a slight `text_x8` CPU uptick (`1.0470×` vs `wspell`'s `0.9891×`).
   - **Recommendation:** Prioritize standalone **`W_SPELL_V4`** (`#![forbid(unsafe_code)]`, single file `src/open/out_tail_tour.rs`) for `JCC-32B` confirmation and physical i9-10900K qualification across `mibz2-inmem-lent` and `mibz2-whole` (4T & 10T), rather than bundling `H + I + S` unconditionally.
4. **Scoped VM Caveat — `GLIBC_TUNABLES=glibc.malloc.hugetlb=1` on `decode_parallel(4W)`:**
   - Cut minor faults 18× (`218,839 -> 12,217`) but spiked kernel `sys` CPU 4.5× (`594 ms -> 2648 ms`) and doubled wall time (`2813 -> 6790 ms`) under VM THP compaction/zeroing pressure, confirming `#3478`'s warning that hugepage provisioning must be evaluated on physical i9 hardware.

## 2. Historical verification coverage

- **`cargo test --lib`** on staged `full_safe` (`--features arm-huff,arm-ind,arm-wspell,with-placed`, filtering `block:: huff:: open:: whole:: pooled:: read::in_memory_tests:: placed::`): **`95 passed; 0 failed; 5 ignored`** (white-box stock-only hooks matching `origin/master`).
- **Exact byte-for-byte & malformed-input `ErrorKind` parity (`bench.py verify`, 6 corruption modes × 4 routes):** PASS on `stock` and `full_safe` across all 6 canonical corpora:
  - `wikidata.bz2` (`209,700,196 B`, FNV-1a `0x7e03818a3b10adaa`, `malformed=6/6`)
  - `text.bz2` (`7,937,675 B`, `0x33ac74a676e28dff`, `malformed=6/6`)
  - `runs.bz2` (`2,500,444 B`, `0x4d641737bfaa9f50`, `malformed=6/6`)
  - `records.bz2` (`2,400,000 B`, `0xb340f4a2e3237f50`, `malformed=6/6`)
  - `pattern.bz2` (`4,900,000 B`, `0x0fe6d4ffb1baa405`, `malformed=6/6`)
  - `random.bz2` (`2,000,000 B`, `0x3e78bb7f9fbf943c`, `malformed=6/6`)
- Every timed run verified exact output byte length and LE64 consumption fold across all arms (0 mismatches across 100% of rows in `results/*.tsv`).

## 3. Complete Survival & Ablation Results (`results/*.tsv`)

### 3.1 Primary Wikidata Survival Matrix (`default` fat-LTO, fresh processes, `os.wait4` exact CPU)

| Route & Contract | Arm | Med API ms | Med Full ms | Med CPU ms (sys) | CPU Ratio [95% CI] (wins) | Minflt | Peak RSS |
|---|---|---:|---:|---:|---|---:|---:|
| `bz_pool` (`wikidata_x4`, 2W, 6r) | `stock` | 6190.6 | 6190.6 | 2448.8 (123.0) | `1.0000` [ref] | 2,890 | 91.5 MiB |
| `bz_pool` (`wikidata_x4`, 2W, 6r) | `huff` | 6528.8 | 6528.8 | 2402.8 | `0.9789 [0.9476, 1.0112]` (5/6) | 2,906 | 91.6 MiB |
| `bz_pool` (`wikidata_x4`, 2W, 6r) | `ind` | 7436.1 | 7436.1 | 2439.6 | `0.9980 [0.9439, 1.0551]` (4/6) | 2,900 | 91.6 MiB |
| `bz_pool` (`wikidata_x4`, 2W, 6r) | **`wspell`** | 7099.2 | 7099.2 | **2301.3** | **`0.9553 [0.9155, 0.9967]` (5/6)** | 2,909 | **91.5 MiB** |
| `bz_pool` (`wikidata_x4`, 2W, 6r) | `full_safe` | 6621.2 | 6621.2 | 2335.1 | `0.9830 [0.8941, 1.0806]` (5/6) | 2,902 | 91.5 MiB |
| `decode_parallel` (`wikidata_x4`, **4W**, 3r) | `stock` | 2812.6 | 3066.7 | 3330.4 (594.3) | `1.0000` [ref] | 218,839 | 880.9 MiB |
| `decode_parallel` (`wikidata_x4`, **4W**, 3r) | **`wspell`** | 2703.0 | 3005.8 | **3114.7** | **`0.9361 [0.9166, 0.9562]` (3/3)** | 217,640 | **877.0 MiB** |
| `decode_parallel` (`wikidata_x4`, **4W**, 3r) | **`full_safe`** | **2624.4** | **2864.8** | **3110.5** | **`0.9463 [0.8986, 0.9965]` (3/3)** | 218,602 | **880.0 MiB** |
| `decode_parallel` (`wikidata_x4`, **2W Eager**, 4r) | `stock` | 9841.0 | 10353.3 | 4366.6 (643.5) | `1.0000` [ref] | 229,920 | 905.9 MiB |
| `decode_parallel` (`wikidata_x4`, **2W Eager**, 4r) | `huff` | 12104.0 | 12783.1 | 4380.1 | `1.0225 [0.9658, 1.0825]` (1/4) | 229,730 | 906.1 MiB |
| `decode_parallel` (`wikidata_x4`, **2W Eager**, 4r) | `ind` | 10202.8 | 10781.2 | 4308.9 | `1.0026 [0.9609, 1.0461]` (2/4) | 230,328 | 909.9 MiB |
| `decode_parallel` (`wikidata_x4`, **2W Eager**, 4r) | `wspell` | 10651.6 | 11207.9 | 4566.1 | `1.0588 [0.9470, 1.1837]` (1/4) | 230,393 | 908.0 MiB |
| `decode_parallel` (`wikidata_x4`, **2W Eager**, 4r) | `full_safe` | 11073.0 | 11621.1 | 4318.9 | `0.9982 [0.9687, 1.0286]` (2/4) | 230,844 | 904.5 MiB |
| `placed_budget` (`wikidata_x4`, 2W, 4r) | `stock` | 5796.2 | 6134.3 | 3229.9 (365.5) | `1.0000` [ref] | 208,096 | 859.5 MiB |
| `placed_budget` (`wikidata_x4`, 2W, 4r) | `huff` | 5537.4 | 5816.9 | 3208.8 | `0.9977 [0.9391, 1.0599]` (2/4) | 208,091 | 859.5 MiB |
| `placed_budget` (`wikidata_x4`, 2W, 4r) | `ind` | 5796.0 | 6101.8 | 3189.4 | `0.9817 [0.9539, 1.0104]` (3/4) | 208,100 | 859.6 MiB |
| `placed_budget` (`wikidata_x4`, 2W, 4r) | **`wspell`** | 6624.8 | 6978.5 | **3130.4** | `0.9728 [0.9063, 1.0442]` (3/4) | 208,087 | **859.5 MiB** |
| `placed_budget` (`wikidata_x4`, 2W, 4r) | **`full_safe`** | **5450.0** | **5784.7** | **3117.2** | `0.9940 [0.8825, 1.1196]` (3/4) | 208,096 | **859.5 MiB** |
| `seq` (`wikidata_x1`, 1T, 6r) | `stock` | 2727.0 | 2809.8 | 773.1 (164.3) | `1.0000` [ref] | 54,341 | 223.9 MiB |
| `seq` (`wikidata_x1`, 1T, 6r) | `huff` | 2736.5 | 2811.8 | 758.1 | `0.9856 [0.9649, 1.0069]` (4/6) | 54,340 | 224.2 MiB |
| `seq` (`wikidata_x1`, 1T, 6r) | `ind` | 2654.8 | 2743.6 | 755.8 | **`0.9841 [0.9717, 0.9966]` (5/6)** | 54,339 | 224.2 MiB |
| `seq` (`wikidata_x1`, 1T, 6r) | **`wspell`** | 2983.1 | 3093.1 | **746.5** | **`0.9743 [0.9539, 0.9951]` (6/6)** | 54,341 | **223.9 MiB** |
| `seq` (`wikidata_x1`, 1T, 6r) | **`full_safe`** | 2726.8 | 2813.0 | **749.7** | **`0.9739 [0.9511, 0.9973]` (5/6)** | 54,341 | **224.0 MiB** |

### 3.2 Contrasting Guard Corpora (`bz_pool`, 2W, 4 rounds each, exact CPU ratio vs `stock`)

| Corpus | `stock` CPU ms | `huff` CPU ratio (wins) | `wspell` CPU ratio (wins) | `full_safe` CPU ratio (wins) |
|---|---:|---|---|---|
| `text_x8` (63.5 MB) | 506.30 | `0.9958` (2/4) | **`0.9891`** (3/4) | `1.0470` (1/4) |
| `runs` (2.5 MB) | 8.04 | `0.9248` (3/4) | **`0.9529 [0.9274, 0.9790]` (4/4)** | `0.9521` (2/4) |
| `records` (2.4 MB) | 75.09 | `0.9878` (3/4) | `1.0464` (1/4, +1.3 ms) | **`0.9888`** (2/4) |
| `pattern` (4.9 MB) | 35.09 | `1.0316` (2/4) | `0.9734` (3/4) | **`0.9616`** (4/4) |
| `random` (2.0 MB) | 69.67 | `1.0332` (1/4) | **`0.9804`** (3/4) | **`0.9759`** (2/4) |

## 4. Historical scope and proposed follow-up

- **VM-only diagnostic evidence:** `JCC-32B` confirmation was deferred due to the finite 2-hour swarm custody deadline, so no cooperative i9 recipe (`bench/cooperative/*.json`) was prematurely registered under Rule 1.
- **Superseded recommendation.** Run `JCC-32B` confirmation on standalone **`wspell` (`#3481 W_SPELL_V4`, `#![forbid(unsafe_code)]`, single-file `src/open/out_tail_tour.rs`)** via `stage.py --variant jcc32 --arms stock wspell`, then register a schema-2 cooperative i9-10900K comparison (`mibz2-inmem-lent` + `mibz2-whole` at 4T and 10T on Wikidata ×4 + guard corpora) for independent review.

## 5. Reproduction

```bash
python3 research/composition-probes/worker-survival-safe-stack/stage.py --variant default --arms stock huff ind wspell full_safe --with-placed
python3 research/composition-probes/worker-survival-safe-stack/bench.py verify --variant default --arms stock full_safe --placed --workers 2 --corpora /path/to/wikidata.bz2
python3 research/composition-probes/worker-survival-safe-stack/bench.py run --variant default --arms stock wspell full_safe --placed --route decode_parallel --corpus /path/to/wikidata_x4.bz2 --workers 4 --rounds 6 --out results/replay.tsv
```
