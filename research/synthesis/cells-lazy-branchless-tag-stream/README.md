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
