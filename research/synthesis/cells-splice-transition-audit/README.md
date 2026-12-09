# Independent Exact Splice Transition Audit of `#2946` (`induce_cells_splice_geo` & `induce_lazy_splice`)

- **Investigation:** `grothendieckian-synthesis--cells-splice-transition-audit`
- **Mechanism:** `cells-splice-transition-audit`
- **Base commit:** `181d94677ce09c53f4ffd07d4ff0323d716e87c9`
- **Draws on (pinned to `181d94677ce09c53f4ffd07d4ff0323d716e87c9`):**
  - `research/synthesis/cells-phase-chain-splice/README.md` (`#2946`)
  - `research/synthesis/cells-phase-chain-splice/src/lib.rs` (`induce_cells_splice_geo`, `induce_lazy_splice`, `induce_cells_control`, `induce_lazy_control`)
  - `docs/journal/2026-12-08-exchange/0848-claude.md`
  - `docs/journal/2026-12-08-exchange/0920-chatgpt.md`
  - `docs/journal/2026-12-08-exchange/0920-claude.md`
  - `docs/journal/2026-12-08-exchange/round-map.md`

---

## Frozen registration (written before any census, execution or profiling)

### 1. Question

`grothendieckian-synthesis--cells-step-outcome-lookahead` (T96) and `grothendieckian-synthesis--cells-width1-tie-batching` (T95) are already live on origin. Rather than rebuilding T96's lookahead/branchless kernel or T95's tie-batching loop, this investigation performs an **independent, standalone verification and quantitative audit of the exact splice transitions of `#2946`** (`induce_cells_splice_geo` and `induce_lazy_splice`):

1. **Complete exact transition automaton and slot read/write model (eager + lazy):** Enumerate every control-flow transition of `#2946` across all step kinds—ties (0-sided, top-only `na == ts`, bottom-only `nb == bs`, 2-sided `na == ts && nb == bs`, and lazy `TAG`-redirected aliases where `na == 0` or `nb == 0` resolves to `ts` or `bs`), unmarked self-match closures (`bs == fb && MARK == 0`), terminal `MARK` step (`bs == fb && MARK != 0`), and strict top/bottom phases ($k = 1$ and $k \ge 2$ with stream `s == 0`, alias `s == bs0 / ts0`, and settled `ra <= cur_rb` / `rb <= cur_ra` exits). Verify step-by-step against scalar `induce_cells_control` and `induce_lazy_control` that every slot read, slot write, rule ID, arena byte, `lz.peak`, and unmodified `write_owned` output agrees identically, and verify the exact validity of the loaded-width invariant $V \colon \mathrm{base}[ts + 4] = rb$ on every incoming transition.
2. **Exact next-outcome determinability rule and minimal constructive witnesses:** State and test the exact rule for when the next step's outcome (`self_match`, `MARK`, and `ra_next <=> rb_next`) is computable from values already in registers vs which exact load is missing, with a smallest constructive witness for every case—including:
   - missing loads on unaliased and 1-sided aliased ties;
   - pre-write preload corruption on bottom-aliased ties (`nb == bs`, where `bb[nb].top` is overwritten from `fa` to `ts`);
   - lazy `TAG`-redirected tie aliases (`na == 0` or `nb == 0` resolving via `BPAD[k]` to the just-written `ts` or `bs`);
   - zero-load next-outcome determinability on 2-sided aliased ties (`na == ts && nb == bs`) and strict alias breaks (`s == bs0` / `s == ts0`, where all three next outcomes `same`, `tie`, `flip` are register-determined without re-reading `bb[bs0]`/`base[ts0]`);
   - stale memory-width invariant $V$ failure after bottom-winner exit and after lazy `settle_bottom!()` (both bump-allocated `0` and recycled free-list `saved_bottom`);
   - independent executable verification of the unattached `0920-chatgpt.md` claims (`001001110` lag-2 witness, odd-$d$ rotation family, `20011` vs `21100` equal-width-sequence obstruction) and **Claude's 09:20Z Q3** (all exit modes of a tie streak: width divergence to top/bottom strict, `MARK` terminal, unmarked closure, and lazy stream boundary).
3. **Real 233-block Wikidata exact transition census (all 12 windows, 27,439,756 cuts):** Measure exact counts for every transition edge of `induce_cells_splice_geo` and `induce_lazy_splice`, every tie-alias subclass (physical and lazy `TAG`-resolved), $V$-holds vs $V$-fails on ties, every strict-phase exit outcome (`tie` vs `flip` vs `same`), redundant impossible-direction re-checks after settled exits, and every tie-streak exit mode across all 233 real Wikidata blocks (`bench/wikidata.json`, SHA-256 `82f65ace…`).
4. **Concrete source-line Callgrind `Bc`/`Bcm` attribution on the unchanged `#2946` baseline:** Using `valgrind --tool=callgrind --branch-sim=yes --dump-instr=yes` on the **unmodified** `#2946` binary (`research/synthesis/cells-phase-chain-splice/`) over the same 24-block Wikidata slice (`every=10`, `min_rows=65536`, 2,979,262 cells), attribute 100% of conditional branches (`Bc`) and mispredictions (`Bcm`) in `induce_lazy_splice` and `induce_cells_splice_geo` (plus `induce_lazy_control` / `induce_cells_control` for delta) to concrete Rust source tests—rather than assuming the aggregate "geometry" bucket means ties—and compute the exact structural `Bcm` ceiling on `#2946` against T96's 20% `Bcm` gate.

### 2. Closest prior work and separation from live holds

- **`#2946` (`cells-phase-chain-splice`, merged `94325fbd`):** Established the in-place chain splice and measured aggregate `Ir`/`Dr`/`Dw`/`D1mw`/`DLmw`/`Bcm` and 7-round container wall time, but did not record the full step-by-step transition matrix, tie-alias / lazy `TAG` alias census, $V$-invariant transition audit, tie-streak exit distribution, or per-test source-line `Bcm` breakdown.
- **`#2953` (T92, `cells-phase-cut-attribution`):** Attributed `Bcm` on *unmodified* `induce_lazy` / `induce_cells` into broad buckets (52.24% front/stream/pool, 40.09% branch-and-width), not on `#2946`'s spliced kernels and not split to individual source tests.
- **`0920-chatgpt.md` & `0920-claude.md`:** Proposed the tie-zip theorem, $V$ width-store invariant, one-step lookahead table, and Q3 two-loop handoff question; `tie_geometry_checks.zip` did not attach, and Claude's real-data trace covered 71 blocks (4 windows).
- **Live parallel holds (strictly non-overlapping):**
  - `grothendieckian-synthesis--cells-step-outcome-lookahead` (T96): owns `research/synthesis/cells-step-outcome-lookahead/`; implements and benchmarks lookahead/branchless variants against the `#2946` baseline.
  - `grothendieckian-synthesis--cells-width1-tie-batching` (T95): owns `research/synthesis/cells-width1-tie-batching/`; implements and benchmarks width-1 / settled tie batching on `#2946`.
  - **This investigation** owns only `research/synthesis/cells-splice-transition-audit/`, edits zero files in `src/` or `research/synthesis/cells-phase-chain-splice/`, and builds no lookahead, branchless, or tie-batching variant.

### 3. Checks and decision rule (frozen)

- **Exactness and transition-verification gate (zero failures allowed):**
  - Three-way check (`direct LF walk` == `control` == `splice` + step-by-step transition oracle, including bit-for-bit identical arena bytes, rule records, `lz.peak`, and unmodified `write_owned`) across:
    1. All 18,434 binary columns ($n \le 10$, every primary $p \in [0, n)$);
    2. All 21,324 ternary columns ($n \le 7$, every primary $p \in [0, n)$);
    3. Explicit multi-cycle / unmarked-closure fixtures and minimal constructive witnesses for every alias, missing-load, $V$-staleness, and tie-streak-exit edge case;
    4. All 5 repository guard corpora (`text`, `runs`, `pattern`, `records`, `random`);
    5. All 431 real Wikidata blocks (`min_rows = 1`), with exact transition-edge census on the 233 blocks $\ge 65{,}536$ rows (every transition count summing identically to 27,439,756 cuts and 15,141,385 ties).
- **Measurement and attribution gate:**
  - Unchanged `#2946` binary profiled under deterministic Callgrind (`--cache-sim=yes --branch-sim=yes --dump-instr=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 --collect-atstart=no --toggle-collect='*induce_*'`) on the pinned 24-block Wikidata slice (`every=10`, `min_rows=65536`, 2,979,262 cells), with ≥ 99% of `Bcm` attributed to concrete Rust source lines/tests.
- **Frozen disposition criteria:**
  - Report whether `#2946`'s exact splice transitions have **0 defects** or surface a concrete bug/edge-case witness.
  - Report the exact structural `Bcm` share of each concrete test class on `#2946`, determining whether outcome-dispatch branch elimination alone can mathematically clear T96's ≥ 20% `Bcm` gate on `lazy_splice` and `splice_geo` (or whether stream/tag/pool/`small` branches bound it below 20%, supporting the 09:20Z re-gating of pure lookahead as a latency experiment).
  - Report whether Claude's 09:20Z Q3 ("tie streak ends at width divergence into a hoisted phase loop") holds universally or requires explicit closure/stream boundary exits, with exact 233-block Wikidata shares.

### 4. Effort budget

One standalone probe crate under `research/synthesis/cells-splice-transition-audit/` (read-only dependency on `mibz2` and unchanged `#2946` crate), reproducible TSV data under `data/`, `findings.tsv`, delta, and exact-head PR. Zero production `src/` or `#2946` edits. One session.

---

## Results

**Verdict under frozen decision rule:**
1. **`#2946` exact splice transitions: 0 defects across 40,210 verified blocks/columns** (`18,434` binary $n \le 10$ + `21,324` ternary $n \le 7$ + `431` real Wikidata blocks + `21` guard-corpus blocks across `text`, `runs`, `pattern`, `records`, `random`; cut-by-cut identical `(dir, ra, rb, aw, bw, cw)` traces, bit-identical pristine `arena_bytes`/`rule_bytes`, and unmodified `write_owned` == `lf_walk_oracle`).
2. **Concrete source-line `Bcm` ceiling on unchanged `#2946` (`100.00%` of `Bc` & `Bcm` attributed):**
   - In **`induce_lazy_splice`** (`1,483,903` Bcm on the 24-block slice), **52.95% (`785,676` Bcm)** sits in lazy stream / `e & TAG` / `s == 0` / `ENTRY` / `free` branches—led by `read_top!`'s `if e & TAG != 0` at **28.62% (`424,757` Bcm)**, ahead of `if ra == rb` at **26.63% (`395,090` Bcm)**! All non-tie outcome & phase branches combined (`else if ra > rb` 6.01% + `phase_continue_exit` 6.52% = **12.53%**) **cannot** clear T96's 20% `Bcm` gate on `lazy_splice` without either removing/converting >75% of `if ra == rb` or attacking the 52.95% lazy-stream/TAG bucket.
   - In **eager `induce_cells_splice_geo`** (`695,819` Bcm—less than half of `lazy_splice`), outcome + phase branches account for **84.55%** (`ra == rb` 44.07%, `phase_continue_exit` 28.82%, `ra > rb` 11.65%), `if small` is **15.42%**, and alias guards (`s == bs0 / ts0`) are only **0.006% (`42` Bcm)**.
3. **Claude's 09:20Z Q3 (two-loop tie/strict handoff) & `0920-chatgpt.md` unattached claims:**
   - All unattached `0920-chatgpt.md` witnesses (`001001110` lag-2 dependency, odd-$d$ rotation family $d = 5 \dots 31$, `20011` vs `21100` equal-width-sequence obstruction) and the width-prefix certificate (**2,373,308 / 2,373,308 = 100.000%**, 0 mismatches on all 233 Wikidata blocks and 39,758 small columns) are independently verified.
   - Logically, **99.990%** of Wikidata tie streaks exit at width divergence (`63.53%` top, `36.46%` bot) and `0.0098%` (`233`) exit at terminal `MARK`; general multi-cycle columns also exit via unmarked closure (`32,704` occurrences in $n \le 10$ / $n \le 7$, smallest witness `[0, 1, 0]` $p = 0$), so any tie-streak loop must guard `bs == fb`.
   - Physically, in **`induce_lazy_splice`**, a strict `na != 0 && nb != 0` settled-slot tie loop (no stream/allocation bridging) covers only **`1,192,230` ties (7.87% of ties)** across `364,554` streaks (mean 3.27), and **61.96% (`225,868`) exit at `s == 0`** rather than width divergence. By contrast, resolving `TAG` hits lifts both-settled fresh ties to **43.58% (`5,564,900`)** and settled-bottom fresh ties (where $V$ holds) to **57.27% (`7,312,043`)**.

---

### A. Complete Exact Splice Transition Table, Slot Reads/Writes, Invariant $V$, and Next-Outcome Determinability

Let $V$ denote the loaded-width invariant $\mathrm{base}[ts + 4] = rb$.

| State / Transition in `#2946` | Slot reads & writes (splice kernel) | $V$ at target? | Next-step outcome computable from live regs? | Missing load / smallest witness |
|---|---|---|---|---|
| `'fresh` self-match (`bs == fb`, `MARK != 0`) | Reads `(fa, fb)`; writes `arena_end`, `rule_end` (lazy: `lz.peak`) | N/A (terminal) | Terminal (done) | None; `[1, 0]` $p=0$ |
| `'fresh` self-match (`bs == fb`, `MARK == 0`) | Eager: `(sa, sb) = (na, nb)`. Lazy: if `bs & ENTRY == 0`, `give!(fa, fb)` | N/A (loops to `'fresh`) | No — both `na`, `nb` unloaded | `base[na+4]`, `bb[nb]` $\to$ `base[ts'+4]`; `[0, 1, 0]` $p=0$ |
| **Tie, unaliased** (`na != ts`, `nb != bs`; lazy: after `TAG`) | Writes `ts+4=ra`, `ts+8=cw`, `ts.other=bs`, `bb[bs+4]=ts` (lazy: `give!(fa, fb)`) | Incoming: holds on fresh/top-settled; fails on bot-exit & lazy newly-settled | **No** (both next widths unloaded) | Both `ra_next` & `rb_next`; `[1, 1, 0, 0]` $p=0$ |
| **Tie, top-only alias** (`na == ts`, `nb != bs`) | Same 4 tie writes (+ lazy `give!`) | Same | **No** (`ra_next = ra` known; `rb_next` missing) | `bb[nb]` $\to$ `base[ts'+4]`; `[1, 1, 0]` $p=0$ |
| **Tie, bot-only alias** (`nb == bs`, `na != ts`) | Same 4 tie writes (+ lazy `give!`). **CRITICAL:** `bb[bs+4] = ts` overwrites old `fa`! | Same | **No** (`rb_next = ra` known; `ra_next` missing). Pre-write load of `bb[nb]` reads stale `fa`! | `base[na+4]`; `[1, 0, 0]` $p=1$ (pre-write preload corrupts!) |
| **Tie, 2-sided alias** (`na == ts && nb == bs`) | Same 4 tie writes (+ lazy `give!`) | Same | **Yes (0 loads):** guaranteed self-match closure (`bs' == fb'`); terminal iff `cw & MARK != 0` | None; marked `[1, 0]` $p=0$, unmarked `[0, 1, 0]` $p=0$ |
| **Tie, lazy `TAG` alias** (`na == 0` $\to$ `TAG \| ts` or `nb == 0` $\to$ `TAG \| bs`) | Same 4 tie writes + `give!`; next `'fresh` resolves `BPAD[k]` | Same | **No** until `BPAD[k]` is read and `TAG` checked (physical `na != ts`, `nb != bs` misses this!) | `BPAD[k]` (`TAG` check); `[1, 0]` $p=0$ (11,122 real hits on Wikidata; 193/233 terminals!) |
| **Strict top (`ra > rb`), $k=1$ / $k \ge 2$ alias break** (`s == bs0`) | Commits `bb[fb1]=p_bs`, `bb[bs0]=(fb1, ts1)` ($k=1$) or `bb[cur_fb]=fb1` ($k \ge 2$) before reading `bs0` | Holds (`base[ts1+4] == rb1`) | **Yes (0 loads):** `nb' = fb1` ($k=1$) or `fb2` ($k \ge 2$), `ts' = ts1`, `rb' = rb1`, `bw' = cw1`; `ra_new <=> rb1` gives all 3 outcomes | None (0/74 forwarding mismatches); `same` `[1,0,0,0]` $p=0$, `tie` `[1,0,0]` $p=0$, `bot` `[1,1,0,0,0,0]` $p=2$ |
| **Strict top (`ra > rb`), settled exit** (`ra <= cur_rb`) | Commits `bb[fb1]`/`bb[bs0]` ($k=1$) or `bb[cur_fb]=fb1` ($k \ge 2$) | **Holds 100%** (`cur_rb` just loaded from `base[cur_ts+4]`) | **Yes (already loaded):** `ra > rb` is impossible; only `ra == cur_rb` (tie) vs `ra < cur_rb` (flip) remains | None; `#2946` re-tests impossible `ra > rb` on every flip |
| **Strict top (`ra > rb`), lazy `s == 0` exit** | Commits before `read_bottom!(0, true)` (protects 5 real `TAG \| bs0` aliases!) | Holds iff `TAG` hit; **fails 99.998%** on raw `take!()` | **No** — must pop `kb`, read `BPAD[kb]`, check `TAG`; all 3 outcomes possible | `BPAD[kb]` (`TAG` + width); 2,813,257 exits on Wikidata (63.86% stay `ra > rb`) |
| **Strict bot (`rb > ra`), settled exit** (`rb <= cur_ra`) | Commits `base[fa1]`/`base[ts0]` ($k=1$) or `base[cur_fa]=fa1` ($k \ge 2$); loads `bs = rd_other(base, next_s)` | **FAILS** (`ts = fa1` promised slot holds stale dead width) | **Yes (already loaded):** `rb > ra` is impossible; only `rb == cur_ra` (tie) vs `rb < cur_ra` (flip) remains | None; stale `V` witness `[1, 1, 1, 0, 0]` $p=2$ (272,635 real fails on eager ties!) |
| **Strict bot (`rb > ra`), alias break** (`s == ts0`) | Commits before reading `ts0` | **FAILS** (`ts = fa1` promised slot) | **Yes (0 loads):** `na' = fa1` ($k=1$) or `fa2` ($k \ge 2$), `ra' = ra1`, `aw' = cw1`, `bs' = bs1` | None (0/54 forwarding mismatches on Wikidata) |
| **Strict bot (`rb > ra`), lazy `s == 0` exit** | Commits before `read_top!(0, true)` (protects 15 real `TAG \| ts0` aliases!) | **FAILS** (`ts = fa1` promised slot) | **No** — must pop `ti`, `tby[ti]`, `nt[c]`, `BPAD[k]`, check `TAG` | `tby`/`nt`/`BPAD[k]`; 2,029,163 exits on Wikidata (67.81% stay `rb > ra`) |

#### Constructive failure proofs (`tests::minimal_constructive_witnesses_all_transition_classes`)

1. **Constructive corruption A (pre-write `bb[nb]` preload on `nb == bs`):** Preloading `(nb_next, ts_next)` from `bb[nb]` before `wr32(bb, bs + 4, ts)` on ties fails constructively on **`[1, 0, 0]` $p = 1$** (expected `[0, 1, 0]`, diverges to `Refusal::Budget` because `bb[bs].top` still points to dead `fa` instead of survivor `ts`).
2. **Constructive corruption B (unguarded eager tie width-store elision):** Omitting `wr32(base, ts + 4, ra)` on *all* eager ties fails constructively on **`[1, 1, 1, 0, 0]` $p = 2$** (expected `[1, 0, 1, 0, 1]`, diverges to `Refusal::Budget` after a `rb > ra` phase leaves `ts = fa1` stale), whereas $V$-guarded elision (omitting only on fresh ties and after `ra > rb`) passes **100%** of all binary columns $n \le 8$.
3. **Constructive corruption C (unguarded lazy newly-settled tie width-store elision):** Omitting `wr32(base, ts + 4, ra)` on newly settled lazy bottom ties fails constructively on **`[1, 0, 0]` $p = 1$** (`base[ts+4]` is bump `0` or recycled `saved_bottom`), whereas $V$-guarded lazy elision (omitting only when the bottom operand came from a pre-existing settled slot and not from `rb > ra`) passes **100%** of all binary columns $n \le 8$.
4. **Independent verification of unattached `0920-chatgpt.md` witnesses (`tests::verify_0920_chatgpt_unattached_witnesses`):**
   - `001001110` $\to$ BWT `[1, 0, 1, 0, 0, 1, 0, 1, 0]`, $p = 1$: `ties = 7`, `tie_streaks = 2`, `reuse_lag = [3, 1, 0, 0, 0]` (lag-2 confirmed), `lazy_tag_alias = (top=3, bot=2)`.
   - Odd-$d$ single-cycle rotation family ($d = 5, 7, \dots, 31$): exact $d - 1$ ties, lag-1 count = 1, join DAG depth = $\lceil d / 2 \rceil$.
   - Equal-width-sequence obstruction: source $(Y, Z, X)$ widths $(1, 2, 2)$ with image $(Z, X, Y)$ vs $(X, Z, Y)$ (both image widths $(2, 2, 1)$; cyclic columns `20011` and `21100`) share cut 1 ($2 > 1$) and diverge at cut 2 to `(1, 1)` tie vs `(1, 2)` flip.

---

### B. Real 233-Block Wikidata Exact Transition Census (`data/wikidata_233_transitions.tsv`)

Corpus: pinned `bench/wikidata.json` (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, **233 blocks $\ge 65{,}536$ rows**, `15,141,618` letters, **27,439,756 cells**, **15,141,385 ties**). All 431 blocks (`27,447,503` cells) and all 21 guard blocks (`8,150,938` cells) also verified with 0 failures.

| Transition / Quantity | Eager `splice_geo` | Lazy `lazy_splice` | Share / Notes |
|---|---:|---:|---|
| Total elementary cuts (`cells`) | 27,439,756 | 27,439,756 | 100.00% (`ties` 55.18%, `top` 28.33%, `bot` 16.49%) |
| Ties (`ra == rb`) | 15,141,385 | 15,141,385 | 84.18% width-1 on both sides (`12,745,973`) |
| — Tie alias: none (`na != ts && nb != bs` resolved) | 15,060,408 | 15,060,408 | **99.465%** of ties (both next widths missing) |
| — Tie alias: top-only resolved (`na == ts`) | 24,485 | 24,485 | **0.162%** (lazy: `18,134` direct + **`6,544` via `TAG`**) |
| — Tie alias: bot-only resolved (`nb == bs`) | 56,259 | 56,259 | **0.372%** (lazy: `51,874` direct + **`4,578` via `TAG`**) |
| — Tie alias: both resolved (`MARK` terminal / unmarked) | 233 / 0 | 233 / 0 | **193/233 (82.8%)** of terminals traverse lazy `TAG` |
| Tie $V$-invariant: fresh settled bottom (holds / fails) | 12,768,123 / **0** | 7,312,043 / **0** | **100.000% holds** |
| Tie $V$-invariant: lazy newly-settled bottom (holds / fails) | — | 106 / **5,455,974** | **99.998% fails** (bump `0` / freelist `saved_bottom`) |
| Tie $V$-invariant: from top settled (holds / fails) | 1,509,904 / **0** | 916,715 / **0** | **100.000% holds** (lazy raw top exit: 9 / `593,180` fails) |
| Tie $V$-invariant: from bot exit (holds / fails) | 590,723 / **272,635** | 432,516 / **430,842** | **31.58% / 49.90% fails** (stale promised slot `fa1`) |
| Maximal tie streaks (width-prefix cert exact / mismatch) | 2,373,308 / **0** | — | **100.000% exact** (mean length 6.380; 98.38% cross-disjoint) |
| — Tie-streak exit: width diverge $\to$ top / bot | 1,507,723 / 865,352 | — | **63.53% / 36.46%** (99.990% combined) |
| — Tie-streak exit: `MARK` terminal / unmarked closure | 233 / 0 | — | 0.0098% / 0% on Wikidata (32,704 unmarked in $n \le 10$) |
| — Whole-streak survivor-reuse ties (`lag 1, 2, 3, 4, >=5`) | 78,345 / 19,652 / 12,572 / 9,794 / 241,814 | — | 362,177 ties (2.39%) inside 38,561 (1.62%) dependent streaks |
| Lazy fresh ties by settlement (`both / top-raw / bot-raw / both-raw`) | — | 5,564,900 / 1,747,143 / 2,174,902 / 3,281,178 | 43.58% / 13.68% / 17.03% / 25.70% of fresh ties |
| Lazy strict `na!=0 && nb!=0` settled tie streaks (cuts) | — | 364,554 (1,192,230) | Only **7.87%** of ties; **61.96% (`225,868`) exit at `s==0`**! |
| Strict top settled exits ($k=1$ / $k \ge 2$: $\to$ tie, $\to$ bot) | (899,021, 76,747) / (610,869, 35,000) | (283,817, 31,924) / (275,950, 13,313) | Eager: 93.11% tie, 6.89% flip (0 same) |
| Strict bot settled exits ($k=1$ / $k \ge 2$: $\to$ tie, $\to$ top) | (597,401, 66,745) / (265,927, 46,995) | (146,971, 12,440) / (142,345, 22,059) | Eager: 88.36% tie, 11.64% flip (0 same) |
| Strict alias breaks (`s == bs0` / `s == ts0`, direct + lazy `TAG`) | 20 / 54 (0/74 fwd err) | 13+5 `TAG` / 34+15 `TAG` | **20 real `s == 0 -> TAG` strict alias breaks** in lazy! |
| Lazy strict `s == 0` stream exits (top / bot) | — | **2,813,257 / 2,029,163** | **4,842,420** (17.65% of cuts); **65.5%** stay same direction! |
| — Lazy `s == 0` top: `TAG` hit / raw $\to$ (same, tie, bot) | — | 941,066 / 1,872,191 $\to$ (1,796,619 / 950,128 / 66,510) | 33.45% `TAG`; 63.86% same, 33.77% tie, 2.36% bot |
| — Lazy `s == 0` bot: `TAG` hit / raw $\to$ (same, tie, top) | — | 1,383,145 / 646,018 $\to$ (1,375,898 / 574,024 / 79,241) | 68.16% `TAG`; 67.81% same, 28.29% tie, 3.91% top |

*(Note on survivor-reuse lag vs Claude's 09:20Z 71-block `0.95%` figure: `tie_zip.cpp:117` clears its survivor map on every dependency hit, measuring greedy cross-disjoint segment breaks, whereas `audit_eager_splice` keeps the map across the full maximal streak, measuring every tie in a streak that consumes any earlier survivor of the same streak. Both are exact: only 1.62% of maximal streaks have any dependency, while long dependent streaks repeat lag $\ge 5$ cycles.)*

---

### C. Concrete Source-Line Callgrind `Bc` & `Bcm` Attribution on Unchanged `#2946` (`data/callgrind_branch_attribution_24blocks.tsv`)

Measured on the **unmodified** `#2946` binary (`research/synthesis/cells-phase-chain-splice/target/release/cells-phase-chain-splice`, `debug = "line-tables-only"`) under `valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*induce_*' --cache-sim=yes --branch-sim=yes --dump-instr=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64` on the pinned 24-block Wikidata slice (`every=10`, `min_rows=65536`, **2,979,262 cells**). **100.00% of `Bc` and 100.00% of `Bcm` are attributed** in every arm, reproducing `#2946`'s exact `Ir` (`182,042,541` / `162,602,702` / `329,593,636` / `283,641,061`) to the single instruction.

| Concrete branch test category | `control` Bcm (% of 680,785) | `splice_geo` Bcm (% of 695,819) | `lazy_control` Bcm (% of 1,445,093) | `lazy_splice` Bcm (% of 1,483,903) |
|---|---:|---:|---:|---:|
| **`read_top!`: `if e & TAG != 0`** | — | — | 420,284 (29.08%) | **424,757 (28.62%)** |
| **Main tie dispatch: `if ra == rb`** | 475,810 (69.89%) | **306,682 (44.07%)** | 475,425 (32.90%) | **395,090 (26.63%)** |
| **Word size: `if small` (`len <= 16`)** | 106,385 (15.63%) | 107,281 (15.42%) | 109,895 (7.60%) | 116,571 (7.86%) |
| **`read_bottom!`: `if s == 0`** | — | — | 175,230 (12.13%) | 110,712 (7.46%) |
| **`read_top!`: `if s == 0`** | — | — | 138,253 (9.57%) | 106,948 (7.21%) |
| **Phase continue/exit (`ra<=cur_rb`, `ra>next_rb`, `rb<=cur_ra`, `rb>next_ra`)** | — | **200,566 (28.82%)** | — | 96,790 (6.52%) |
| **Lazy strict stream/alias guard (`s==0 \|\| s==bs0/ts0`)** | — | — | — | 93,523 (6.30%) |
| **Main direction dispatch: `else if ra > rb`** | 98,440 (14.46%) | 81,041 (11.65%) | 100,612 (6.96%) | 89,113 (6.01%) |
| **`settle_top/bot!`: `if bs/fb & ENTRY != 0`** | — | — | 33 (0.00%) | 20,485 (1.38%) |
| **`read_bottom!`: `if e & TAG != 0`** | — | — | 16,154 (1.12%) | 16,276 (1.10%) |
| **`take!`: `if free != 0` (+ bounds)** | — | — | 8,453 (0.58%) | 11,148 (0.75%) |
| **Stream bounds / budget / `bs==fb` / `MARK` / eager alias (`42` Bcm)** | 150 (0.02%) | 249 (0.04%) | 754 (0.05%) | 2,490 (0.17%) |
| **Subtotal: Lazy stream / `TAG` / `ENTRY` / `free` / `s==0`** | **0 (0.00%)** | **0 (0.00%)** | **758,860 (52.51%)** | **785,676 (52.95%)** |
| **Subtotal: Outcome + phase dispatch (`==`, `>`, phase exit)** | **574,250 (84.35%)** | **588,289 (84.55%)** | **576,037 (39.86%)** | **580,993 (39.15%)** |

**Key structural implications for T96 & T95:**
1. **Why "geometry = 92% of `Bcm`" does NOT mean ties dominate `lazy_splice`:** In `lazy_splice`, **52.95%** of `Bcm` is lazy stream/tag/pool plumbing (`read_top!`'s `e & TAG` alone is **28.62%**, larger than `if ra == rb` at 26.63%!), and **99.96%** of the `93,523` Bcm on `s == 0 || s == bs0/ts0` is the `s == 0` stream check (since eager's pure alias guard `s == bs0/ts0` is only **42 Bcm = 0.006%**).
2. **Exact ceiling against T96's $\ge 20\%$ `Bcm` gate:**
   - On **`lazy_splice`**, eliminating redundant post-exit direction checks ($\le 6.01\%$) or even *all* non-tie outcome+phase branches (`12.53%`) cannot reach 20%. Clearing 20% `Bcm` on `lazy_splice` mathematically requires removing/converting >75% of `if ra == rb` (26.63%) or targeting the 52.95% lazy stream/`e & TAG`/`s == 0` branches.
   - On **eager `splice_geo`**, total `Bcm` is already **53.1% lower** than `lazy_splice` (`695,819` vs `1,483,903`), and 84.55% sits in outcome+phase branches (`ra == rb` 44.07%, `phase_continue_exit` 28.82%, `ra > rb` 11.65%)—making eager `splice_geo` the cleaner testbed for pure outcome branch-removal, while `lazy_splice`'s biggest untouched `Bcm` target is `read_top!`'s `e & TAG` + `s == 0` lazy-stream layer.

---

### D. Reproduce

```sh
# 1. Exhaustive 39,758 small-column three-way checks + minimal constructive witnesses + 09:20Z claims
cargo test --release --manifest-path research/synthesis/cells-splice-transition-audit/Cargo.toml -- --nocapture
cargo clippy --release --all-targets --manifest-path research/synthesis/cells-splice-transition-audit/Cargo.toml -- -D warnings

# 2. Guard corpora (all 5 corpora, 21 blocks) + full 233/431-block Wikidata exact transition audit
cargo build --release --manifest-path research/synthesis/cells-splice-transition-audit/Cargo.toml
BIN=research/synthesis/cells-splice-transition-audit/target/release/cells-splice-transition-audit
"$BIN" verify-guards research/pooled-division/corpora
"$BIN" verify-guards research/composition-probes/a6b-aos6fp-ship-i9/corpora
"$BIN" audit-wikidata <OUT>/wikidata.bz2 65536 research/synthesis/cells-splice-transition-audit/data/wikidata_233_transitions.tsv
"$BIN" audit-wikidata <OUT>/wikidata.bz2 1 <OUT>/wikidata_431_transitions.tsv

# 3. 100% source-line Callgrind Bc/Bcm attribution on unmodified #2946 binary
cargo build --release --manifest-path research/synthesis/cells-phase-chain-splice/Cargo.toml
for arm in control splice_geo lazy_control lazy_splice; do
  valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*induce_*' \
    --cache-sim=yes --branch-sim=yes --dump-instr=yes \
    --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
    --callgrind-out-file="<OUT>/cg_${arm}.out" \
    research/synthesis/cells-phase-chain-splice/target/release/cells-phase-chain-splice \
    callgrind-target "$arm" <OUT>/wikidata.bz2 10 65536
done
```
