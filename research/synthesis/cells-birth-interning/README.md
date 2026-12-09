# Canonical rule names at birth in W16 Cells against the unchanged one-scan writer (swarm task T91)

- **Investigation:** `grothendieckian-synthesis--cells-birth-interning`
- **Mechanism:** `cells-w16-birth-interning`
- **Task:** T91 of [the routing-and-spelling journal](../../../docs/journal/2026-12-08-routing-and-spelling/README.md#tasks-for-the-swarm-mined-from-this-entry-not-for-the-steering-chats) (01:26Z and amended 01:52Z): test canonical rule names at birth in the actual W16 Cells path against the unchanged one-scan writer (`src/cells_owned.rs`), verify exact output on synthetic and real Wikidata blocks, count construction cost added and writing cost removed (including the 01:52Z optional no-threshold one-probe bigram-hash greedy arm), and prepare the paired i9 comparison through the normal workstation queue.
- **Recipe:** `just bench-cells-birth-interning` (`physical.sh`). Purpose: mechanism. **Diagnostic only**: no production change, adoption or release gate follows (RULES C1a).

---

## Executive summary of VM structural audit and timing screen

Before any i9 data, an exact `#![forbid(unsafe_code)]` harness (`harness/`) verified byte-for-byte parity across **19,034 exhaustive + random columns** (`failures = 0`), **196/196 eager Wikidata blocks** (176,398,965 rows, `exact_failures = 0`), and **228/228 lazy Wikidata blocks** (205,197,794 rows, `exact_failures = 0`), calibrated to the single rule and command against shipped `examples/writer_owned.rs` (6,339,139 rules and 2,122,787 commands on the 196 eager blocks; shipped `unsafe` one-scan writer 68.23 ms).

Four structural and algorithmic findings emerged on the VM:

1. **Rule-only `(aw, bw)` interning fails (`0.42%` eager / `0.34%` lazy hit rate):** 69.0% of W16 joins are short (`<= 16 B`) arena words (14.12M of 20.46M eager cells). Without canonicalising arena offsets, equal short words receive distinct offsets and prevent `(aw, bw)` collisions in `> 16 B` rules.
2. **Lyndon-split uniqueness holds 100.000% on real W16 Cells (`0` gap across 196/196 eager and 228/228 lazy blocks):** Every unmarked canonical `(aw, bw)` rule spells a unique string (`4,350,626 == 4,350,626` eager; `5,532,500 == 5,532,500` lazy). Consequently, both `<= 16 B` and `> 16 B` unmarked joins can be keyed purely by `(aw, bw)` without 16-byte string packing or comparison.
3. **Bottom-order contiguity is the structural origin of duplicate names:** Across 196 eager blocks, **`1,981,664 / 1,981,667` (`99.99985%`)** of duplicate `> 16 B` joins occur with `bw == prev_bw` (lazy: `2,355,375 / 2,355,378` = **`99.99987%`**; the only 3 exceptions in 205 MB are where the single marked primary row splits an equal-word bottom interval), and **`58.16%`** (`1,152,496`) have both `aw == prev_aw && bw == prev_bw`. A deferred **8 KiB L1D direct-mapped `bw`-local table** plus a 1-cycle register fast-path (`intern_bw_local`) captures **97.96%** of global canonical rule duplicates (`1,941,169 / 1,981,667`) and **97.83%** of arena duplicates (`8,608,939 / 8,800,221`) with zero global hash table, cutting stored rules by **−30.62%**, arena bytes by **−48.29%**, arena writes by **−35.38%**, and copy commands by **−21.17%**.
4. **Even the L1D `bw`-local rescue loses on both construction and writing in the paired VM screen (post-`copy16_in_arena`):**
   - **Construction:** With pre-allocated arena + fixed 16-byte `copy16_in_arena` + cursor `rules[nr]`, raw W16 join creation takes only `303.14 ms` (`14.8 ns/cell`). Even a 0-table register-only compare (`intern_prev1`) adds `+4.65 ms`; `intern_bw_local` adds **`+97.81 ms` (+32.3%)**; global open-addressed hash-consing (`intern_full`) adds **`+1,103.21 ms` (+364%)**.
   - **Writing:** Because canonical rules can be shared by non-consecutive parents, unchanged one-scan ownership (`w == later`, zero bitset, in-place commands) breaks. The cheapest exact canonical one-scan writer (`write_owned_canon_bitset`: 2.7 KiB L1D `seen`-bitset, store-only `pos[idx] = d`, reusable `cmds` Vec) incurs a ~24 ms canonical scan tax (isolated by `intern_prev1`: `94.06 ms` vs `69.37 ms` scan) that the −30.6% rule reduction in `intern_bw_local` only breaks even against (**`95.71 ms` vs `95.16 ms`, `+0.55 ms`**).
   - **01:52Z `bigram_greedy` arm:** Cuts emission events by **−60.2%** vs `base` (`2,521,269` vs `6,339,335`), but blows up writer time **2.58×** (`245.06 ms` vs `95.16 ms`), with the copy replay loop **5.29× slower** (`134.33 ms` vs `25.37 ms`) from cold long-distance `copy_within` cache misses across the 900 KiB output buffer.

The VM screen is indicative only; the frozen i9 workstation recipe below tests whether these conclusions hold on the i9-10900K at 1 and 10 pinned copies with hardware counters.

---

## Frozen registration (9 December 2026, written before any i9 data)

### 1. Question

On the i9-10900K (1 copy pinned solo as primary; 10 copies pinned as contended secondary), does canonicalising W16 Cells rule names at birth reduce combined `induce + write` cycles below the unchanged W16 Cells + one-scan writer baseline (`base`), and how do the construction cost added (`d_construct`) and writing cost removed (`d_write_saved`) trade off across:

1. **`base`**: unchanged W16 Cells (`SMALL = 16`, pre-allocated arena with 16-byte `copy16_in_arena`, pre-allocated rules) + unchanged one-scan writer (`write_owned_base`: `w == later` ownership, in-place commands, reverse replay);
2. **`intern_bw_local`**: register fast-path (`bw == prev_bw && aw == prev_aw`) + deferred 512-slot (8 KiB L1D) direct-mapped `bw`-local pure-`(aw, bw)` interner for both `<= 16 B` and `> 16 B` unmarked joins + 1-bit L1D `seen`-bitset canonical one-scan writer (`write_owned_canon_bitset`);
3. **`intern_full`**: literal global T91 birth-interner — global open-addressed arena (`2..=16 B` by `(len, bytes)`) and rule (`> 16 B` by `(aw, bw)`) hash tables + `write_owned_canon_bitset`;
4. **`bigram_greedy`**: `intern_bw_local` construction + canonical first-occurrence token stream in physical output order + 01:52Z amended no-threshold one-probe bigram-hash greedy encoder (with non-overlap guard on coalescing) and replay.

### 2. Harness (`harness/`)

Standalone crate `research/synthesis/cells-birth-interning/harness/` (`#![forbid(unsafe_code)]`, zero `unsafe` in our harness; links `mibz2` only for block scanning, MTF, and BWT reference walk verification). Built `--locked --release` with LTO and `codegen-units = 1`.

Corpus: Wikidata x1 (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), eager-admitted sample (**196 blocks**, all 196 full-period, **176,398,965 decoded bytes**, **12,101,142 run records**, **20,456,299 Cells steps**).

Before any timed `perf` cell runs, `physical.py` executes and verifies:
1. `cells-birth-interning exhaustive`: 19,034 cases (all binary columns up to length 10 across every primary index `p` + 600 seeded random columns of lengths 32..512 across alphabets 2, 3, 4, 8, 16) across all 6 harness arms (`failures == 0`).
2. `cells-birth-interning audit CORPUS eager`: byte-for-byte verification of all 6 arms against `mibz2::bwt::walk` on all 196 eager Wikidata blocks (`exact_failures == 0`), recorded in `meta.json`.

In each timed cell, `cells-birth-interning run-arm ARM CORPUS eager LOOP_REPS STAGE` runs identical arm-independent block loading (`load_blocks(..., false)`, skipping the reference walk so startup work is identical across all arms and stages and 10-copy RSS stays low), then loops `LOOP_REPS` times over all 196 blocks executing:
- `slots`: `kern.slots(...)` only (shared baseline per `(copies, rep)`);
- `induce`: `kern.slots(...)` + `kern.induce::<MODE, false>(...)`;
- `all`: `kern.slots(...)` + `kern.induce::<MODE, false>(...)` + `kern.write_*(...)`, folding 4 output bytes per block (`out[0]`, `out[n/3]`, `out[2n/3]`, `out[n-1]`) into a checksum checked identical across every arm and repeat.

Stage differentials cancel loading and `slots` completely:
- `induce_cycles(arm) = (perf(arm, induce) − perf(base, slots)) / (copies × loop_reps)`
- `write_cycles(arm) = (perf(arm, all) − perf(arm, induce)) / (copies × loop_reps)`
- `combined_cycles(arm) = (perf(arm, all) − perf(base, slots)) / (copies × loop_reps)`

### 3. Cells and schedule

- **Host:** i9-10900K (`ideal_screen.check_host`, strict), `perf` on `PATH`, baseline codegen (`check_baseline_env`).
- **Copies:**
  - **1 copy (primary):** pinned to the first CPU of physical core 2, **5 repeats × 15 loop reps** per cell (2,940 block passes per cell).
  - **10 copies (secondary, contended L3/DRAM):** one copy pinned to the first CPU of each physical core `0..9`, **3 repeats × 10 loop reps** per cell (19,600 aggregate block passes per cell).
- **Event group:** one non-multiplexed Skylake/Comet Lake group — 2 fixed counters (`cycles`, `instructions`), 2 programmable counters (`branch-misses`, `CYCLE_ACTIVITY.STALLS_MEM_ANY` = raw `r1414a3` / `event=0xA3,umask=0x14,cmask=20`), and 1 software event (`task-clock`).
- **Schedule:** 72 cells total (45 at 1 copy, 27 at 10 copies). Within each `(copies, rep)`, `base/slots` runs first, then arms run in rotated and alternatingly reversed order (`rep % 2 == 1` reversed), with stage order alternating (`induce, all` on even reps; `all, induce` on odd reps). Settle `1.0 s` before each cell, `240 s` per-copy timeout, `2,100 s` measurement cap. Package temperature recorded before each cell.

### 4. Decision rule (frozen)

**VOID** (no verdict) if:
- any planned cell is missing or duplicated;
- any copy exits non-zero, times out, or emits no child JSON record;
- any event is uncounted or enabled `< 99.9%` (multiplexed);
- `(blocks, rows, records, reps)` differs between any two copies at the same copy count;
- `all`-stage output folds differ across any arm or repeat, or `induce`-stage folds differ across repeats of the same arm.

**UNRESOLVED** for a copy cell if:
- `base` differential `combined_cycles <= 0` in any repeat;
- `base` `combined_cycles` varies `> 1.10×` (`max / min`) across repeats;
- `base` median counter `combined_cycles` and internal Rust clock cycles `(clk_induce_ms + clk_write_ms) × GHz × 10⁶` disagree by `> 15%`.

Otherwise, for each candidate arm `c ∈ {intern_bw_local, intern_full, bigram_greedy}`, let `r_i = combined_cycles(c, rep_i) / combined_cycles(base, rep_i)` across repeats `i`:

| class | condition | meaning for T91 |
|---|---|---|
| **STOP** | `median(r_i) >= 1.00` | construction cost added >= writing cost removed (fails T91 stop rule) |
| **GO** | `median(r_i) <= 0.98` and `all(r_i < 1.00)` | net combined `induce + write` win >= 2% in every repeat |
| **MARGINAL** | otherwise (`0.98 < median(r_i) < 1.00` or mixed signs) | sub-2% or inconsistent; does not justify interning complexity |

The **primary verdict** is the 1-copy cell's classes; the 10-copy cell is reported alongside it to check whether L3/DRAM contention changes the tradeoff (e.g., whether `intern_bw_local`'s −48.3% smaller arena helps under 10-core memory pressure).

### 5. Predictions (recorded before i9 data, not scored)

Based on the post-`copy16_in_arena` VM screen:
- **`intern_full`:** **STOP** at both 1 copy (`~3.3–4.0×` `base`) and 10 copies; global hash-consing adds `> 100%` to construction while hurting cache locality in `write`.
- **`bigram_greedy`:** **STOP** at both 1 copy (`~1.5–1.8×` `base`) and 10 copies; random-distance `copy_within` cache misses make the writer `> 2×` slower despite −60% fewer emission events.
- **`intern_bw_local`:** **STOP** at 1 copy (`~1.15–1.30×` `base`), with `d_construct` around `+20–35%` of `base` induction and `d_write_saved` near `0 ms` (`write_ratio ~ 0.95–1.05×`). At 10 copies, the −48.3% smaller arena and −30.6% smaller rule table may narrow the gap slightly, but we still predict **STOP** (`> 1.05×`) because `induce` dominates (`~75%` of `induce + write`) and L1D hashing still costs far more than 16-byte arena copies.

### 6. Budget

One attempt (`expect=20m`). Build ~1 min, `exhaustive` + `audit` ~10 s, 72 timed cells ~11–14 min plus settles, well inside the 2,100 s measurement cap.

---

## VM Audit & Screen Evidence (indicative only; not i9)

### A. Exact structural audit — Wikidata eager (196 blocks, 176,398,965 B, 20,456,299 cells)

| arm | `rules_stored` | vs `base` | `arena_bytes` | vs `base` | `arena_writes` | `commands` | `total_dispatches` | `copy_bytes` | probes / reg hits |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `base` | 6,339,139 | — | 71,903,876 | — | 4,216,548 | 2,122,787 | 6,339,335 | 140,633,504 | 0 / 0 |
| `intern_rules` | 6,312,707 | −0.42% | 71,903,876 | 0.00% | 4,201,284 | 2,111,619 | 6,312,903 | 140,685,352 | 7.56M rule probes (26,432 hits) |
| `intern_prev1` | 6,068,712 | −4.27% | 61,269,995 | −14.79% | 3,956,234 | 2,112,674 | 6,068,908 | 142,674,750 | 0 probes / 2,699,306 reg hits |
| `intern_bw_local` | 4,397,970 | **−30.62%** | 37,180,245 | **−48.29%** | 2,724,789 | 1,673,377 | 4,398,166 | 152,453,258 | 4.60M reg hits; 8.45M arena + 2.37M rule L1D probes (8.61M + 1.94M hits) |
| `intern_full` | 4,357,472 | **−31.26%** | 36,494,447 | **−49.25%** | 2,702,479 | 1,655,189 | 4,357,668 | 152,632,805 | 14.91M arena + 7.01M rule probes (8.80M + 1.98M hits) |
| `bigram_greedy` | (on `intern_bw_local`) | — | — | — | — | — | 2,521,269 greedy events (−60.2%) | 135,050,134 | 2.52M probes, 654,980 hits (from 4,045,119 coalesced) |

- **Origin & Lyndon audit (196 eager blocks):** `196/196` Lyndon exact (`lyndon_gap_total = 0`); `unique_canonical_rules = distinct_spelled_strings = 4,350,626`; `duplicate_rule_joins = 1,981,667`; `dup_same_bw_as_prev_step = 1,981,664` (**99.99985%**); `dup_same_aw_as_prev_step = 1,152,496` (**58.16%**); `dup_both_were_hits = 1,182,233` (59.66%); `dup_neither_was_hit = 1,829` (0.09%); distance since prior birth: `<= 4` 26.0%, `<= 64` 50.5%, `<= 1024` 23.1%, `> 1024` 0.43%.

### B. Exact structural audit — Wikidata lazy (228 blocks, 205,197,794 B, 26,292,727 cells)

| arm | `rules_stored` | vs `base` | `arena_bytes` | vs `base` | `arena_writes` | `commands` | `total_dispatches` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `base` | 7,895,827 | — | 93,683,817 | — | 5,428,514 | 2,467,541 | 7,896,055 |
| `intern_rules` | 7,868,613 | −0.34% | 93,683,817 | 0.00% | 5,412,693 | 2,456,148 | 7,868,841 |
| `intern_prev1` | 7,589,945 | −3.87% | 80,089,890 | −14.51% | 5,125,849 | 2,464,324 | 7,590,173 |
| `intern_bw_local` | 5,592,502 | **−29.17%** | 48,154,744 | **−48.60%** | 3,594,153 | 1,998,577 | 5,592,730 |
| `intern_full` | 5,540,449 | **−29.83%** | 47,136,059 | **−49.69%** | 3,564,049 | 1,976,628 | 5,540,677 |
| `bigram_greedy` | (on `intern_bw_local`) | — | — | — | — | — | 3,270,968 greedy events (−58.6%) |

- **Origin & Lyndon audit (228 lazy blocks):** `228/228` Lyndon exact (`lyndon_gap_total = 0`); `unique_canonical_rules = distinct_spelled_strings = 5,532,500`; `duplicate_rule_joins = 2,355,378`; `dup_same_bw_as_prev_step = 2,355,375` (**99.99987%**); `dup_same_aw_as_prev_step = 1,372,589` (**58.27%**).

### C. Shipped calibration & paired 5-round VM screen (196 eager Wikidata blocks, post-`copy16_in_arena`)

Shipped `cargo run --release --features owned-writer --example writer_owned -- 0 3 eager corpora/wikidata.bz2`: 196 blocks (196 full-period, 0 differing), **32,342 rules/block** (6,339,139 total) and **10,830 commands/block** (2,122,787 total) — exact single-rule match with our `base` arm; shipped `unsafe` one-scan writer best of 3: **68.23 ms** (vs `write_cells` 97.62 ms).

Paired 5-round interleaved in-process medians (`bench corpora/wikidata.bz2 eager 5 1`, 1 warmup + 5 measured rounds, rotated & alternatingly reversed; `slots` steady at 99–115 ms; identical fold `16631341988219032603` across all arms and rounds; VM timing indicative only):

| arm | `induce` (ms) | `d_induce` (ms) | `scan` (ms) | `copy` (ms) | `write` (ms) | `d_write` (ms) | `induce + write` (ms) | ratio vs `base` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `base` | 303.14 | 0.00 | 69.37 | 25.37 | 95.16 | 0.00 | 398.29 | 1.0000× |
| `intern_prev1` | 307.79 | +4.65 | 94.06 | 23.42 | 118.45 | +23.30 | 426.24 | 1.0702× |
| `intern_bw_local` | 400.94 | +97.81 | 71.28 | 24.43 | 95.71 | +0.55 | 496.65 | 1.2470× |
| `intern_full` | 1,406.35 | +1,103.21 | 85.24 | 42.15 | 127.52 | +32.37 | 1,533.87 | 3.8511× |
| `bigram_greedy` | 416.52 | +113.38 | 110.73 | 134.33 | 245.06 | +149.90 | 661.57 | 1.6610× |

**Structural takeaway for follow-on work (do not reopen T88–T90):** Hash-interning individual joins at birth cannot beat W16 Cells because (a) blind 16-byte arena copies and sequential `rules[nr]` stores are faster than even an 8 KiB L1D lookup, and (b) sharing breaks one-scan ownership (`w == later`), adding a ~24 ms canonical scan tax that a 31% rule reduction merely breaks even against. Because **58.2%** of duplicate rule joins (and 4.60M total joins) occur as **adjacent identical `(aw, bw)` steps in bottom order**, any equal-word construction saving must come from **skipping or coalescing equal-word bands before the induction step executes** (avoiding the step itself rather than deduplicating its output word after the fact).

---

## Result (i9-10900K readback, 9 December 2026)

### 1. Bundle, pin, corpus, execution, and scorer verification

- **Bundle & receipts (`origin/evidence`):**
  - Evidence commit: `8f2be107b2b7007e2bccf478f0b2458b0c1d8151` (`evidence: cells-birth-interning/run-20261209T103350Z`, `2026-12-09T10:41:52Z`).
  - Archive: `cells-birth-interning/run-20261209T103350Z.tar.gz` (35,133 bytes); SHA-256 `ba83ba105adbfe3d40a758011d17c38f599bd87ffd680b415237e2faf81f10a8` verified identically across the `.sha256` sidecar, commit message, `evidence.json`, and independent `sha256sum`.
  - Receipt chain (`receipts/bench-cells-birth-interning/20261209T103345Z-f1d89f210947/`): `started.json` (`58126a8f`, `10:33:45Z`), `evidence.json` (`224b991f`, `10:41:56Z`), `ended.json` (`65900dde`, `10:42:01Z`, `exit = 0`, `outcome = "passed"`, elapsed `8m16s` vs `expect=20m`).
- **Code pin & source hashes:**
  - Run pin `f1d89f2109474a153c8728b1292f6ccd1fdbbb2e` (`commit.txt`, `started.json`, `ended.json`); zero commits modified `research/synthesis/cells-birth-interning/` between `f1d89f210947` and `01f755059330`.
  - Source hashes in `meta.json` match `origin/master` identically: `kernel.rs` `2f2567bbbc216cbaa4f03b231c9286ae9a2d24b7aceb684c86b97dd7bff16535`, `main.rs` `9cb4820ef1b63ba14d4f61401d567e983323bbe096867b10fd6ff1fcaa96dd10`. Release binary SHA-256 `788fc87ffd6c603f220d7b764ee587c0c2e35704d660babc34bb4de6775d4b5b` (`rustc 1.99.1 (58cf8f9c3 2026-10-13)`, LLVM 23.1.1, `#![forbid(unsafe_code)]`, `--locked --release`, baseline codegen).
- **Corpus & exactness:**
  - Corpus: `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `eager` sample (**196/196 full-period blocks**, 176,398,965 decoded bytes, 12,101,142 run records, 20,456,299 Cells steps).
  - Pre-timing `exhaustive`: 19,034 cases × 6 arms, `failures = 0`. Pre-timing `audit`: 196 eager blocks × 6 arms, `exact_failures = 0`, reproducing every structural count in §A (`rules_stored`, `arena_bytes`, `commands`, `greedy_events`, `lyndon_gap_total = 0`, `dup_same_bw_as_prev_step = 1,981,664 / 1,981,667`) to the single rule/byte.
  - Timed output folds identical across every arm, copy, and repeat (`1c`: `4135223350823952405`; `10c`: `12363042220694770062`); induce folds constant across repeats per `(copies, arm)` (with `intern_bw_local == bigram_greedy`).
- **Execution conditions:**
  - Host: `Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz` (10 cores / 20 CPUs, Linux `6.8.0-57-generic`, `governor = powersave`, `no_turbo = 0`, `aslr = 2`, `perf_event_paranoid = 0`, `cpu_quota = max`, `require_i9 = true`, `smoke = false`).
  - `72/72` planned cells complete (`45` at 1c pinned core 2, `5 × 15` loop reps; `27` at 10c pinned cores `0..9`, `3 × 10` loop reps), 0 errors, 0 timeouts, `rc = 0` on every copy.
  - Minimum `enabled%` across all 72 cells × all copies × all 5 events (`cycles`, `instructions`, `branch-misses`, `stalls_mem_any` = `event=0xa3,umask=0x14,cmask=20`, `task-clock`): **`100.0%`** (zero multiplexing).
  - Stability & clock agreement: `1c` `base_spread = 1.0032×` (≤ 1.10), `base_clock_disagreement = 0.047%` (≤ 15%), `5.30 GHz`, `38–53°C`; `10c` `base_spread = 1.0052×` (≤ 1.10), `base_clock_disagreement = 7.125%` (≤ 15%), `4.82–4.90 GHz`, `39–50°C` (one transient `82°C` sensor reading at `10c rep 2 base/induce`; `rep 2 base` stayed within 0.5% of `rep 0`/`rep 1`).
- **Frozen scorer verification:** `python3 research/synthesis/cells-birth-interning/test_physical.py` (`9/9` pass) and `python3 research/synthesis/cells-birth-interning/physical.py score` reproduce `score.json` and `outcome.txt` byte-for-byte identically.

### 2. Frozen verdicts

```text
VALID: intern_bw_local=STOP (1c 1.2733x, d_construct +45.85ms, d_write_saved +0.28ms, net -45.82ms; 10c GO 0.8715x) | intern_full=STOP (1c 2.5910x, d_construct +267.48ms, d_write_saved +0.48ms, net -266.43ms; 10c STOP 2.2171x) | bigram_greedy=STOP (1c 1.6108x, d_construct +45.89ms, d_write_saved -55.57ms, net -102.23ms; 10c STOP 1.2613x)
```

- **Primary cell (1 copy, solo L3-resident, 5.30 GHz):** **STOP on all three candidate arms** (`intern_bw_local`, `intern_full`, `bigram_greedy`), matching every §5 pre-run prediction.
- **Secondary cell (10 copies, contended 20 MiB L3 / DRAM across cores `0..9`, 4.82–4.90 GHz):** **`intern_full` STOP** (`2.2171×`), **`bigram_greedy` STOP** (`1.2613×`), and **`intern_bw_local` GO** (`0.8715×`, all 3 repeats `< 1.00`: `0.8715×, 0.8719×, 0.8611×`) — an unpredicted L3-contention flip on standalone eager W16 Cells whose mechanism and strict scope boundaries are dissected below.

### 3. Paired metrics and hardware counters

#### A. 1 copy pinned solo (primary; 5 repeats × 15 loop reps, 5.30 GHz, per-pass medians over 196 eager blocks)

| arm | class | `induce` Mcyc (ms) | `write` Mcyc (ms) | `combined` Mcyc (ms) | `comb` ratio `[min..max]` | `ind` / `wr` ratio | `clk_ind` / `clk_scn` / `clk_cpy` (ms) | `comb` Mins (IPC) | `ind` / `wr` Mbr | `ind` / `wr` Mmem (`% comb`) |
|---|---|---:|---:|---:|---|---:|---|---:|---:|---:|
| `base` | — | 697.97 (131.79) | 189.02 (35.65) | 886.87 (167.35) | `1.0000×` | — | `131.74 / 26.21 / 9.46` | 2,299.3 (2.59) | `4.55 / 1.75` | `80.43 / 21.74` (11.5%) |
| `intern_bw_local` | **STOP** | 941.53 (177.63) | 187.80 (35.55) | 1,129.54 (213.23) | **`1.2733×`** `[1.2691..1.2783]` | `1.3480× / 0.9960×` | `177.92 / 26.44 / 8.58` | 2,578.3 (2.28) | `8.72 / 1.60` | `92.23 / 20.31` (10.0%) |
| `intern_full` | **STOP** | 2,117.40 (399.73) | 180.85 (34.23) | 2,298.25 (433.97) | **`2.5910×`** `[2.5845..2.6261]` | `3.0252× / 0.9801×` | `398.98 / 26.41 / 8.53` | 4,658.0 (2.03) | `14.84 / 1.41` | `433.27 / 23.15` (19.9%) |
| `bigram_greedy` | **STOP** | 943.08 (177.99) | 482.98 (91.22) | 1,425.89 (269.21) | **`1.6108×`** `[1.6046..1.6136]` | `1.3478× / 2.5585×` | `178.26 / 50.74 / 40.43` | 2,852.0 (2.00) | `8.72 / 5.27` | `93.18 / 88.20` (12.7%) |

Paired deltas vs `base` at 1 copy:
- `intern_bw_local`: `d_construct = +45.85 ms`, `d_write_saved = +0.28 ms`, `net = -45.82 ms` (`tot_all` incl. `slots` `1.1822×`).
- `intern_full`: `d_construct = +267.48 ms`, `d_write_saved = +0.48 ms`, `net = -266.43 ms` (`tot_all` `2.0609×`).
- `bigram_greedy`: `d_construct = +45.89 ms`, `d_write_saved = -55.57 ms`, `net = -102.23 ms` (`tot_all` `1.4067×`).

#### B. 10 copies pinned across cores 0..9 (secondary; 3 repeats × 10 loop reps, 4.82–4.90 GHz, per-pass medians over 196 eager blocks)

| arm | class | `induce` Mcyc (ms) | `write` Mcyc (ms) | `combined` Mcyc (ms) | `comb` ratio `[min..max]` | `ind` / `wr` ratio | `clk_ind` / `clk_scn` / `clk_cpy` (ms) | `comb` Mins (IPC) | `ind` / `wr` Mbr | `ind` / `wr` Mmem (`% comb`) |
|---|---|---:|---:|---:|---|---:|---|---:|---:|---:|
| `base` | — | 1,004.79 (205.13) | 1,698.17 (347.27) | 2,716.59 (556.88) | `1.0000×` | — | `377.94 / 105.30 / 38.69` | 2,301.7 (0.85) | `4.57 / 1.77` | `351.25 / 1,164.72` (55.8%) |
| `intern_bw_local` | **GO** | 1,014.53 (207.52) | 1,345.49 (273.51) | 2,356.71 (481.04) | **`0.8715×`** `[0.8611..0.8719]` | `0.9986× / 0.7851×` | `338.31 / 72.55 / 39.38` | 2,579.8 (1.09) | `8.73 / 1.64` | `189.98 / 779.45` (41.1%) |
| `intern_full` | **STOP** | 4,998.39 (1,020.92) | 1,008.84 (198.47) | 6,007.23 (1,225.96) | **`2.2171×`** `[2.2113..2.2185]` | `4.9705× / 0.5879×` | `1,157.97 / 48.75 / 20.12` | 4,666.9 (0.78) | `14.98 / 1.43` | `3,226.57 / 761.18` (66.4%) |
| `bigram_greedy` | **STOP** | 1,003.59 (202.44) | 2,429.68 (507.86) | 3,427.18 (708.82) | **`1.2613×`** `[1.2569..1.2727]` | `0.9988× / 1.4139×` | `363.93 / 110.96 / 184.04` | 2,854.8 (0.83) | `8.73 / 5.30` | `181.82 / 1,673.02` (54.1%) |

Paired deltas vs `base` at 10 copies:
- `intern_bw_local`: `d_construct = +2.39 ms`, `d_write_saved = +76.94 ms`, `net = +68.70 ms` (`tot_all` incl. `slots` `0.8994×`; in-pipeline `clk_comb` `0.8678×`, `450.24 vs 521.92 ms`, `-71.68 ms`).
- `intern_full`: `d_construct = +815.94 ms`, `d_write_saved = +148.80 ms`, `net = -669.08 ms` (`tot_all` `1.9511×`; in-pipeline `clk_comb` `2.3623×`).
- `bigram_greedy`: `d_construct = -0.28 ms`, `d_write_saved = -150.62 ms`, `net = -151.94 ms` (`tot_all` `1.2056×`; in-pipeline `clk_comb` `1.2669×`).

### 4. Dissection: writer gain vs total gain after interning

1. **Solo (1 copy, L3-resident): no writer gain and large construction loss.**
   - With 20 MiB L3 serving one copy, `base` is compute/latency-dominated (`IPC = 2.59`, `stalls_mem_any = 11.5%` of combined cycles).
   - Both `intern_bw_local` (`write` `0.9960×`, `+0.28 ms` saved; `clk_scan` `26.44 vs 26.21 ms` is `+0.22 ms` slower, `clk_copy` saves `0.88 ms`) and `intern_full` (`write` `0.9801×`, `+0.48 ms` saved) merely break even in the writer: the canonical `seen`-bitset + `pos` + `cmds` scan tax neutralises the −30.6% / −31.3% rule reduction.
   - Meanwhile, `intern_bw_local` adds `+322.3 M` instructions (+18.4%) and `+4.17 M` branch misses (+91.5%) in `induce` (`+45.85 ms`, `1.3480×`), and `intern_full` adds `+2,410.9 M` instructions, `+10.29 M` branch misses, and `+352.8 M` memory stalls (`+267.48 ms`, `3.0252×`). `bigram_greedy` loses on both halves (`induce` `1.3478×`, `write` `2.5585×` with `clk_copy` `4.28×` slower at `40.43 vs 9.46 ms`).
2. **Contended L3/DRAM (10 copies): writer gain does not imply total gain.**
   - **`intern_full` illustrates the split sharply:** at 10 copies it achieves a large **writer gain** (`write` differential `0.5879×`, `+148.80 ms`; in-pipeline `clk_write = 68.79 vs 143.98 ms = 0.4776×`, partially aided by reduced write-phase DRAM contention while copies spend 94% of their time in slow induction), yet its global hash-consing `induce` explodes to `4.9705×` differential (`3.0654×` in-pipeline, `3,226.6 M` memory stalls), yielding a **2.2171× total loss (STOP)**.
   - **`bigram_greedy` fails even under 10-core contention:** `induce` breaks even (`0.9988×`), but cold long-distance copies push `write` to `1.4139×` differential / `2.0486×` in-pipeline (`clk_copy = 184.04 vs 38.69 ms = 4.76×`; `write_stalls_mem = 1,673.0 M`), giving **1.2613× total (STOP)**.
   - **Why `intern_bw_local` flips to `0.8715× GO` at 10 copies:** Under 10-core L3 contention (2 MiB L3/core), `base` becomes severely L3/DRAM-bound (`base` combined `stalls_mem_any` jumps **14.8×** from `102.2 M` at 1c to `1,516.0 M` at 10c, **55.8%** of combined cycles; `IPC` drops from `2.59` to `0.85`). Using only an 8 KiB L1D `bw`-local table, `intern_bw_local` shrinks per-block `rules + arena` by **−38.0%** (`884.4 -> 548.7 KiB/block`: rules `517.5 -> 359.0 KiB`, arena `366.9 -> 189.7 KiB`, saving `3.36 MiB` across 10 copies). That cuts combined `stalls_mem_any` by **`−546.5 M` cycles (−36.1%)**, overwhelming its `+278.1 M` extra instructions (+12.1%) and `+4.03 M` extra branch misses (+63.6%) for a net **−359.9 M cycle (−12.85%)** combined win (`0.8994×` including `slots`).
   - **Cross-stage L3 eviction attribution note at 10 copies:** In stage `induce` alone (without the 900 KiB output buffer running), `base` `clk_induce` is `211.1 ms`; once `write` runs inside stage `all`, the output buffer evicts L3 and pushes `base` `clk_induce` to `377.9 ms` (likewise `slots` inside `all` rises from `154.3` to `188.7 ms`, explaining the `7.1%` `base_clock_disagreement`). Because stage differentials (`all − induce`) fold that cross-stage L3 eviction onto `write_cycles`, they make `intern_bw_local` look break-even in `induce` (`0.9986×`) and `−21.5%` in `write` (`0.7851×`). In-pipeline internal clocks inside stage `all` show the gain split across **both** phases: `clk_induce` drops **−10.5%** (`377.94 -> 338.31 ms`, `-39.63 ms`) and `clk_write` drops **−22.3%** (`143.98 -> 111.93 ms`, `-32.06 ms`, entirely in `clk_scan` `105.30 -> 72.55 ms` = **−31.1%**, tracking the −30.6% rule reduction once rule reads miss L2/L3, while `clk_copy` is flat `38.69 -> 39.38 ms`), giving `0.8678×` in-pipeline combined — matching the frozen `0.8715×` perf-counter ratio to within 0.4%.

### 5. What this rules out, what it rules in, and steering scope

- **Ruled out (closed on i9 hardware):**
  1. Global birth hash-consing (`intern_full`): `STOP` at both 1c (`2.5910×`) and 10c (`2.2171×`).
  2. 01:52Z one-probe bigram-hash greedy emission (`bigram_greedy`): `STOP` at both 1c (`1.6108×`) and 10c (`1.2613×`); cold long-distance copies dominate despite −60.2% fewer emission events.
  3. Solo / L3-resident birth-interning (`intern_bw_local` at 1c): `STOP` (`1.2733×`; `+34.8%` induce, break-even `0.9960×` write).
  4. Reopening T88–T90 (emission consolidation) or reviving equal-word packets (T93–T94 remain closed).
- **Ruled in (strictly scoped observation):**
  - On standalone safe-Rust eager W16 Cells at 10 pinned copies sharing 20 MiB L3, `rules + arena` working-set size (`884 -> 549 KiB/block`) is a real L3/DRAM bottleneck: cutting it by 38% with an 8 KiB L1D `bw`-local table yields `0.8715×` combined (`−36.1%` `stalls_mem_any`).
- **Steering direction unchanged (no new run; paused pending T97):**
  - T91's frozen primary verdict is **STOP** on all three arms; this readback does **not** change the current steering direction (paused awaiting T97's matched 10-thread full-decoder phase table and T98 slot-preparation attribution).
  - The 10c `intern_bw_local` result is a standalone `#![forbid(unsafe_code)]` eager W16 `Cells` microbenchmark on the 196 eager-admitted blocks — **not** the shipped 10-thread parallel decoder (`OpenCells` with `LazyCells` fallback, `unsafe` `src/cells_owned.rs`, serial Huffman scanner, MTF/RLE2, RLE1/CRC, staggered worker stages), which is T97's scope. Moreover, a `+27.3%` solo regression is disqualifying without concurrency gating or a representation-level footprint reduction. If T97 later shows that `rules + arena` L3 misses are a primary worker bottleneck in the shipped 10-thread mix, this counter signature (`−546.5 M` `stalls_mem_any` from `−336 KiB/block`) is already measured; until then, T91 is closed with no follow-up run.
