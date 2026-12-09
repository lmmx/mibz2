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
