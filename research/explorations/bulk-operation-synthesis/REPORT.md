# Bulk-Operation Synthesis Pilot: Pass 1 → Induction (+ Wiring Inputs)

**Date:** 20 December 2026  
**Baseline commit:** `18384ce961a92b50edfcad7837b09288fc2fa322` (`origin/master`)  
**Corpus:** Open Wikidata (`wikidata.bz2`, 431 blocks / 233 Open, 209,700,196 bytes, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`)  
**Verdict:** **NO NEW CANDIDATE CLEARS ≥ 3% ON PAPER** against `#3812` retained-ranks (`98.552 ms` D / `98.646 ms` J forecast, 10T ×4 Wikidata) or `atlas-stack` standalone / composed. Best synthesized single-traversal candidate (`fused_dom_compact`) forecasts `98.451 ms` (`-0.10%`) D / `98.402 ms` (`-0.25%`) J vs `#3812`, and flips to `+0.07%` J under uniform VM-ratio sensitivity. `src/` is untouched and no i9 recipe is queued.

---

## 1. Language, `FusionState` Lattice & Calibrated Price Table

- **Target boundary:** `Pass 1 → induction`, with wiring's thin-run ordering inputs (`ThinQueues`) in the output specification alongside `Arena`, `InducedBands`, and `Mark` (backward observability B3/B3b; the missing joint constructor law).
- **Files:** `blocks.py`, `dsl.py`, `prices.py`, `search.py`, `promote.py`, `test_synthesis.py`, `bench_primitives/{Cargo.toml,src/main.rs}`.
- **`FusionState` lattice** (`dsl.py`):
  - `Closed` — materialised output; no open traversal.
  - `RunStream` — visiting maximal runs in domain order; thin-run bytes forgotten.
  - `RunStreamWithThinOrder` — visiting maximal runs in domain order with thin-run symbols still live in original order (dominates both `RunStream` and `Closed`).
  - `materialize` is an explicit zero-compute barrier returning `Closed`.
- **No percentage discounts for fusion:** Every primitive and explicit fused primitive is priced either directly from `research/cost-map/results/i9-prices.json` (`i9_direct`) or from matched-anchor real-data Rust measurements across all 233 Open Wikidata blocks (`[DERIVED] vm_anchored`), with exact additive splits (`stream_open_gap_profile_keep_thin + stream_attach_outq == fused_run_traverse_gap_and_outq` verified to 3 decimals in `test_synthesis.py`).
- **233-block census reconciliation (`results/census-233.json`):** **0 residual** across all 12 counters (`n=209,697,662`, `cap127_recs=16,320,934`, `maximal_runs=15,141,602`, `thin_runs=14,386,594`, `m=26,567,581`, `strips=755,021`, `dom_gaps_nz=544,612`, `img_gaps_nz=503,341`, `init_nodes=1,802,974`, `steps=2,668,970`, `bands=827,858`, `bands_long=106,866`).
- **VM measurement environment caveat:** The VM runs 4 vCPU Intel Xeon Skylake-SP @ 2.00 GHz (not physical i9-10900K). Every derived price is tagged `[DERIVED] vm_anchored` alongside raw VM ms and its matched `i9/vm` ratio. In addition, the `default` `bench_primitives` run overlapped briefly with `jcc32` compilation, widening its max tail on `prim_fused_dom_compact_and_outq_avx2` (`[59.697, 83.999] ms`, median `60.227 ms` vs `jcc32` `[59.556, 60.968] ms`, median `59.968 ms`).

### Matched Structural Anchors (`i9 / vm`, 1× Wikidata, 10T)

| Anchor | i9 1× (ms) | VM D (ms) | `r` D | VM J (ms) | `r` J | Notes |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `anchor_pass1_slot8_avx2` | 21.508 | 55.283 | 0.3891 | 54.674 | 0.3934 | Excludes `out.resize` zero-fill (see below) |
| `anchor_rank_nodes` | 5.390 (D) / 6.618 (J) | 12.531 | 0.4301 | 11.536 | 0.5737 | `rank-gap-streams` `rank.build_ns × assumed_i9_scale` |
| `anchor_classic_3pass` | 8.715 | 23.073 | 0.3777 | 18.944 | 0.4601 | `elim_construct_strip × 755,021` |

`anchor_seq_read_recs` (scalar `u16` sum loop, `6.118 ms` D / `6.602 ms` J VM, `0.187 ns/B` vs `0.006 ns/B` AVX2 L1/L2) was excluded as a bandwidth anchor. All three structural anchors sit tightly in `[0.3777, 0.5737]`.

### `out.resize` Zero-Fill Finding

`src/open.rs:703` calls `out.resize(n as usize + INLINE, 0)` on every block. At `pass1_out_zero_byte = 0.045 ns/B`, that adds `9.437 ms ×1` (`37.75 ms ×4`). Added to the loop cost (`21.508 ms ×1`), total = `30.945 ms ×1`, matching measured i9 `10t_stream` Pass 1 (`30.572 ms` D / `30.842 ms` J) within **1.2% D / 0.3% J**.

### Key Primitive Prices (`results/primitive-prices.json`, 1× / 4× i9 10T CPU ms)

| Primitive | Source | D ×1 (ms) | D ×4 (ms) | J ×1 (ms) | J ×4 (ms) |
| --- | --- | ---: | ---: | ---: | ---: |
| `fused_pass1_shipped` | `i9_direct` | 21.508 | 86.033 | 21.508 | 86.033 |
| `fused_rank_nodes_from_edges` | `i9_direct` | 5.390 | 21.560 | 6.618 | 26.472 |
| `build_arena_classic_3pass` | `i9_direct` | 8.715 | 34.861 | 8.715 | 34.861 |
| `elim_and_seal` | `i9_direct` | 38.546 | 154.184 | 38.913 | 155.652 |
| `elim_and_fused_seal_wire` | `i9_direct` | 33.426 | 133.704 | 34.211 | 136.842 |
| `fused_run_traverse_dom_compact_and_outq` | `[DERIVED] vm_anchored` | 23.432 | 93.727 | 23.591 | 94.363 |
| `fused_close_arena_compact` | `[DERIVED] vm_anchored` | 3.176 | 12.703 | 3.833 | 15.332 |
| `fused_run_traverse_dom_buckets_and_outq` | `[DERIVED] vm_anchored` | 28.043 | 112.172 | 24.058 | 96.234 |
| `fused_close_arena_buckets` | `[DERIVED] vm_anchored` | 4.279 | 17.118 | 5.738 | 22.950 |
| `build_arena_from_dom_img` | `[DERIVED] vm_anchored` | 4.432 | 17.727 | 5.260 | 21.040 |
| `counting_sort_strips_rank` | `[DERIVED] vm_anchored` | 0.958 | 3.833 | 1.358 | 5.431 |
| `seg_scan_dom_gaps` | `[DERIVED] vm_anchored` | 0.773 | 3.094 | 0.985 | 3.938 |
| `stream_open_gap_profile_keep_thin` | `[DERIVED] vm_anchored` | 24.389 | 97.555 | 20.626 | 82.504 |
| `stream_attach_outq` | `[DERIVED] fused_diff` | 59.803 | 239.213 | 52.020 | 208.079 |
| `fused_run_traverse_gap_and_outq` | `[DERIVED] vm_anchored` | 84.192 | 336.768 | 72.646 | 290.584 |
| `scatter_thin_outq` | `[DERIVED] vm_anchored` | 73.996 | 295.984 | 63.819 | 255.278 |
| `scatter_thin_flatq` | `[DERIVED] vm_anchored` | 47.845 | 191.379 | 39.783 | 159.133 |
| `rle_decode` / `rle_encode` | `[DERIVED] vm_anchored` | 33.274 / 82.585 | 133.095 / 330.341 | 40.126 / 113.081 | 160.506 / 452.323 |
| `build_lf_counting_sort` | `[DERIVED] vm_anchored` | 346.130 | 1,384.522 | 414.864 | 1,659.457 |
| `induce_from_lf` | `[DERIVED] cost_map_lower_bound` | 716.039 | 2,864.155 | 716.039 | 2,864.155 |

### Reference Baselines (default i9 10T CPU ms ×4, excl. `out.resize` zero-fill)

- `REF_CLASSIC`: `278.568 ms`
- `REF_RETAINED_RANKS_3812`: `261.777 ms`
- `REF_ATLAS_STACK_CLASSIC`: `258.088 ms`
- `REF_ATLAS_STACK_RETAINED`: `241.297 ms`

### Cost-Model Loophole Caught by the Synthesizer

An earlier draft of `prices.py` priced `build_arena_from_dom_img` using `prim_seg_scan_img_gaps_rank` alone (`1.054 ms` VM → `0.453 ms ×1`), omitting the `1.80M` 16B `Narrow` node emit and cyclic top/bot link closure. Bottom-up search immediately exploited that loophole to synthesize a phantom `228.601 ms ×4` winner (`-12.7 ms ×4`). Fixing the price to `max(prim_seg_scan_img_gaps_rank, anchor_rank_nodes - prim_counting_sort_strips_rank)` (`10.303 ms` D / `9.169 ms` J VM) closed the loophole and is locked in `test_synthesis.py`.

---

## 2. Bottom-Up Search, Verification & `FusionState` Ablations

**Search configuration (`results/search-results.json`, default build):**
- Fixed observational suite: **40 small blocks** (including Lean `witnessL1` / `witnessL2`).
- Full verification oracle: **4,476 exhaustive small blocks** (binary `n ≤ 8`, ternary `n ≤ 6`) + **20 stratified real Open Wikidata blocks** (plus **233/233 exact Rust verification** for `fused_dom_compact` and `fused_dom_buckets`). Zero counterexamples across all 76 target-matching candidates.
- Exact `WordIET` ↔ direct `LF`/`Ψ` equivalence verified on the 40-block suite and 400 exhaustive small blocks.
- Negative control `drop_zero_gaps` collides on `witnessL1` vs `witnessL2` (`Pass1Induction.lean`), confirming zero-width gap preservation is mandatory.

### Search Telemetry & `FusionState` Live Counts

| Run | Cap (×4 ms) | Time (s) | Pops | Classes | Dedup | Dom prune/evict | Live `Closed` / `RunStream` / `RunStreamWithThinOrder` | Matches |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- | ---: |
| Full library, `FS=ON` | 320.35 | 0.295 | 1,635 | 1,488 | 4,253 | 12 / 145 | `1,480 / 2 / 8` (peak = final) | 76 |
| Full library, `FS=OFF` (obs-only) | 320.35 | 0.273 | 1,485 | 1,373 | 4,020 | 12 / 112 | `1,365 / 4 / 4` (peak = final) | 76 |
| **Composable stream only, `FS=ON`** | 550.00 | 0.012 | 69 | 46 | 22 | 3 / 22 | **`44 / 1 / 2`** (peak = final) | **1** |
| **Composable stream only, `FS=OFF`** | 550.00 | 0.011 | 56 | 41 | 22 | 3 / 15 | **`39 / 1 / 1`** (peak = final) | **0** |
| Pre-elimination boundary, `FS=ON` | 143.00 | 0.032 | 139 | 132 | 152 | 5 / 6 | `128 / 1 / 4` (peak = final) | 25 |

- In the full library, monolithic fused shortcuts mask `FS=OFF` pruning (`lost_without_fusion_state = []`), though `FS=OFF` drops 115 equivalence-class representatives and halves live `RunStreamWithThinOrder` entries (`8 → 4`).
- In the **composable-stream ablation** (no monolithic shortcuts), removing `FusionState` drops the live `RunStreamWithThinOrder` program (`2 → 1`) and **loses the single-traversal fused winner entirely (`1 → 0`)**, reproducing the Journal §7 prediction empirically.

### Verified Candidates Cheaper Than Reference Baselines

Of **76** verified target-matching programs (all checked on 4,476 exhaustive + 20 Wikidata blocks):
- **62** cheaper than `REF_CLASSIC` (`278.568 ms ×4`)
- **34** cheaper than `REF_RETAINED_RANKS_3812` (`261.777 ms ×4`)
- **4** cheaper than `REF_ATLAS_STACK_RETAINED` (`241.297 ms ×4`) — all variants of `fused_dom_compact`:
  1. `240.135 ms ×4` (`60.034 ms ×1`): `fused_run_traverse_dom_compact_and_outq → fused_close_arena_compact → elim_and_fused_seal_wire` (deletes 12B `strips_raw` → 8B `CompactStrips` and the domain pass of `rank_nodes`).
  2. Three `240.259 ms ×4` variants inserting redundant `exclusive_prefix_thick` / `exclusive_prefix_thin` / `fused_hist_prefix_rank`.

---

## 3. 233-Block Promotion Pricing (`plan.py`, `alpha = 0.1641`)

Parents (Open Wikidata ×4, 10T wall forecast):
- `#3812` retained-ranks on worker-kernel-stack: **`98.552 ms` D / `98.646 ms` J**
- `atlas-stack` standalone: **`97.570 ms` D / `98.660 ms` J**
- `atlas-stack + retained-ranks` (est.): **`94.917 ms` D / `95.772 ms` J**

| Candidate | Build | vs `#3812` (ms / % / cpuΔ / ov) | vs `atlas` (ms / %) | vs `a+ret` (ms / %) | Uniform-ratio sens. vs `#3812` | ≥ 3%? |
| --- | --- | --- | --- | --- | --- | :---: |
| `fused_dom_compact` | `default` | `98.451` (`-0.10%`, `-1.16`, `0.02`) | `96.009` (`-1.60%`) | `94.816` (`-0.11%`) | `98.524` (`-0.03%`) | NO |
| `fused_dom_compact` | `jcc32` | `98.402` (`-0.25%`, `-2.81`, `0.05`) | `97.288` (`-1.39%`) | `95.528` (`-0.26%`) | **`98.718` (`+0.07%`)** | NO |
| `fused_dom_buckets` | `default` | `100.808` (`+2.29%`, `+21.70`, `0.00`) | `98.080` (`+0.52%`) | `97.173` (`+2.38%`) | `100.853` (`+2.33%`) | NO |
| `fused_dom_buckets` | `jcc32` | `99.341` (`+0.70%`, `+6.68`, `0.00`) | `98.113` (`-0.55%`) | `96.467` (`+0.72%`) | `99.456` (`+0.82%`) | NO |
| `fused_gap_and_outq_scalar` | `default` | `124.641` (`+26.47%`, `+250.86`, `0.00`) | `121.913` (`+24.95%`) | `121.006` (`+27.49%`) | — | NO |
| `fused_gap_and_outq_scalar` | `jcc32` | `119.943` (`+21.59%`, `+204.78`, `0.00`) | `118.608` (`+20.22%`) | `117.069` (`+22.24%`) | — | NO |
| `unfused_pieces_rank` | `default` | `141.455` (`+43.53%`, `+412.53`, `0.00`) | `138.727` (`+42.18%`) | `137.820` (`+45.20%`) | — | NO |
| `unfused_pieces_rank` | `jcc32` | `141.100` (`+43.04%`, `+408.21`, `0.00`) | `139.765` (`+41.66%`) | `138.226` (`+44.33%`) | — | NO |

**Why it fails in hardware terms:**
- Raw VM 1× totals (`bench_primitives`, 233/233 exact):
  - `#3812`: `67.814 ms` D / `66.210 ms` J
  - `fused_dom_compact`: `60.227 + 7.383 = 67.610 ms` D (`-0.204 ms`, `0.9970x`) / `59.968 + 6.681 = 66.649 ms` J (`+0.439 ms`, `1.0066x`) — saves `5.15 ms` D / `4.86 ms` J in arena close, gives back `4.94 ms` D / `5.29 ms` J inside Pass 1 via inline `arena` writes and register pressure.
  - `fused_dom_buckets`: `72.079 + 9.949 = 82.028 ms` D / `61.157 + 10.002 = 71.159 ms` J — intrusive per-byte FIFO linked lists chase pointers during `close_buckets`.
- **Structural ceiling:** Once `#3812` is the parent, the *entire* `rank_nodes_from_edges` stage is only `5.39 ms ×1` (`21.56 ms ×4`) → **~2.2% wall ceiling even if reduced to 0 ns**. Clearing ≥ 3% at the `Pass 1 → induction` boundary requires reducing Pass 1's AVX2 `OutQ16` scatter, the `out.resize` zero-fill (`9.44 ms ×1`), or `elim_to_width` itself (`38.55 ms ×1`).

---

## 4. What the Language Could Not Express

1. **AVX2 register pressure and branchless iota layout:** `fused_dom_compact` and `fused_pass1_shipped` perform the same algebraic work on thin runs, yet inline `DomNodes` writes compete for GPRs/YMMs inside the hot AVX2 loop (`+4.94 ms` D / `+5.29 ms` J VM).
2. **`out.resize` zero-fill buffer reuse:** Whole-array ops assume fresh output buffers; reusing an unzeroed slab (or eliminating the `9.44 ms ×1` zero-fill at `src/open.rs:703`) lies outside the pure Pass 1 → induction dataflow.
3. **Cache-line / L2-residency effects:** Pointer-chasing penalties in `fused_close_arena_buckets` and `classic_3pass` vs sequential `Narrow` writes are captured only empirically per fused kernel, not derived compositionally.
4. **`elim_to_width` algebraic rewrites:** Elimination (`38.55 ms ×1`) is a single opaque step at the right boundary of this search; step-level WordIET fusion/cancellation is outside the DSL.
5. **B5 `S_m` gauge freedom in wiring:** The DSL preserves thin-run order verbatim as `ThinQueues`; equivalences modulo arbitrary permutation of thin-slot identities (wiring gauge freedom) cannot be discovered here.
6. **Cross-block ROB/SMT scheduling and `jcc32` branch alignment:** The `default` vs `jcc32` sign flip on `fused_dom_compact` (`-0.204 ms` D vs `+0.439 ms` J raw VM) is invisible at the array-operator level.

---

## 5. Exported Decoder-Algebra Laws

- `exported-laws.txt` — joint constructor laws (`fusedDomCompact`, `fusedDomBuckets`, `jointStreamGapOutq`) in `research/composition-probes/decoder-algebra/equations.txt` 12-field format with exact 1× Open Wikidata counts (`steps=2668970`, `m=26567581`, `n=209697662`, `cap127=16320934`, `strips=755021`).
- `exported-laws.lean` — draft Lean 4 theorems and proofs (`closeJoint_foldl_eq`, `jointStreamGapOutq_sound`, `map_forget_tagRanksAux`, `bucketOf_append_one`, `joint_preserves_gapProfile_and_thinOrder`) aligned to `LeanBwt.Observability.Pass1Induction` and `LeanBwt.RankGaps`.  
  *Note:* `lean` / `lake` / `elan` are **not installed** on this VM (`lean-toolchain` pins `leanprover/lean4:v4.37.1`), and no candidate cleared the 3% promotion gate, so `exported-laws.lean` is saved as a ready-to-check draft rather than a `lake`-verified certification.

---

## 6. Verification

- `python3 -m unittest -v research/explorations/bulk-operation-synthesis/test_synthesis.py`: **13/13 OK in 0.102s** (reference parity, `WordIET` ↔ direct `LF` parity, `drop_zero_gaps` counterexample on `witnessL1`/`witnessL2`, Journal §7 dominance scenario, `FusionState` guards, `materialize` barrier, zero-discount additive pricing, 233-block zero-residual census, composable-stream ablation, promotion pricing gate, `build_arena_from_dom_img` loophole guard).
- `bench_primitives` Rust oracle: **233/233 exact** arena + `OutQ16` equality in both `default` and `jcc32` builds.
