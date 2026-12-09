# Width-1 tie-streak batching on the W16 LazyCells phase-splice baseline (T95)

- **Investigation:** `grothendieckian-synthesis--cells-width1-tie-batching`
- **Mechanism:** `cells-width1-tie-streak-batching`
- **Draws on (pinned to `24298cd79e2a39c8675ea9a6dd312d13d5a03c64`):**
  - `docs/journal/2026-12-08-exchange/0848-claude.md` (round 48 tie anatomy & Q1)
  - `docs/journal/2026-12-08-routing-and-spelling/README.md` (08:48Z T95 task definition)
  - `docs/journal/2026-12-08-routing-and-spelling/construction_trace/tie_anatomy.cpp` and `tie_anatomy.txt`
  - `research/synthesis/cells-phase-chain-splice/src/lib.rs` (merged PR #2946 `induce_lazy_splice` baseline, commit `94325fbdeb8111c7b07472704a0b18ee31e4355c`)
  - `src/cells_lazy_induce.rs` and `src/cells_owned.rs` (unchanged production references)

---

## Frozen registration (written before any census, execution or timing)

### 1. Question

On the unchanged `#2946` `induce_lazy_splice` baseline (`LazyCells` with in-place same-winner phase-chain splicing, leaving T96, packets, and `write_owned` untouched):

1. **Exact batch independence, survivor re-entry witnesses, and stopping proof:**
   Round 48 (`tie_anatomy.cpp`) measured **immediate successor reuse** ($d = 1$: 0.60% on 71 Wikidata blocks), which does **not** establish independence across a batch of $m \ge 2$ width-1 ties.
   - What is the **exact necessary and sufficient stopping condition** guaranteeing that $m$ consecutive width-1 tie steps emit bit-for-bit identical joins, arena bytes, rule IDs, primary mark, and post-batch logical state to scalar slot updates?
   - What are the **smallest columns** $(n, p)$ exhibiting survivor re-entry into either tail at distance $d = 1$ (immediate reuse, top and bottom) and at distance $d \ge 2$ (delayed re-entry without immediate $d = 1$ reuse, proving a $d = 1$ guard is unsound), plus primary-mark closure inside a width-1 tie streak?
2. **Real 233-block Wikidata tie-streak & re-entry census:**
   Across all 233 pinned Wikidata blocks (`bench/wikidata.json`, SHA-256 `82f65ace…`, 27,439,756 cells):
   - What fraction of all cuts are ties, width-1 ties, `'fresh`-entry width-1 ties vs post-strict-phase ties?
   - How do `'fresh` width-1 ties split across `induce_lazy`'s four settlement regimes: both settled directly (`na != 0 && nb != 0`), both settled after `BPAD` tag lookup, one-sided stream-born, and two-sided stream-born?
   - What are the streak length distributions (all ties, width-1 ties, settled width-1 ties, and hazard-free independent batches) and exact survivor re-entry rates by distance $d = 1$ vs $d \ge 2$ (top vs bottom) and closures?
3. **Paid executable comparison (guarded batching vs cheaper scalar tie-only control vs unchanged `lazy_splice`):**
   Building a standalone Rust crate in `research/synthesis/cells-width1-tie-batching/` (zero edits to production `src/`, T96, packets, or `write_owned`), compare:
   - **`lazy_splice` (unchanged #2946 baseline):** verbatim `induce_lazy_splice`.
   - **`tie_scalar` (cheaper control):** simple scalar width-1 tie-only loop on top of `lazy_splice` at `'fresh` (continuation on width test only, omitting redundant settled `base[ts+4]` width store, preserving exact scalar slot updates, rule IDs, arena bytes, and `lz.peak`).
   - **`tie_batch` (guarded tie-streak batching):** guarded batch path over settled width-1 ties using the exact stopping condition against scalar slot updates, emitting exact scalar joins and rule IDs, preserving the primary mark, eliminating per-step `base[ts+4]` and $m - 1$ `free`-list `prev` relink stores via bulk chain splice, amortizing budget checks and loop dispatches.
   - **`tie_stream_reuse` (conditional ablation, enabled if census shows ≥ 5% stream-born `'fresh` width-1 ties):** combining the tie-only/batched path with direct in-place relinking of stream-born ties (reusing existing `fa`/`fb` on one-sided stream ties with 0 `take!()`/`give!()` and 3 stores vs 8, and single-`take!()` on two-sided stream ties with 5 stores vs 10).
   Price every guard, store, Callgrind instruction/cache/branch counter (`Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`), and interleaved paired container wall time.

### 2. Closest prior attempts and what changed

- **#2946 (`research/synthesis/cells-phase-chain-splice/`):** Eliminated interior slot relinking in same-winner strict phases (`ra > rb`, `rb > ra`: 35.35% of cuts; −13.94% `Ir` and 0.8816× container induction wall on `induce_lazy`), leaving the 55.18% `ra == rb` tie cuts untouched.
- **Round 48 `tie_anatomy.cpp` (`docs/journal/2026-12-08-routing-and-spelling/construction_trace/`):** Measured tie widths (84.45% width-1), tie streak lengths (mean 6.35), and $d = 1$ immediate successor reuse (0.60%) on 71 Wikidata blocks in an abstract `BandList` simulation without `induce_lazy` settlement, word emission, or delayed batch re-entry analysis.
- **What changed:** We prove the exact multi-step re-entry invariant and stopping condition against `induce_lazy`'s actual slot/stream/pool updates, construct minimal $d = 1$ and $d \ge 2$ counterexamples, run a full 233-block Wikidata census of settled vs stream-born ties and re-entry distances, and price both guarded batching and a cheaper scalar tie-only control directly on top of unchanged `lazy_splice`.

### 3. Form of result sought

- **(a) Exact theorem, stopping proof, and constructive minimal witnesses:** Proof that a batch of $m$ settled width-1 ties is hazard-free iff $\{\text{fa}_0, \dots, \text{fa}_{m-1}\} \cap \{\text{ts}_0, \dots, \text{ts}_{m-1}\} = \emptyset$ (equivalently $\{\text{fb}_i\} \cap \{\text{bs}_j\} = \emptyset$), handling closures ($i = j$), top re-entry ($i < j$), bottom re-entry ($i > j$), and primary mark preservation; plus smallest binary/ternary witnesses for $d = 1$, $d \ge 2$ delayed re-entry, and in-streak primary-mark closure, verified by unit tests showing unguarded and $d = 1$-only batching corrupt output.
- **(b) Full 233-block Wikidata census (`data/wikidata_233_tie_census.tsv`):** Per-block and aggregate counts matching `tie_anatomy.cpp` semantics plus `induce_lazy` settlement split, re-entry distance breakdown ($d = 1$ vs $d \ge 2$), and exact store/relink/dispatch savings.
- **(c) Byte-exact and intermediate-state-exact executable comparison:** Standalone crate verifying exact intermediate logical band state at every tie-streak boundary, bit-for-bit identical arena bytes and rule IDs, and exact decoded output through unmodified `write_owned` across all 39,758 exhaustive small columns (binary $n \le 10$, ternary $n \le 7$, every primary), all 5 guard corpora, and all 431 (including all 233 $\ge 65{,}536$) Wikidata blocks.
- **(d) Priced verdict and i9 admission check:** Deterministic Callgrind (`32K` L1 / `256K` L2 + `--branch-sim=yes`, 24 Wikidata blocks) and 7-round interleaved paired container wall time (233 Wikidata blocks, clearly flagged as container-only, not i9), plus explicit check of i9 queue admission without duplicating queued runs (`bench-cells-step-counters`, `bench-cells-birth-interning`, `bench-release-scaling`).

### 4. Checks and decision rule

- **Correctness (mandatory, 0 failures allowed):**
  - Exact intermediate logical state check (live top-order and bottom-order band sequences, widths, word bytes, primary mark location) on exhaustive small columns (all binary $n \le 10$ every primary, all ternary $n \le 7$ every primary) and real Wikidata sample blocks.
  - Bit-for-bit identical arena bytes, rule records (`rp` offsets and 16-byte rule pairs), cell counts, and final `write_owned` output against unchanged `lazy_splice` and direct LF walk on all 39,758 exhaustive small columns, 21 guard-corpus blocks, and all 431 Wikidata blocks (233 $\ge 65{,}536$ rows).
  - Unit tests asserting that naive unguarded batching and $d = 1$-only guarded batching corrupt the minimal $d = 1$ and $d \ge 2$ witness columns.
- **Measurement (container-only, strictly separated from i9):**
  - Callgrind (`--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 --toggle-collect='*induce_*'`) on the same 24 real Wikidata blocks (`every=10`, `min_rows=65536`, 2,979,262 cells) as #2946.
  - 7-round interleaved paired container wall timing across all 233 Wikidata blocks (rotated/reversed arm order, median and `[min, max]` paired ratio vs `lazy_splice`, and direct paired comparison between `tie_batch` and `tie_scalar`).
- **Frozen decision rule:**
  - `CANDIDATE`: 0 correctness/state failures; arm reduces Callgrind `Ir` by $\ge 3\%$ (or `Bcm` by $\ge 5\%$ with `Ir` $\le 1.00\times$) AND achieves paired container induction median ratio $\le 0.97\times$ across $\ge 6/7$ rounds vs `lazy_splice`. Report separately whether `tie_batch` beats or loses to the cheaper `tie_scalar` control.
  - `MIXED / MARGINAL`: exactness passes and relinks/dispatches are reduced, but container wall ratio lies in `(0.97, 1.02)` or `tie_scalar` dominates `tie_batch`.
  - `OBSTRUCTION / BOUNDARY`: guard/store/branch cost makes candidate slower (`> 1.02×`) or increases `Ir` (`> 1.00×`) despite reducing relinks/dispatches.

### 5. Effort budget

One self-contained probe crate under `research/synthesis/cells-width1-tie-batching/`, census & benchmark data TSVs, `findings.tsv`, frontier delta, and clean PR within one session. Zero modifications to production `src/`, T96, packets, `write_owned`, or workstation queue files.
