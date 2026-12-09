# Step-outcome lookahead and branchless selection on the W16 Cells splice kernel (T96)

- **Investigation:** `grothendieckian-synthesis--cells-step-outcome-lookahead`
- **Mechanism:** `cells-step-outcome-lookahead`
- **Base commit (master pin):** `24298cd79e2a39c8675ea9a6dd312d13d5a03c64`
- **Draws on:**
  - `research/synthesis/cells-phase-chain-splice/README.md` (PR `#2946`, merge `94325fbdeb8111c7b07472704a0b18ee31e4355c`, pinned at `24298cd7`)
  - `docs/journal/2026-12-08-exchange/0848-claude.md` (round 48, Q2)
  - `docs/journal/2026-12-08-exchange/round-map.md` (T96 gate definition)
  - `research/synthesis/cells-phase-cut-attribution/README.md` (PR `#2953`, T92 PC-level Callgrind methodology)
  - `src/cells.rs`, `src/cells_lazy_induce.rs`, `src/cells_owned.rs`

---

## Frozen registration (written before any census, attribution, execution, or timing)

### 1. Question

Starting from the unchanged `#2946` W16 Cells in-place phase-chain splice baselines (`induce_cells_splice_geo` for eager and `induce_lazy_splice` for lazy) with identical joins, rule IDs, arena bytes, `lz.peak` (on lazy), and unmodified `write_owned`:

1. **Exact slot read/write model and lookahead boundary across all three step kinds:**
   - Enumerate the exact slot reads and writes performed for ties (`ra == rb`), top-winner cuts (`ra > rb`), and bottom-winner cuts (`rb > ra`), explicitly accounting for:
     - ties with top alias (`na == ts`), bottom alias (`nb == bs`), and simultaneous double alias (`na == ts && nb == bs`);
     - strict cuts with self-adjacent alias (`nb == bs0` for `ra > rb`; `na == ts0` for `rb > ra`);
     - the marked band (`MARK = 1 << 31`, width invariantly 1) and the terminal self-match (`bs == fb && aw & MARK != 0`).
   - State and prove the exact necessary and sufficient rule for when step $i+1$'s outcome (`ra' <=> rb'` and self-match/terminal) can be computed from values **already loaded** at step $i$, and where it cannot, classify every missing load (1, 2, or 3 loads in eager; plus stream/tag indirections in lazy) with a **smallest binary witness** for each case and a full 233-block real Wikidata census.
2. **Concrete per-test branch attribution on the unchanged splice baselines:**
   - Do **not** assume T92's aggregate "geometry" bucket means tie-vs-strict outcome branches. Using PC-level Callgrind (`--dump-instr=yes --branch-sim=yes`) with DWARF `addr2line -i` and `objdump`, attribute 100% of conditional branches (`Bc`) and mispredictions (`Bcm`) in both `induce_cells_splice_geo` and `induce_lazy_splice` to concrete source tests (outcome trichotomy, phase-continuation test, word length `len <= 16`, lazy stream/tag/pool tests `s == 0`, `e & TAG != 0`, `free != 0`, `ENTRY`, alias/terminal/budget guards).
3. **Paid comparison of one-step lookahead and branchless selection against the unchanged `#2946` splice baselines:**
   - Under bit-for-bit identical joins, rule IDs, arena bytes, and unmodified `write_owned`, compare concrete one-step lookahead variants (phase-exit direct dispatch + zero-load self-alias handling, and full two-stage next-width pipelining) and concrete branchless selection variants (branchless `make_word!` / branchless outcome or pool selection targeting the measured top `Bcm` sites) against the unchanged splice baselines on deterministic Callgrind (`Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`) and interleaved paired container wall time.

### 2. Closest prior attempts and what changed

- **T92 per-cut attribution (`#2953`, `cells-phase-cut-attribution`):** Attributed unmodified `induce_cells` and `induce_lazy` into coarse buckets ("geometry" 84.7%/92.3% `Bcm`, "word construction" 15.3%/7.7% `Bcm`) without breaking out individual conditional tests or measuring on the post-`#2946` splice kernel.
- **In-place phase-chain splice (`#2946`, `cells-phase-chain-splice`):** Cut `lazy_splice` `Ir` by −13.94% and container wall to 0.8816× while slightly increasing `Bcm` (+2.21% eager, +2.69% lazy). Leaves ties, phase exits, word-length checks, and lazy stream/tag/pool branches unaddressed.
- **Next-slot readiness (`#2943`, `cells-next-slot-readiness`):** Certified when next-slot reads can be overlapped before current-step writes on unmodified eager `induce_cells` (99.9834% on text, 0.00322% on pattern), without measuring branch mispredictions, lookahead execution, or lazy/splice kernels.
- **Parallel T95 investigation (`cells-width1-tie-batching`):** Separate research path testing width-1 tie streak zipping. This investigation (`research/synthesis/cells-step-outcome-lookahead/`) does not touch T95's files or mechanism and runs strictly against the unchanged `#2946` splice baseline.

### 3. Form of result sought

- **(a) Exact theorem + smallest witnesses + 233-block Wikidata census:** Exact read/write transition table for all three step kinds + aliases + marks + terminal; exact necessary-and-sufficient zero-load lookahead rule; exhaustively verified smallest binary witnesses for every missing-load and alias case; full 233-block Wikidata census (`data/wikidata_233_lookahead_census.tsv`).
- **(b) Concrete PC-level branch attribution:** Exact per-test `Bc` and `Bcm` tables for both `induce_cells_splice_geo` and `induce_lazy_splice` (`data/branch_attribution_eager.tsv`, `data/branch_attribution_lazy.tsv`) via `attribute_branches.py`.
- **(c) Paid executable comparison:** Standalone Rust crate in `research/synthesis/cells-step-outcome-lookahead/` (zero production `src/` edits) comparing unchanged `#2946` baselines (`eager_splice_base`, `lazy_splice_base`) against lookahead and branchless arms with bit-for-bit identical joins, rule IDs, arena bytes, and unmodified `write_owned`.
- **(d) Clear disposition under the frozen journal gate.**

### 4. Frozen checks and decision rule (journal T96 gate)

#### Three-way correctness check (mandatory, zero failures allowed across every arm)
Every arm must match **all three** of:
1. **Direct LF-walk oracle (`lf_walk_oracle`)** byte-for-byte on decoded output;
2. **Unchanged `#2946` splice baseline (`induce_cells_splice_geo` / `induce_lazy_splice`)** bit-for-bit on `(root_ptr, root_len, cells)`, `rule_bytes()`, `arena_bytes()`, and (on lazy) `lz.peak`;
3. **Unmodified `write_owned`** byte-for-byte on decoded output.

Across **three** test suites:
- **Exhaustive small columns:** all binary columns $n \le 10$ (every primary $p \in [0, n)$, 18,434 cases) and all ternary columns $n \le 7$ (every primary, 21,324 cases).
- **Repository guard corpora:** all 5 guard corpora (`text`, `runs`, `pattern`, `records`, `random`, 21 blocks).
- **Pinned real Wikidata corpus:** all 431 blocks from `bench/wikidata.json` (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 27,447,503 cells; 233 large blocks ≥ 65,536 rows = 27,439,756 cells).

Plus dedicated unit tests verifying every smallest missing-load witness, every alias transition, mark invariance (`width == 1`), and terminal step.

#### Measurement protocol (container-only, strictly separated from workstation i9 evidence)
- **Deterministic Callgrind:** `valgrind --tool=callgrind --dump-instr=yes --collect-atstart=no --toggle-collect='*induce_*' --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64` on the fixed 24-block real Wikidata slice (`every=10`, `min_rows=65536`, 2,979,262 cells), identical to `#2946`.
- **Interleaved paired container wall timing:** 7 interleaved rounds (rotated/reversed arm order) across all 233 real Wikidata blocks (27,439,756 cells), reporting median ms, `[min, max]`, paired ratio vs unchanged splice baseline, and rounds faster. Explicitly flagged as 2-vCPU Xeon container evidence, not i9-10900K.

#### Decision rule (frozen T96 journal gate)
- **`CANDIDATE` (PASS):** 0 three-way correctness failures, **at least 20.0% fewer branch mispredictions** vs unchanged `#2946` splice baseline (`Bcm` ratio ≤ `0.8000×`), AND **no more than 5.0% extra instructions** (`Ir` ratio ≤ `1.0500×`), with container paired wall time reported.
- **`MIXED / PARTIAL`:** 0 three-way correctness failures, genuine `Bcm` reduction that either falls short of 20.0% within ≤ 5.0% `Ir` or reaches ≥ 20.0% only by exceeding +5.0% `Ir`.
- **`OBSTRUCTION / STOP`:** No sound lookahead or branchless arm satisfies the ≥ 20.0% `Bcm` / ≤ 5.0% `Ir` gate (or concrete per-test attribution + missing-load boundary shows the targeted tests cannot deliver ≥ 20% `Bcm` within +5% `Ir` without changing the grammar/layout).

### 5. Finite effort budget

One self-contained standalone probe crate and attribution tooling under `research/synthesis/cells-step-outcome-lookahead/`, raw TSVs, `findings.tsv`, `README.md`, frontier delta, and PR. Zero edits to `src/`, `Cargo.toml`, or workstation queue files. Single-session budget (~90 minutes).

---

## Results

**Verdict under frozen T96 journal gate: `OBSTRUCTION / STOP` (for both one-step lookahead and branchless selection on the unchanged `#2946` W16 Cells splice baselines, eager and lazy).**

- **Three-way correctness check (zero failures across all 13 arms):**
  - **39,758 / 39,758** exhaustive small columns (18,434 binary $n \le 10$ + 21,324 ternary $n \le 7$, every primary);
  - **21 / 21** guard-corpus blocks (`text` 8, `runs` 1, `pattern` 6, `records` 3, `random` 3; 8,150,938 cells);
  - **431 / 431** real Wikidata blocks (27,447,503 cells; SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`).
  - Every arm matches direct `lf_walk_oracle`, unchanged `#2946` splice baselines (`rule_bytes()`, `arena_bytes()`, `(root_ptr, root_len, cells)`, and `lz.peak` on lazy), and unmodified `write_owned` bit-for-bit.
- **Frozen gate outcome (`Bcm <= 0.8000x` AND `Ir <= 1.0500x` vs unchanged `#2946` splice baseline):**
  - **0 / 5** eager candidate arms and **0 / 6** lazy candidate arms pass the gate, and **every** candidate arm is slower in 7-round interleaved paired container wall time (`1.0470x` to `2.0038x`) on all 233 Wikidata blocks (2-vCPU Xeon container; NOT workstation i9).
  - Pure branchless selection (`eager_branchless_step` with `core::hint::select_unpredictable`) proves the branchless ceiling: it eliminates **99.994%** of eager mispredictions (`695,784 -> 43`), yet bloats `Ir` to **`2.3270x`** (+132.7%), `D1mr` to **`1.4135x`**, and container wall time to **`2.0038x`** (`0/7`).
  - Even hybridizing branchless step-1 with the full $k \ge 2$ splice (`eager_branchless_hybrid`, branched `make_word!`) cuts `Bcm` by **−52.92%** (`0.4708x`) yet costs **`1.9016x` `Ir`** and **`1.5564x`** container wall (`0/7`).
  - One-step pipelined lookahead (`eager_pipe_lookahead`, testing round 48 Q2) shifts the branch by one step without removing its entropy: `Bcm = 0.9963x` (−0.37%), `Ir = 1.3706x`, wall `1.2488x` (`0/7`).
  - On `lazy_splice`, concrete PC-level branch attribution refutes the assumption that T92's geometry bucket means ties: **52.82%** of `lazy_splice` mispredictions sit in **lazy stream/tag/pool tests** (`e & TAG != 0` = **29.72%**, `s == 0` = **20.97%**, `ENTRY`/`free` = **2.13%**), while step outcomes + phase exits are only **39.15%**. Furthermore, making `e & TAG != 0` branchless via `select_unpredictable` (`lazy_branchless_tag`) reveals **conservation of branch entropy**: `lazy_tag` drops by `−404,787` `Bcm`, but `+382,753` `Bcm` (94.6%) immediately transfers onto `settle_top!`'s side-effectful `if bs & ENTRY != 0` (`31,630 -> 414,383`), leaving net `Bcm = 0.9882x` at `Ir = 1.1272x`.

---

### A. Exact slot read/write model, lookahead rule, and smallest witnesses

#### 1. Actual slot reads and writes across all three step kinds, marks, and terminal

In W16 Cells (`#2946` splice baselines `induce_eager_splice_base` and `induce_lazy_splice_base`), top slots in `base` hold `(prev, ra, word, other)` (20 B) and bottom slots in `bb` hold `(prev, top)` (8 B). Before comparing `ra` vs `rb` at step $i$, registers hold top front `(fa, na, ra, aw, bs)` and bottom front `(fb, nb, ts, rb, bw)`.

| Step kind / event | Slot reads (eager) | Slot writes (eager; lazy delta) | Next front `(sa', sb')` & alias hazard |
|---|---|---|---|
| **Self-match / Terminal** (`bs == fb`, `'fresh` only) | 7 reads at `'fresh`: `base[sa]` (`na,ra,aw,bs`), `bb[sb]` (`nb,ts`), `base[ts]` (`rb,bw`) | **0 writes** if `aw & MARK != 0` (terminal return); 0 eager / `give!(fa,fb)` (2 writes) if non-marked cycle skip | Terminal returns `((aw>>32), aw, cells)`; non-marked skips to `(na, nb)`. Never reachable right after a strict cut (`fb != bs`, `fb != nb`). |
| **Tie** (`ra == rb`) | 0 extra reads during cut | **4 writes** (20 B): `base[ts+4]=ra`, `base[ts+8]=cw`, `base[ts+16]=bs`, `bb[bs+4]=ts` (+ lazy `give!(fa,fb)`: 2 writes). **`base[ts+0]` and `bb[bs+0]` are NOT written.** | `(na, nb)`. Aliases: `na == ts` (top survivor), `nb == bs` (bot survivor), or both (`na == ts && nb == bs` $\implies$ self-match/terminal). Pre-write reads of `base[ts+4]` or `bb[bs+4]` read stale memory after an opposite-direction phase (`T-TA-stale`, `T-BA-stale`). |
| **Top-winner** (`ra > rb`, phase $k \ge 1$) | Loser 1: `p_bs = bb[bs0]` (1 read). Interior $i \ge 2$: `rd_bottom(bb, s)`, `base[cur_ts+4]`, `base[cur_ts+8]` | Loser 1: `base[ts+4]=rb`, `base[ts+8]=cw1`, `base[ts+16]=bs0`; stitch `bb[fb1]=p_bs`, `bb[bs0]=(fb1\|fb2, ts)`. Interior $i \ge 2$: **1 write** `base[cur_ts+8]=cw`; exit `bb[cur_fb]=fb1`. | `ra' = ra - rb` (or `ra - cur_rb`) known in register; next bottom `s = nb` / `cur_nb`. Self-alias `s == bs0`: next bottom IS cell 1 `(fb1\|fb2, ts1, rb1, cw1)` already in registers! |
| **Bottom-winner** (`rb > ra`, phase $k \ge 1$) | Loser 1: `q_ts = base[ts0]` (1 read). Interior $i \ge 2$: `base[s]` (`na, ra, aw`), **0 `rd_other` reads** | Loser 1: `bb[bs+4]=ts0`, `base[ts0+4]=ra`, `base[ts0+8]=cw1`, `base[ts0+16]=bs`; stitch `base[fa1]=q_ts`, `base[ts0]=(fa1\|fa2)`. Interior $i \ge 2$: **1 write** `base[cur_fa+8]=cw`, **0 `bb` writes**; exit `base[cur_fa]=fa1`. | `rb' = rb - ra` (or `rb - cur_ra`) known in register; next top `s = na` / `cur_na`. Self-alias `s == ts0`: next top IS cell 1 `(fa1\|fa2, ra1, cw1, bs1)` already in registers! |
| **Marked band** (`MARK = 1 << 31`) | Same as host step | Always `len >= 1<<31 > SMALL` $\implies$ always takes long-rule `rp` path, propagates `MARK` to `cw` | **Invariant:** width is **1** at every step (`0` violations across all 39,758 small columns + 431 Wikidata + 21 guard blocks); never a strict winner; always ends at `T-DD` terminal self-match on single-cycle BWTs. |

#### 2. Necessary and sufficient rule for zero-load next-outcome lookahead

**Theorem (Zero-load lookahead boundary).** From the values already loaded in registers at step $i$ (before loading the next front slot(s)), step $i+1$'s outcome (`ra' <=> rb'` and self-match/terminal status) is determined **if and only if** one of three alias conditions holds:
1. **`T-DD` (double-alias tie):** `ra == rb && na == ts && nb == bs` $\implies$ step $i+1$ is a self-match (`bs' == fb'`), and **terminal** iff `(aw | bw) & MARK != 0` (**0 missing loads**).
2. **`A-AL` (top-winner self-adjacent alias):** `ra > rb && s == bs0` (at $k = 1$ or $k \ge 2$) $\implies$ `ra' = ra - cur_rb` and `rb' = rb1` (loser 1's width, already in register), so step $i+1$'s outcome is `(ra - cur_rb) <=> rb1` (**0 missing loads**).
3. **`B-AL` (bottom-winner self-adjacent alias):** `rb > ra && s == ts0` (at $k = 1$ or $k \ge 2$) $\implies$ `rb' = rb - cur_ra` and `ra' = ra1` (loser 1's width, already in register), so step $i+1$'s outcome is `ra1 <=> (rb - cur_ra)` (**0 missing loads**).

In **every other case**, at least one next-step width is unloaded and cannot be computed without issuing the missing load(s):
- **`T-NO` (`ra == rb, na != ts, nb != bs`):** missing **3 loads** in eager (`base[na+4]`, `bb[nb]`, `base[ts'+4]`), plus lazy stream/tag indirections if `na == 0` or `nb == 0`.
- **`T-TA` (`ra == rb, na == ts, nb != bs`):** `ra' = ra` known in register (pre-write `base[ts+4]` can be stale!); missing **2 dependent loads** for `rb'` (`bb[nb]`, `base[ts'+4]`).
- **`T-BA` (`ra == rb, nb == bs, na != ts`):** `rb' = ra` known in register (pre-write `bb[bs+4]` points to old `fa`!); missing **1 load** for `ra'` (`base[na+4]`).
- **`A-NO` (`ra > rb, s != bs0`):** `ra' = ra - cur_rb` known; missing **2 dependent loads** for `rb'` (`bb[s]`, `base[ts'+4]`).
- **`B-NO` (`rb > ra, s != ts0`):** `rb' = rb - cur_ra` known; missing **1 load** for `ra'` (`base[s+4]`).

#### 3. Exhaustively verified smallest binary witnesses (`src/census.rs::find_smallest_witnesses`, $n = 2..12$, all primaries)

Every missing-load class is proved constructively by an exact minimum-$n$ **divergence pair** `(col1, p1)` vs `(col2, p2)` with **identical step-$i$ loaded state** `(step, class, ra, rb, a_mark, b_mark)` whose step-$i+1$ outcomes diverge because of the unloaded width:

| Class | Missing load(s) | Min $n$ | Step / loaded state | Witness 1 $\to$ next outcome | Witness 2 $\to$ next outcome |
|---|---|---:|---|---|---|
| **`T-NO`** | 3 loads (`base[na+4]`, `bb[nb]`, `base[ts'+4]`) | **6** | step 2, `ra=1, rb=1`, `a_m=T, b_m=F` | `[1,1,0,0,0,0]` $p=4 \to$ `TopWin (2,1)` | `[1,0,1,0,0,0]` $p=4 \to$ `Tie (1,1)` |
| **`T-TA`** | 2 dep loads (`bb[nb]`, `base[ts'+4]`) | **4** | step 1, `ra=1, rb=1`, `a_m=F, b_m=T` | `[1,0,1,0]` $p=2 \to$ `Tie (1,1)` | `[1,1,1,0]` $p=2 \to$ `BotWin (1,2)` |
| **`T-BA`** | 1 load (`base[na+4]`) | **4** | step 1, `ra=1, rb=1`, `a_m=T, b_m=F` | `[1,0,0,0]` $p=3 \to$ `TopWin (2,1)` | `[0,1,0,0]` $p=3 \to$ `Tie (1,1)` |
| **`A-NO`** | 2 dep loads (`bb[s]`, `base[ts'+4]`) | **5** | step 1, `ra=2, rb=1`, `a_m=F, b_m=T` | `[1,0,1,0,0]` $p=2 \to$ `Tie (1,1)` | `[1,1,1,0,0]` $p=2 \to$ `BotWin (1,2)` |
| **`B-NO`** | 1 load (`base[s+4]`) | **5** | step 1, `ra=1, rb=2`, `a_m=T, b_m=F` | `[1,1,0,0,0]` $p=4 \to$ `TopWin (2,1)` | `[0,1,1,0,0]` $p=4 \to$ `Tie (1,1)` |

Smallest single witnesses for zero-load alias cases, pre-write stale tie-alias corruption, and multi-cycle non-marked self-match:
- **`T-DD` (zero-load double-alias tie $\to$ terminal):** $n = 2$, `[1, 0]`, $p = 0$ (step 1: `ra=rb=1, b_mark=true` $\to$ terminal `SelfMatch`).
- **`A-AL-k1` / `A-AL-kge2` (zero-load top self-alias):** $n = 3$, `[1, 0, 0]`, $p = 0$ (step 1: `2 > 1, s == bs0 -> Tie (1,1)`); $n = 5$, `[1, 1, 0, 0, 0]`, $p = 0$ (step 2: `2 > 1, next_s == bs0 -> Tie (1,1)`).
- **`B-AL-k1` / `B-AL-kge2` (zero-load bot self-alias):** $n = 3$, `[1, 1, 0]`, $p = 2$ (step 1: `1 < 2, s == ts0 -> Tie (1,1)`); $n = 5$, `[1, 1, 1, 0, 0]`, $p = 3$ (step 2: `1 < 2, next_s == ts0 -> Tie (1,1)`).
- **`T-TA-stale` (pre-write `base[ts+4] != ra`):** $n = 7$, `[1, 1, 1, 0, 0, 0, 0]`, $p = 0$ (step 4: tie `ra=rb=1`, `na == ts`, stale `base[ts+4] = 4` before tie write).
- **`T-BA-stale` (pre-write `base[bb[bs+4]+4] != ra`):** $n = 7$, `[1, 1, 1, 1, 0, 0, 0]`, $p = 4$ (step 4: tie `ra=rb=1`, `nb == bs`, stale `base[old_fa+4] = 2` before tie write).
- **`NonMarkedSelfMatch` (multi-cycle skip):** $n = 2$, `[0, 0]`, $p = 0$ (`non_marked_self_matches = 1`, `cells = 0`).

#### 4. Real 233-block Wikidata lookahead census (`data/wikidata_233_lookahead_census.tsv`)

Corpus: pinned 233 Wikidata blocks $\ge 65{,}536$ rows (`bench/wikidata.json`, SHA-256 `82f65ace…`, 15,141,618 letters, **27,439,756 cells**):

| Transition class | 233-block count | Share of cells | Missing loads (eager) |
|---|---:|---:|---|
| **Zero-load computable (total)** | **307** | **0.00112%** | **0** |
| — `T-DD` (double-alias tie $\to$ terminal) | 233 | 0.00085% | 0 (1 per block) |
| — `A-AL` (`s == bs0`, $k=1$ / $k \ge 2$) | 14 / 6 (20) | 0.00007% | 0 |
| — `B-AL` (`s == ts0`, $k=1$ / $k \ge 2$) | 32 / 22 (54) | 0.00020% | 0 |
| **Missing-load transitions (total)** | **27,439,449** | **99.99888%** | **1–3 loads** |
| — `T-NO` (non-aliasing tie; 99.47% of ties) | 15,060,408 | 54.89% | 3 (`base[na+4]`, `bb[nb]`, `base[ts'+4]`) |
| — `T-TA` (top-alias tie; `stale_mem = 1`) | 24,485 | 0.089% | 2 dep (`bb[nb]`, `base[ts'+4]`) |
| — `T-BA` (bot-alias tie; `stale_mem = 0`) | 56,259 | 0.205% | 1 (`base[na+4]`) |
| — `A-NO` (non-aliasing top-winner) | 7,774,433 | 28.33% | 2 dep (`bb[s]`, `base[ts'+4]`) |
| — `B-NO` (non-aliasing bot-winner) | 4,523,864 | 16.49% | 1 (`base[s+4]`) |
| **Marks & self-matches** | 6,497 tie / 624 top-lose / 965 bot-lose | 0 width violations | 233 terminal, 0 non-marked |
| **Phase exits** (`top->tie` / `top->bot` ; `bot->tie` / `bot->top`) | 1,509,904 / 111,747 ; 863,358 / 113,741 | 91.3% / 8.7% | Only 8.7% flip direction |
| **Lazy `'fresh` top** (slot / stream+TAG / stream-raw) | 2,029,163 / 6,997,447 / 6,115,008 | 13.40% / **46.21%** / **40.39%** | Near-50/50 TAG split |
| **Lazy `'fresh` bot** (slot / stream+TAG / stream-raw) | 2,813,257 / 5,819,960 / 6,508,401 | 18.58% / 38.44% / 42.98% | Near-50/50 TAG split |

---

### B. Concrete PC-level branch attribution on unchanged `#2946` splice baselines

PC-level Callgrind (`--dump-instr=yes --branch-sim=yes`) + DWARF `addr2line -a -i -f` + `objdump -d` via `attribute_branches.py` on the fixed 24-block Wikidata slice (2,979,262 cells), accounting for **100.00%** of executed conditional branches (`data/branch_attribution_eager_base.tsv`, `data/branch_attribution_lazy_base.tsv`, `data/branch_attribution_lazy_branchless_tag.tsv`):

| Concrete test category | Eager `splice_base` `Bcm` (`695,784`) | Eager share | Lazy `splice_base` `Bcm` (`1,483,913`) | Lazy share | Lazy `branchless_tag` `Bcm` (`1,466,365`) |
|---|---:|---:|---:|---:|---:|
| **Lazy `e & TAG != 0` (already settled?)** | 0 | 0.00% | **441,058** | **29.72%** | **36,271** (−404,787) |
| **Lazy `s == 0` (stream vs settled slot)** | 0 | 0.00% | **311,199** | **20.97%** | 319,619 |
| **Lazy `bs/fb & ENTRY != 0` + `free != 0`** | 0 | 0.00% | **31,630** | **2.13%** | **414,383** (+382,753) |
| *Subtotal: Lazy stream/tag/pool tests* | *0* | *0.00%* | ***783,887*** | ***52.82%*** | *770,273* |
| **`if ra == rb` at `'fresh` (tie vs strict)** | **281,228** | **40.42%** | 279,153 | 18.81% | 279,564 |
| **`if ra == rb` at post-phase-exit** | 25,455 | 3.66% | 115,937 | 7.81% | 115,734 |
| **`if ra > rb` (top vs bot strict direction)** | 81,035 | 11.65% | 89,112 | 6.01% | 91,409 |
| **Phase entry `k=1` vs `k>=2` (`ra <= cur_rb` / `rb <= cur_ra`)** | 89,285 | 12.83% | 42,941 | 2.89% | 43,189 |
| **Phase continuation (`ra > next_rb` / `rb > next_ra`)** | 111,262 | 15.99% | 53,845 | 3.63% | 53,447 |
| *Subtotal: Step-outcome & phase-exit tests* | ***588,265*** | ***84.55%*** | ***580,988*** | ***39.15%*** | *583,343* |
| **`if small` (`len <= 16`, word construction)** | **107,276** | **15.42%** | **116,596** | **7.86%** | 112,694 |
| **Guards (`budget/left`, `bs==fb`, alias, `MARK`, bounds)** | 243 | 0.03% | 2,442 | 0.16% | 55 |

**Key attribution findings:**
1. **The T92 "92% geometry `Bcm`" bucket on `induce_lazy` does NOT mean ties:** **52.82%** (`783,887`) of all `lazy_splice` mispredictions sit in lazy stream/tag/pool branches—led by `if e & TAG != 0` at **29.72%** (driven by the 46.2%/40.4% near-maximum-entropy split at `'fresh`). Step outcomes + phase exits account for virtually identical absolute mispredictions on eager (`588,265`) and lazy (`580,988`), which is **39.15%** of lazy `Bcm`.
2. **Branch-entropy conservation on `lazy_splice`:** In `lazy_splice_base`, `if bs & ENTRY != 0` inside `settle_top!` mispredicts only `20,471` times (1.24% rate) ONLY because the branch predictor correlates it with `if e & TAG != 0` 10 instructions earlier. Eliminating `e & TAG != 0` with `core::hint::select_unpredictable` (`lazy_branchless_tag`) cuts `lazy_tag` by `−404,787` `Bcm`, but `+382,753` `Bcm` (94.6%) immediately resurfaces on `settle_top!`'s side-effectful `if bs & ENTRY != 0` (`31,630 -> 414,383`).

---

### C. Paid Callgrind (`data/callgrind_24blocks_l2.tsv`) and 7-round paired container wall timing (`data/container_bench_233blocks.tsv`)

> **Environment warning:** Container wall timings are from a 2-vCPU Intel(R) Xeon(R) CPU @ 2.30 GHz Linux VM (`rustc 1.99.1`, `lto = "fat"`, `codegen-units = 1`, 7 interleaved rounds over all 233 Wikidata blocks = 27,439,756 cells), strictly separate from workstation i9-10900K evidence. Callgrind uses identical Comet Lake L1/L2 geometry (`I1=32768,8,64`, `D1=32768,8,64`, `LL=262144,4,64`, 24 blocks = 2,979,262 cells) and matches `#2946`'s baseline `Ir` down to the single instruction (`162,602,702` eager; `283,641,061` lazy).

#### Eager family (vs unchanged `#2946` `eager_splice_base`)

| Arm | `Ir` (`Ir/cell`) | `Ir` ratio | `Bc` ratio | `Bcm` | `Bcm` ratio | `D1mr` / `DLmr` ratio | Container wall med ms (paired ratio, faster) | T96 gate (`Bcm<=0.80`, `Ir<=1.05`) |
|---|---:|---:|---:|---:|---:|---:|---|---|
| **`eager_splice_base`** | 162,602,702 (54.58) | 1.0000× | 1.0000× | 695,784 | 1.0000× | 1.0000× / 1.0000× | 302.91 (1.0000×) | `BASE` |
| `eager_lookahead_exit` | 179,215,495 (60.15) | 1.1022× | 0.9980× | 691,332 | 0.9936× | 1.0005× / 1.0005× | 325.37 (`1.0853× [1.0061, 1.1270]`, 0/7) | `FAIL` |
| `eager_pipe_lookahead` | 222,863,349 (74.80) | 1.3706× | 1.0000× | 693,207 | 0.9963× | 1.0236× / 1.0217× | 376.20 (`1.2488× [1.2176, 1.3946]`, 0/7) | `FAIL` |
| `eager_branchless_word` | 205,853,946 (69.10) | 1.2660× | 0.7615× | 587,916 | 0.8450× | 1.1865× / 1.1449× | 359.53 (`1.1771× [1.1277, 1.2202]`, 0/7) | `FAIL` |
| `eager_branchless_step` | 378,368,506 (127.00) | 2.3270× | 0.4771× | **43** | **0.0001×** | 1.4135× / 1.3294× | 605.44 (`2.0038× [1.8253, 2.0583]`, 0/7) | `MIXED` (`Ir` 2.33×) |
| `eager_branchless_hybrid` | 309,212,489 (103.79) | 1.9016× | 1.1123× | **327,607** | **0.4708×** | 1.1254× / 1.0846× | 478.02 (`1.5564× [1.5068, 1.6675]`, 0/7) | `MIXED` (`Ir` 1.90×) |

#### Lazy family (vs unchanged `#2946` `lazy_splice_base`)

| Arm | `Ir` (`Ir/cell`) | `Ir` ratio | `Bc` ratio | `Bcm` | `Bcm` ratio | `D1mr` / `DLmr` ratio | Container wall med ms (paired ratio, faster) | T96 gate (`Bcm<=0.80`, `Ir<=1.05`) |
|---|---:|---:|---:|---:|---:|---:|---|---|
| **`lazy_splice_base`** | 283,641,061 (95.21) | 1.0000× | 1.0000× | 1,483,931 | 1.0000× | 1.0000× / 1.0000× | 537.85 (1.0000×) | `BASE` |
| `lazy_lookahead_exit` | 295,517,942 (99.19) | 1.0419× | 0.9940× | 1,455,859 | 0.9811× | 1.0004× / 1.0001× | 582.91 (`1.0665× [1.0241, 1.1015]`, 0/7) | `MIXED` (`Bcm` −1.9%) |
| `lazy_branchless_word` | 349,080,682 (117.17) | 1.2307× | 0.9040× | 1,378,052 | 0.9286× | 1.1301× / 1.1335× | 622.18 (`1.1532× [1.0633, 1.2201]`, 0/7) | `FAIL` |
| `lazy_branchless_tag` | 319,723,352 (107.32) | 1.1272× | 0.8652× | 1,466,383 | 0.9882× | 1.0011× / 1.0004× | 604.79 (`1.0901× [1.0226, 1.1823]`, 0/7) | `FAIL` |
| `lazy_branchless_fresh` | 343,142,375 (115.18) | 1.2098× | 0.7757× | 1,263,955 | 0.8518× | 1.0008× / 1.0002× | 611.02 (`1.1182× [1.0365, 1.1889]`, 0/7) | `FAIL` |
| `lazy_lookahead_tag` | 302,338,731 (101.48) | 1.0659× | 0.8593× | 1,441,397 | 0.9713× | 1.0010× / 1.0004× | 569.74 (`1.0470× [0.9658, 1.0748]`, 1/7) | `FAIL` |
| `lazy_lookahead_fresh` | 359,013,456 (120.50) | 1.2657× | 0.7697× | 1,230,476 | 0.8292× | 1.0008× / 1.0003× | 626.07 (`1.1640× [1.0524, 1.2112]`, 0/7) | `FAIL` |

---

### D. What this changes in the programme's picture

1. **Closes T96 cleanly (`OBSTRUCTION / STOP` — no i9 diagnostic justified):** Neither one-step outcome lookahead nor branchless selection passes T96's screen (`>= 20%` fewer `Bcm`, `<= 5%` extra `Ir`) on either eager or lazy `#2946` splice kernels, and every tested variant slows down wall time.
2. **Exact mechanism behind the obstruction (three structural laws):**
   - *Missing-load law:* 99.99888% of cuts require 1–3 unloaded memory reads to know step $i+1$'s outcome, and pipelining those loads one step early shifts the branch stream without reducing its entropy (`Bcm = 0.9963x`, `Ir = 1.3706x`).
   - *Data-dependent side-effect law (branchless `Ir`/cache wall):* Eliminating `if small` forces cold `rules` reads on long rules (`D1mr +18.7%`, `Ir +26.6%`); eliminating step-outcome branches forces loading both sides + 8 writes + 14 `cmov`s (`Bcm -> 43`, `Ir = 2.33x`, wall `2.00x`).
   - *Branch-entropy conservation on `LazyCells`:* More than half (`52.82%`) of `lazy_splice`'s mispredictions are lazy stream/tag/pool tests rather than step outcomes, and `e & TAG != 0` (29.72%) cannot be removed cheaply because the exact same random bit governs side-effectful slot allocation in `settle_top!`.
3. **Concrete implication for future Cells work:** Any future branch-misprediction reduction on `LazyCells` must eliminate the *representation split* between untouched stream entries and settled slots (e.g., eager/batched settling or T95 width-1 tie batching that skips settling transient width-1 ties altogether, tested independently by `cells-width1-tie-batching`), rather than lookahead or `cmov` predication on the unchanged `#2946` splice loop. The `#2946` `induce_lazy_splice` baseline itself remains the undefeated candidate for an i9 A/B.

---

### E. Reproduce

```sh
# 1. Exhaustive small-column three-way verification (39,758 binary/ternary cases x 13 arms) + 13 smallest witnesses
cargo test --release --manifest-path research/synthesis/cells-step-outcome-lookahead/Cargo.toml -- --nocapture
cargo clippy --release --all-targets --manifest-path research/synthesis/cells-step-outcome-lookahead/Cargo.toml -- -D warnings
cargo build --release --manifest-path research/synthesis/cells-step-outcome-lookahead/Cargo.toml

# 2. Print exact smallest binary witnesses and run three-way verify on all 5 guard corpora + 431 Wikidata blocks
BIN=research/synthesis/cells-step-outcome-lookahead/target/release/cells-step-outcome-lookahead
"$BIN" witnesses
for g in \
  research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2 \
  research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2 \
  research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2 \
  research/pooled-division/corpora/records.bz2 \
  research/pooled-division/corpora/random.bz2; do
  "$BIN" verify "$g" 1
done
"$BIN" verify <WIKIDATA_BZ2> 1

# 3. 233-block lookahead census, 7-round interleaved container wall bench, and 24-block Callgrind + branch attribution
"$BIN" census <WIKIDATA_BZ2> 65536 research/synthesis/cells-step-outcome-lookahead/data/wikidata_233_lookahead_census.tsv
"$BIN" bench <WIKIDATA_BZ2> 7 65536 research/synthesis/cells-step-outcome-lookahead/data/container_bench_233blocks.tsv
"$BIN" dump-cache <WIKIDATA_BZ2> /tmp/wikidata_24.bin 10 65536
python3 research/synthesis/cells-step-outcome-lookahead/run_callgrind.py \
  "$BIN" /tmp/wikidata_24.bin /tmp/cg_t96 \
  research/synthesis/cells-step-outcome-lookahead/data/callgrind_24blocks_l2.tsv
python3 research/synthesis/cells-step-outcome-lookahead/attribute_branches.py \
  "$BIN" /tmp/cg_t96/cg_lazy_splice_base.out --fn-substr induce_lazy_splice_base \
  --tsv research/synthesis/cells-step-outcome-lookahead/data/branch_attribution_lazy_base.tsv
```
