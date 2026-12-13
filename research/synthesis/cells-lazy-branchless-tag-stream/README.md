# Zero-sentinel branchless `TAG` stream dispatch and settlement in `#2946` `induce_lazy_splice`

- **Investigation:** `grothendieckian-synthesis--cells-lazy-branchless-tag-stream`
- **Mechanism:** `cells-lazy-zero-sentinel-branchless-tag-stream`
- **Draws on (pinned to `0d0ad34c352498d903fad4e027836d6c0c1a04be`):**
  - `docs/journal/2026-11-16-lazy-overhead.md` (lines 47–48: `read_top!` 0.35 Bcm/letter, `read_bottom!` 0.13 Bcm/letter — *"whether the other front reached a letter first is a coin the predictor cannot call"*)
  - `research/synthesis/cells-phase-cut-attribution/README.md` (T92 table: 52.24% of all `induce_lazy` branch mispredictions and 33.58% of `Ir` sit in `front, lazy streams & pool`)
  - `research/synthesis/cells-phase-chain-splice/src/lib.rs` (`#2946` `slots_lazy` and `induce_lazy_splice`)
  - `docs/journal/2026-12-08-exchange/0920-chatgpt.md` (§5: separating the 52.24% stream/pool `Bcm` target from the 40.09% step-outcome `Bcm` target)

---

## Frozen registration (written before any census, execution or timing)

### 1. Question

In `#2946` `induce_lazy_splice` (leaving T95 tie-streak batching, T96 step-outcome lookahead, packets, and `write_owned` completely untouched), **52.24% of all branch mispredictions** sit in `front, lazy streams & pool` — specifically the `e & TAG != 0` coin flip in `read_top!` and `read_bottom!` (determining whether the opposite front already settled original letter `k`), followed by the correlated `bs & ENTRY != 0` / `fb & ENTRY != 0` checks in `settle_top!` and `settle_bottom!`.

1. **Exact zero-sentinel and disjoint scratch-sink memory invariants:** Under what exact entry preconditions can `read_top!(na, false)` and `read_bottom!(nb, false)` replace `if e & TAG != 0` with `core::hint::select_unpredictable` (`cmov`) reading from the zero sentinel `base[0..20]` / `bb[0..8]` (inside existing `PAD = 4096` / `BPAD = 128`, zero extra allocation), and can `settle_top!` / `settle_bottom!` also be made branchless by redirecting dummy stores to disjoint scratch sinks `base[64..84]` / `bb[64..72]` while keeping `free`, `tnew`, `bnew`, `lz.peak`, arena bytes, rule IDs, and decoded output **bit-for-bit identical**? What exact failures occur if (i) `bb[0..8]` is not re-zeroed at entry on a reused `out` buffer after `write_owned`, or (ii) the dummy write sink overlaps the zero sentinel?
2. **Real 233-block Wikidata stream-tag predictability census:** Across all 233 pinned Wikidata blocks (`bench/wikidata.json`, SHA-256 `82f65ace…`), how many `s == 0` stream reads occur on `'fresh` top, `'fresh` bottom, `$settle = true` top, and `$settle = true` bottom? What are the exact `TAG` rates and order-1 Markov transition probabilities `P(tagged | prev_tagged)` on top vs bottom (quantifying the top/bottom predictability asymmetry)?
3. **Misprediction-migration test and paid ablation on `#2946` `induce_lazy_splice`:**
   - **Migration hypothesis:** Removing `if e & TAG != 0` in `read_top!`/`read_bottom!` alone (`btag_read_only`) while leaving `settle_top!`/`settle_bottom!` branched may simply migrate the coin-flip mispredictions from `read_*` into `settle_*` (since `settle_*` previously enjoyed ~0 Bcm only via branch-history correlation with `e & TAG`).
   - Comparing 5 bit-exact arms on unchanged `#2946` `induce_lazy_splice` (verified via `objdump -d` `cmov` audit, deterministic Callgrind `Ir`/`Dr`/`Dw`/`D1m`/`DLm`/`Bc`/`Bcm`, and 7-round interleaved paired container wall time across all 233 Wikidata blocks):
     1. `lazy_splice`: verbatim `#2946` baseline;
     2. `lazy_splice_split`: pure control splitting `if s != 0 { slot } else { stream }` (removes trailing `if s != 0`, keeps `e & TAG` and `settle_*` branched);
     3. `lazy_splice_btag_read_only`: zero-sentinel branchless `e & TAG` in `'fresh` `read_top!`/`read_bottom!`, `settle_*` left branched (tests misprediction migration directly);
     4. `lazy_splice_btag_full`: branchless `e & TAG` in `'fresh` `read_top!`/`read_bottom!` **plus** disjoint-scratch-sink branchless `settle_top!`/`settle_bottom!` (eliminates all four coin-flip branches);
     5. `lazy_splice_btag_top_only`: branchless `read_top!` + branchless `settle_top!` only, leaving `read_bottom!` + `settle_bottom!` branched (exploiting top's ~2.7× worse predictability and 1-level sentinel load vs bottom's 2-level load).
   - If `btag_full` or `btag_top_only` cuts `Bcm` sharply but incurs register spills or extra `Ir` on the `free == 0` bump path, allow at most one targeted refinement arm (`btag_top_lean` / `btag_full_lean` with cold bump-alloc outlining) within the same probe crate.

### 2. Closest prior attempts and what changed

- **`docs/journal/2026-11-16-lazy-overhead.md` (`direct-path.diff.txt`):** Attributed `read_top!` (0.35 Bcm/letter) and `read_bottom!` (0.13 Bcm/letter) as the dominant misprediction source in `induce_lazy`, then tested a *branched* direct path for the `(entry, entry)` equal-step case, which failed (`+5.5% Ir`, `+9.3 Ir/letter` spills, `+0.21 Bcm/letter`). It never tested branchless `e & TAG` or branchless `settle_*` via zero sentinels.
- **`research/synthesis/cells-phase-cut-attribution/` (T92, `#2953`) and `research/synthesis/cells-phase-chain-splice/` (`#2946`):** Established that 52.24% of `induce_lazy` `Bcm` lives in `front, lazy streams & pool` (vs 40.09% in `ra <=> rb`), and delivered `induce_lazy_splice` (−13.94% `Ir`, 0.8816× container wall). Neither modified `read_top!`/`read_bottom!` or `settle_top!`/`settle_bottom!`.
- **Concurrent live investigations (strictly disjoint, untouched here):** `cells-width1-tie-batching` (T95 width-1 tie streaks), `cells-step-outcome-lookahead` (T96 step-outcome lookahead), `cells-splice-transition-audit` (transition/Bcm audit), `cells-lazy-tie-conservation-spills` (deferred tie settlement & spill elimination), `cells-tie-phase-direct-transfer` (tie↔phase transfers + free-pool chain splice), `cells-eager-splice-tie-zip-and-prefetch` (eager `splice_geo`). None touches branchless `TAG` stream dispatch or branchless `settle_*`.
- **What changed:** Rust 1.88+ stabilized `core::hint::select_unpredictable` (our toolchain is `rustc 1.100.0`), guaranteeing x86-64 `cmov` emission; combined with `#2946`'s existing `PAD = 4096` / `BPAD = 128` padding regions as zero sentinels + disjoint scratch sinks, we can test true branchless `TAG` dispatch and branchless settlement with zero extra memory, zero grammar/writer change, and exact bit-for-bit parity.

### 3. Form of result sought

- **(a) Exact memory-safety invariant proof & constructive counterexamples:** Formal proof of the zero-sentinel (`base[0..20]`, `bb[0..8]`) and disjoint scratch-sink (`base[64..84]`, `bb[64..72]`) invariants, plus two deterministic unit-test counterexamples proving exact failure on (i) dirty `out[0..8]` across reused block buffers without entry zeroing, and (ii) overlapping scratch sink and zero sentinel.
- **(b) Real 233-block Wikidata stream-tag predictability census:** Exact stream read counts (`'fresh` vs `$settle = true`, top vs bottom), `TAG` hit rates, and order-1 Markov predictability on all 233 pinned Wikidata blocks.
- **(c) Bit-exact executable Rust ablation, `objdump` `cmov` audit, Callgrind counters, and paired container timing:** Standalone probe crate under `research/synthesis/cells-lazy-branchless-tag-stream/` (zero `src/` edits, zero workstation queue edits) reporting all 5 arms (plus at most 1 lean refinement if warranted).
- **(d) Clear disposition under frozen decision rule:** Determine whether branchless `TAG` + settlement earns a distinct workstation i9 diagnostic follow-up (`CANDIDATE`), is a mixed latency/instruction trade-off (`MIXED / MARGINAL`), or hits a concrete boundary (`OBSTRUCTION / BOUNDARY`, e.g., `cmov` critical-path latency / register spills / speculative-load cost outweighing the eliminated `Bcm`).

### 4. Checks and frozen decision rule

- **Correctness (mandatory, zero failures allowed):**
  - Exhaustive small columns: every binary column $n \le 10$ (18,434 cases, every primary) and every ternary column $n \le 7$ (21,324 cases, every primary), verifying byte-exact decoded output against direct LF walk AND bit-for-bit identical arena bytes, rule records, cell count, and `lz.peak` against verbatim `#2946` `lazy_splice`.
  - Multi-block buffer-reuse test (reusing the same `ProbeKernel` and `out: Vec<u8>` across consecutive blocks after `write_owned` overwrites `out[0..n]`) for every arm.
  - All 5 repository guard corpora (`text`, `runs`, `pattern`, `records`, `random`) and all 431 Wikidata blocks (233 large blocks ≥ 65,536 rows), bit-exact against direct LF walk and verbatim `#2946` `lazy_splice`.
  - Two constructive counterexample unit tests proving failure when invariants (i) or (ii) are broken.
  - `objdump -d` verification that `btag_*` arms actually eliminate the `e & TAG` (and `settle_*`) branches in favour of `cmov`.
- **Measurement (container-only, strictly separated from i9 workstation evidence):**
  - Deterministic Callgrind (`--cache-sim=yes --branch-sim=yes --collect-atstart=no --toggle-collect='*induce_lazy*'`, Comet Lake private L1/L2 geometry `I1=32768,8,64`, `D1=32768,8,64`, `LL=262144,4,64`) on the exact `#2946` 24-block Wikidata slice (`every=10, min_rows=65536`, 2,979,262 cells).
  - Interleaved paired container wall timing across all 233 Wikidata blocks (7 rounds, rotated/reversed arm order, reporting median and `[min, max]` paired ratio vs `lazy_splice`, clearly flagged as 2-vCPU Xeon container evidence, NOT i9).
- **Frozen decision rule:**
  - `CANDIDATE` (earns a distinct i9 diagnostic follow-up): 0 exactness failures, Callgrind `Bcm` reduced by ≥ 20% with `Ir` ≤ 1.05× (matching the journal's branch-removal gate), AND paired container induction median ratio ≤ 0.96× across ≥ 6/7 rounds.
  - `MIXED / MARGINAL`: 0 exactness failures and `Bcm` reduced by ≥ 15%, but either `Ir` > 1.05× or container wall ratio in `(0.96, 1.02)` (real `Bcm` drop, but register-spill/`Ir` or container Xeon latency offsets the gain; real i9 Comet Lake ROB/branch-mispredict penalty may differ).
  - `OBSTRUCTION / BOUNDARY`: all branchless arms either fail to cut `Bcm` by ≥ 15% (e.g., due to migration) or regress container wall time (`> 1.02×`).

### 5. Finite effort budget

One self-contained probe crate under `research/synthesis/cells-lazy-branchless-tag-stream/` plus `findings.tsv`, `data/` tables, one delta, and exact-head PR. Zero edits to `src/`, T95/T96/packets/writer, or workstation queue files. Target completion within one session.

---

## Results

**Verdict under frozen decision rule: `OBSTRUCTION / BOUNDARY` for zero-sentinel branchless `TAG` stream dispatch + branchless settlement in `#2946` `induce_lazy_splice`.** (Plus one incidental positive finding from the pure control arm `lazy_splice_split`: **−6.18% `Ir`**, **−4.52% `Bc`**, **−1.11% `Bcm`**, **0 `cmov`s**.)

- **Zero exactness failures across 40,210 verified blocks/columns (all 6 arms bit-for-bit identical on rules, arena bytes, `lz.peak`, and decoded output with reused buffers):**
  - 18,434 exhaustive binary columns ($n \le 10$, every primary) + 21,324 exhaustive ternary columns ($n \le 7$, every primary) = 39,758 small columns;
  - All 431 Wikidata blocks (27,447,503 cells; corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`);
  - All 21 blocks across all 5 repository guard corpora (`text`: 8 blocks / 3,004,816 cells; `runs`: 1 / 46,109; `pattern`: 6 / 700,055; `records`: 3 / 2,399,994; `random`: 3 / 1,999,964).
- **Both constructive counterexamples pass (`src/lib.rs` unit tests):**
  1. Omitting entry `wr64(bb, 0, 0)` fails on dirty reused `out[0..8]` (`[2, 0, 1, 2, 0, 1, 1, 0]`, `p = 0`) after `write_owned` overwrites `out[0..n]` and `slots_lazy` skips resizing/zeroing `out[0..8]`.
  2. Pointing dummy branchless `settle_*` writes to offset `0` instead of disjoint `SCRATCH_BASE = 64` / `SCRATCH_BB = 64` poisons the zero sentinel `bb[0..4]` with non-zero `TAG | cand` on the first settled `'fresh` iteration (`[0, 1, 2, 0, 2, 1, 0, 1, 2, 1, 0, 2]`, `p = 0`).

---

### A. Real 233-block Wikidata stream-tag predictability census (`data/wikidata_233_tag_census.tsv`)

Corpus: pinned `bench/wikidata.json` (233 blocks $\ge 65{,}536$ rows, 209,697,662 rows, 15,141,618 letters, 27,439,756 cells, 15,141,618 `'fresh` iterations, 233 closed-letter exits).

| Stream / Site | Total hits | Share | `e & TAG != 0` (`%`) | Markov-1 `P(0\|0)` | Markov-1 `P(1\|1)` | Markov-1 accuracy (error) |
|---|---:|---:|---:|---:|---:|---:|
| `'fresh` TOP slot (`s != 0`) | 2,029,163 | 13.40% of `'fresh` | — | — | — | — |
| **`'fresh` TOP stream (`s == 0`)** | **13,112,455** | **86.60% of `'fresh`** | **6,997,447 (53.36%)** | **0.6449** | **0.6897** | **66.88% (33.12% error)** |
| `'fresh` BOT slot (`s != 0`) | 2,813,257 | 18.58% of `'fresh` | — | — | — | — |
| **`'fresh` BOT stream (`s == 0`)** | **12,328,361** | **81.42% of `'fresh`** | **5,819,960 (47.21%)** | **0.9976** | **0.9973** | **99.75% (0.25% error)** |
| Strict-phase TOP stream (`$settle=true`) | 2,029,163 | — | 1,383,145 (68.16%) | — | — | — |
| Strict-phase BOT stream (`$settle=true`) | 2,813,257 | — | 941,066 (33.45%) | — | — | — |

| Settlement site | Unsettled hits (`& ENTRY != 0`) | `free == 0` hits | `free == 0` share |
|---|---:|---:|---:|
| **`settle_top`** | **6,115,008** | **233** | **0.0038%** (exactly 1 per block — initial letter!) |
| **`settle_bot`** | **6,508,401** | **3,011,645** | **46.27%** |

**Why the extreme asymmetry exists:**
1. **`fresh BOT` scans `BPAD[kb]` sequentially backwards in source order**, so consecutive bottom letters sit in long contiguous runs of already-visited vs unvisited entries (`P(0|0) = 0.9976`, `P(1|1) = 0.9973`, **0.25% error**).
2. **`fresh TOP` jumps via `BPAD[nt[tby[ti]]]` across symbol buckets**, destroying spatial correlation (`P(0|0) = 0.6449`, `P(1|1) = 0.6897`, **33.12% irreducible Markov-1 error** — 132× higher error rate than bottom!).
3. **`settle_top` almost never sees `free == 0` (233 / 6.115M = 0.0038%)** because every tie pushes one pair via `give!(fa, fb)` right before `continue 'fresh;`, guaranteeing at least one pair on `free` at the start of every `'fresh` iteration after iteration 1. When both fronts are unsettled, `settle_top` consumes that pair, leaving `free == 0` for `settle_bot` 46.27% of the time.

---

### B. `objdump -d` codegen audit (`data/objdump_audit.tsv`) & deterministic Callgrind (`data/callgrind_24blocks_l2.tsv`)

Geometry: Comet Lake private L1/L2 (`I1=32768,8,64`, `D1=32768,8,64`, `LL=262144,4,64`, `--cache-sim=yes --branch-sim=yes --collect-atstart=no --toggle-collect='*induce_lazy_splice*'`) on the exact `#2946` 24-block Wikidata slice (`every=10, min_rows=65536`, **2,979,262 cells**). Baseline `lazy_splice` reproduces `#2946`'s `Ir` to the single instruction (`283,641,061`).

| Arm | `objdump` (`insns` / `cmov` / `jcc` / `rsp`) | `Ir` (`Ir/cell`, ratio) | `Dr` ratio | `Dw` ratio | `D1m` / `DLm` | `Bc` ratio | **`Bcm` (ratio)** |
|---|---:|---:|---:|---:|---:|---:|---:|
| `lazy_splice` (`#2946` baseline) | 1059 / 0 / 77 / 283 | 283,641,061 (95.21, 1.0000×) | 1.0000× | 1.0000× | 1.000× | 1.0000× | 1,484,000 (1.0000×) |
| **`lazy_splice_split` (pure control)** | **1029 / 0 / 75 / 269** | **266,124,704 (89.33, 0.9382×, −6.18%)** | 1.0235× | **0.9993×** | 1.000× | **0.9548×** | **1,467,455 (0.9889×)** |
| `lazy_splice_btag_read_only` | 1037 / 6 / 73 / 278 | 321,116,272 (107.78, 1.1321×) | 1.2471× | 1.0107× | 1.001× | 0.8652× | **1,477,841 (0.9958×)** |
| `lazy_splice_btag_full` | 1105 / 24 / 71 / 307 | 394,836,556 (132.53, 1.3920×) | 1.5677× | 1.3372× | 1.001× | 0.8211× | **1,184,204 (0.7980×, −20.20%)** |
| `lazy_splice_btag_top_only` | 1080 / 12 / 74 / 326 | 330,306,067 (110.87, 1.1645×) | 1.3570× | 1.2333× | 1.001× | 0.8871× | **1,201,649 (0.8097×, −19.03%)** |
| `lazy_splice_btag_top_lean` | 1006 / 8 / 71 / 270 | 324,514,550 (108.92, 1.1441×) | 1.3773× | 1.2071× | 1.001× | 0.8871× | **1,196,574 (0.8063×, −19.37%)** |

---

### C. Interleaved paired container wall timing (`data/container_bench_233blocks.tsv`, `data/container_bench_233blocks.txt`)

> **Environment warning:** Container-only measurement on a shared 2-vCPU Intel(R) Xeon(R) CPU @ 2.30 GHz VM under concurrent peer load (`load average: 5.15`, `rustc 1.100.0`, `lto = "fat"`, `codegen-units = 1`). Strictly separate from workstation i9-10900K evidence; all 6 arms rotated/reversed per round across 7 interleaved rounds on all **233 Wikidata blocks** (27,439,756 cells), exact fold parity asserted every round.

| Arm | Median ms | `[min, max]` ms | Paired ratio median `[min, max]` vs `lazy_splice` | Rounds faster |
|---|---:|---|---:|---:|
| `lazy_splice` (`#2946` baseline) | 1818.00 | `[1749.55, 2059.72]` | 1.0000× | — |
| **`lazy_splice_split` (pure control)** | **1724.97** | **`[1594.91, 1890.29]`** | **0.9264× `[0.9021, 1.0398]`** | **6 / 7** |
| `lazy_splice_btag_read_only` | 1889.59 | `[1854.44, 2162.06]` | 1.0713× `[0.9174, 1.1893]` | 1 / 7 |
| `lazy_splice_btag_full` | 2215.32 | `[2135.00, 2464.70]` | 1.2619× `[1.0383, 1.3557]` | 0 / 7 |
| `lazy_splice_btag_top_only` | 1936.73 | `[1829.09, 2160.26]` | 1.0741× `[0.9086, 1.2291]` | 1 / 7 |
| `lazy_splice_btag_top_lean` | 1910.91 | `[1794.65, 2124.37]` | 1.0726× `[0.8756, 1.2087]` | 2 / 7 |

*(An earlier 5-arm pre-refinement run under lighter load gave the exact same ordering: `split` 0.9938× 4/7, `read_only` 1.0835× 0/7, `top_only` 1.1715× 1/7, `full` 1.2035× 1/7.)*

---

### D. Mechanism diagnosis, what changed in the programme picture, and next concrete step

1. **Misprediction-migration law (proved empirically):** `lazy_splice_btag_read_only` deletes 4.18M conditional branches (`−13.48% Bc`) yet leaves `Bcm` virtually unchanged (`−0.42%`): 98.0% of the removed `e & TAG` mispredictions migrate 1-for-1 into the downstream `settle_top` / `settle_bottom` `ENTRY` checks. Any branchless attack on `e & TAG` must simultaneously eliminate the downstream `settle_top` branch (which only happens if settlement is either made branchless or eliminated altogether).
2. **Quantitative obstruction bound for branchless `TAG` + branchless `settle`:** Targeting only the 33.12%-error top stream and cold-splitting `free == 0` (`btag_top_lean`, **8 `cmov`s**, fewer stack spills than baseline `270 < 283`) eliminates **−19.37% of all `Bcm`** (−287,426 mispredictions, 95.9% of `btag_full`'s −20.20% total), yet still executes **+40.87M `Ir` (+14.41%)**, **+21.92M `Dr` (+37.73%)**, and **+10.41M `Dw` (+20.71%)** — **142 extra instructions and 112 extra L1 memory ops per eliminated misprediction**, ~2.5–3× above the Comet Lake branch-mispredict break-even (~50–65 uops / ~17 cycles). This closes zero-sentinel `cmov` conversion of `read_top!`/`settle_top!` cleanly: do not spend i9 capacity on branchless `TAG` + branchless `settle`.
3. **Why the incidental pure control (`lazy_splice_split`) wins for free:** Splitting the merged `'fresh` macro (`if s == 0 { ... } if s != 0 { ... }`) into `if s != 0 { slot } else { stream }` removes the redundant trailing `if s != 0` branch and its phi-merged register lifetime, cutting **−6.18% `Ir` (95.21 → 89.33 Ir/cell)**, **−4.52% `Bc`**, **−1.11% `Bcm`**, and **−14 `rsp_ops`** with **0 `cmov`s** and zero new invariants.
4. **Programme picture & next step:**
   - The 52.24% front/stream/pool `Bcm` share in `induce_lazy` sits almost exclusively in `'fresh` **top** stream reads (33.12% Markov-1 error vs 0.25% on bottom), and cannot be cheaply removed by `cmov` if `settle_top` still pays unconditional speculative `free` reads and scratch writes.
   - The free 10-line `'fresh` `if s != 0 {} else {}` split (`lazy_splice_split`, −6.18% `Ir` on top of `#2946`) should be folded directly into any future production/i9 port of `#2946` `induce_lazy_splice` (bringing combined lazy induction `Ir` from 110.63 → 95.21 → **89.33 Ir/cell**, a **−19.25% total `Ir` reduction** over shipped `induce_lazy`, with zero `cmov`s, zero extra memory, and unchanged rules/writer).

---

### E. Reproduce

```sh
# 1. Exhaustive small-column verification (39,758 binary/ternary cases) + 2 constructive counterexamples
cargo test --release --manifest-path research/synthesis/cells-lazy-branchless-tag-stream/Cargo.toml -- --nocapture
cargo clippy --release --all-targets --manifest-path research/synthesis/cells-lazy-branchless-tag-stream/Cargo.toml -- -D warnings

# 2. Build release binary and extract pinned 233-block Wikidata corpus (SHA-256 82f65ace...)
cargo build --release --manifest-path research/synthesis/cells-lazy-branchless-tag-stream/Cargo.toml
BIN=research/synthesis/cells-lazy-branchless-tag-stream/target/release/cells-lazy-branchless-tag-stream
"$BIN" extract-wikidata <WINDOWS_DIR> <OUT>/wikidata.bz2

# 3. 233-block stream-tag census, 431-block Wikidata + 5 guard corpora bit-exact verify, and 7-round bench
"$BIN" census <OUT>/wikidata.bz2 65536 research/synthesis/cells-lazy-branchless-tag-stream/data/wikidata_233_tag_census.tsv
"$BIN" verify <OUT>/wikidata.bz2 1
"$BIN" bench <OUT>/wikidata.bz2 7 65536

# 4. Deterministic Callgrind L1/L2 + branch simulation (24 real Wikidata blocks, 2,979,262 cells)
for arm in lazy_splice lazy_splice_split lazy_splice_btag_read_only lazy_splice_btag_full lazy_splice_btag_top_only lazy_splice_btag_top_lean; do
  valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*induce_lazy_splice*' \
    --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
    "$BIN" callgrind-target "$arm" <OUT>/wikidata.bz2 10 65536
done
```
