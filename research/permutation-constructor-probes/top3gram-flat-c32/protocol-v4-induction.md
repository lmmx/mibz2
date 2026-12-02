# v4 Investigation: Labelled Interval-Exchange Induction for `top_3gram_flat_c32_1lane`

- **Claim:** `permutation-constructor-golf`
- **Source baseline:** `origin/master` at `43340e7d`
- **Owner lead:** `docs/journal/2026-12-02-trigram-return-induction.md`
- **Frozen before any implementation or timing:** 2 December 2026

## 1. Research Question & Target Contract

Can **labelled interval-exchange induction** (direct conjugated endpoint elimination over the $r$ maximal $L$-runs, with optional algebraic/two-stage variants and fused discovery within this same bounded envelope) construct the exact `top_3gram_flat_c32_1lane` forward first-return map (`A = [l3, r3) ∪ {orig_ptr}`, `FlatSpanMap`, 1-lane `consume_flat_c32_1lane` consumer) faster than the matched online `v2_back_trie_mlp4` constructor record, without building a dense `FL` array or running a depth-by-depth backward trie?

Exactness contract (unchanged from `protocol.md` and `research/labelled-interval-contracts/README.md`):
- Given MTF `records: &[u16]`, block length $n \in [1, 900\,000]$, and `orig_ptr` $\in [0, n)$, select the exact largest equal-3-byte forward-rotation prefix interval `[l3, r3)` (earliest on tie), forming `A = [l3, r3) ∪ {orig_ptr}` in increasing original-row order (`AnchorGeom`).
- For every anchor $x \in A$, emit the exact next positive visit $R(x) = \text{FL}^{t(x)}(x) \in A$ and the exact forward-ordered byte word $(F[x], F[\text{FL}(x)], \dots, F[\text{FL}^{t(x)-1}(x)])$ into `FlatSpanMap` (`edges`, optional `extra`, `spans`, 32-byte padded `spelling`).
- Cycles disjoint from $A$ produce no rows; multicycle inputs and `orig_ptr` outside `[l3, r3)` preserve exact replay parity with `mibz2::bwt::walk`.

## 2. Core Mechanism: Direct Conjugated Labelled Endpoint Induction (`v4a_endpoint_direct`)

Every maximal $L$-run $j \in \{0, \dots, r-1\}$ of byte $c_j$ covering $L$-interval $[u_j, u_j + w_j)$ maps under forward $\text{FL}$ from its $F$-interval $[t_j, t_j + w_j) \subseteq F\text{-bucket}(c_j)$ to $[u_j, u_j + w_j)$, emitting the constant label $c_j$. Thus $\text{FL}$ is already a labelled interval exchange of $r$ bands:
- **Side 0 (source, $F$-order):** $r$ nodes bucketed by $c_j \in 0..256$ in $O(r)$ with zero sorting.
- **Side 1 (image, $L$-order):** the same $r$ nodes in natural order $1..r$, zero sorting.

Piecewise-translation conjugation $\tau: [0, n) \to [0, n)$ places $A$ in increasing order at prefix $[0, m)$ and $B = [0, n) \setminus A$ at suffix $[m, n)$:
1. Split at most 4 boundary coordinates of $A$ on Side 0 and at most 4 on Side 1 (adding $\le 8$ nodes; each split cuts a band identically on both sides).
2. Reorder both circular doubly-linked lists in $O(r)$ so $A$-segments occupy $[0, m)$ and $B$-segments occupy $[m, n)$ in identical relative order on both sides.
3. Run tail endpoint elimination for `remaining = n - m` rows (`x = tail(Side 0)`, `y = tail(Side 1)`):
   - If `x == y`, pop `x` from both tails (eliminates complement-only cycle).
   - Otherwise compose `word = join(word(y), word(x))` (forward order: `y` enters tail, `x` leaves tail) with inline 15-byte rules and DAG nodes (`Narrow` 4-word links when total nodes $< 65\,536$, `Wide` 6-word links otherwise) plus spiral contraction (`q >= 2` via squaring: `y || x^q` when `aw > bw` and `prev(y, 1) == x`; `y^q || x` when `aw < bw` and `prev(x, 0) == y`).
   - Node count is monotonically non-increasing ($\le r + 8$); the boundary $m$ is never crossed.
4. When `remaining == 0`, the surviving nodes on Side 0 and Side 1 partition $[0, m)$ directly in exact `AnchorGeom` coordinates `0..m`. Walk Side 0 to materialize `FlatSpanMap` directly via DAG rule-id memoization (no `HashMap`, no `bucket_run` table, no backward trie).

## 3. Staged Investigation Plan & Pre-Data Decision Rules

Multiple distinct variants, counterexamples, and repairs are appended inside this single investigation log; no variant hypothesis or verdict is altered retroactively.

### Stage 1 — Mathematical & Structural Conformance Instrument (Python, untimed)
- Implement `endpoint_ref.py` importing `research/labelled-interval-contracts/first_return.py` and `check.py`.
- Verify 0 failures against the explicit row-chase oracle and `first_return.py` across:
  - 125,162 exhaustive permutations ($n = 1..5$, binary labels, all nonempty anchor subsets);
  - 1,000 seeded sparse cases ($n \le 64$, multibyte and empty labels);
  - 1,538 top-3-gram marked-row cases ($n = 1..7$, including marks outside `[l3, r3)` and multicycle);
  - Explicit structural witnesses (one-anchor 1,024-rotation, full-anchor 1,024-rotation, missed cycle, empty words, periodic strings, isolated marked singleton).
- Compare operation counts (`steps`, `spirals`, `rules`, `peak_nodes`, `bands`) against `first_return.py` (`rounds`, `intersections`, `weighted_steps`, `retained_word_nodes`).

### Stage 2 — Untimed Structural Census & Development Screen (Rust, `#![forbid(unsafe_code)]`)
- Implement `v4a_endpoint_direct` in `research/permutation-constructor-probes/top3gram-flat-c32/` and verify **Rule 0 (Exactness)**: 0 mismatches against `v0_fl_chase` per anchor `(next_anchor, word_bytes)` and `mibz2::bwt::walk` across invalid inputs (3/3), exhaustive $n = 1..=6$ (5,039), exhaustive binary $n = 1..=6$ (642), synthetic/multicycle (14), guards (3×8), and all 431 canonical Wikidata blocks (233 admitted + 198 forced).
- Collect untimed structural counts on the 117 development blocks (`wikidata[0..117]`): `steps`, `spirals`, `rules`, `surviving_bands`, `avg_width_per_step`, `max_arena_words`.
- Time the development screen (`wikidata[0..117]`, WARM, 3 rotating interleaved repeats, pinned `taskset -c 0`, baseline x86-64 and `-C target-cpu=native`, arms `ctrl_open_fwd_4lane`, `v2_back_trie_mlp4`, `v4a_endpoint_direct`).
- **Diagnostic branching / rescue within budget:** If Stage 2 exposes a concrete bottleneck (e.g. step-count inflation from suffix ordering, thin-run churn, DAG flattening overhead, or Phase-1 discovery cost), record the diagnosis and freeze a distinct variant (`v4b_*`, `v4c_*`, ...) in Section 5 below *before* timing it, keeping all earlier runs and verdicts intact.
- **Continuation gate to Stage 3 (Held-out):** Proceed to held-out confirmation only for a variant passing Rule 0 AND achieving median `C <= 0.90x v2_back_trie_mlp4` in at least one build on the development screen. Otherwise stop with a scoped obstruction / negative receipt.

### Stage 3 — Held-Out Confirmation & Guard Corpora (Frozen Binary)
- **Machine:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), pinned `taskset -c 0`, Rust 1.99.1, baseline x86-64 and `-C target-cpu=native`.
- **Held-out corpus:** `wikidata[117..233]` (116 blocks, 104,398,845 B, canonical corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), 7 rotating interleaved repeats, WARM and EVICT64 (`64 MiB` flush), one invocation per build, frozen binary SHA-256 recorded before execution.
- **Guards:** `guard_runs`, `guard_text`, `guard_random` (5 WARM repeats per build).
- **Validity:** `ctrl_open_fwd_4lane` `C+E` spread `max/min <= 1.25` in each cell (VOID retained verbatim; at most one unchanged retry).
- **Rule A (Online Constructor Record):** Establishes a new comparable online constructor record iff median `C / v2 <= 0.85` AND `max(C_cand) < min(C_v2)` (zero repeat overlap) in 4/4 held-out cells; weaker supported improvement if `<= 0.95` with zero overlap in 4/4; else no established gain. Report both length-based scratch (comparable to `v2`) and peak allocated capacity honestly.
- **Rule B (Paid Break-Even, informational):** `C+E / ctrl_open_fwd_4lane <= 0.95` in 4/4 held-out cells is a paid VM break-even witness (not a production adoption claim).
- **Rule C (Guards):** Record all three guard corpora; a discovery improvement also checks whether `guard_runs` `C` clears `<= 1.05x ctrl_open_fwd_4lane`.

## 4. Bounds & Invariants
- **Finite budget:** At most 1.8 active work hours total within the current 2-hour hold, local VM only.
- **Scope:** Zero edits to root `src/`, root `Cargo.toml`, `frontier/atlas/catalog.json`, or `research/permutation-compression/`; `#![forbid(unsafe_code)]`; no workstation queue or spending; preserve all prior `v0`–`v3` and BandBipartite receipts and verdicts unchanged.

## 5. Append-Only Variant Log

### Variant `v4a_endpoint_direct` (Stage 1 & Stage 2 complete — diagnostic baseline, superseded by `v4b`)
- **Stage 1 (`endpoint_ref.py`, `data/v4/stage1_ref.json`):** 0 failures across all 125,162 exhaustive permutations ($n=1..5$), 1,000 seeded sparse cases ($n \le 64$), and 1,538 top-3-gram marked-row cases ($n=1..7$). On the 1,024-row one-anchor rotation witness, endpoint induction with spirals takes **3 steps (1 spiral saving 1,020 steps) and 22 retained word nodes** vs `first_return.py`'s **1,024 intersections and 1,025 word nodes**.
- **Stage 2 Exactness (Rule 0):** PASS on all invalid inputs (3/3), exhaustive $n=1..6$ (5,039/5,039), binary $n=1..6$ (642/642), synthetic/multicycle (14/14), guards (3×8/8), and canonical Wikidata (431/431).
- **Stage 2 Census & Dev Screen (`wikidata[0..117]`, baseline x86-64, `data/v4/dev_v4a_base.txt`, VALID spreads `1.0130` WARM / `1.0848` EVICT64):**
  - Structural counts: `initial_nodes = 7,633,351` (`65,242.3/blk`), **`steps = 12,084,547` (`103,286.7/blk`, only `1.58×` initial runs, `8.476` rows/step!)**, `spirals = 5` (8 steps saved), `surviving_bands = 748,369` (`6,396.3/blk`), `wide_links_blks = 28/117`.
  - Conjugation-order diagnostic (first 20 train blocks): `asc` (`1,696,864` steps) beats `rot` (`1,840,567`), `bkt_wide_tail` (`1,865,597`), and `bkt_thin_tail` (`1,783,048`). Word-length histogram across all joins: **`len <= 3`: 38.2%**, **`len 4..7`: 23.8%** (`62.0% <= 7`), **`len 8..15`: 17.7%** (`79.7% <= 15`), **`len > 15`: only 20.3%**; `w == 1` steps: `73.4%`.
  - Baseline WARM dev screen: `v4a` `C = 758.91 ms` (`C+E = 785.78 ms`) vs `v2` `C = 759.96 ms` (`C+E = 787.03 ms`) — `prop` already dropped `-117 ms` (`601.25 -> 484.37 ms`), offset by `tbl = 166.95 ms` (vs `v2` `49.01 ms`), `disc = 108.35 ms`, `mat` DAG expansion + `+11.3 MB` dead spelling bytes (`dict_B = 35.83 MB` vs `v2` `24.51 MB`), and unnecessary spiral checks + 16 B rule writes on 100% of steps (`max_arena_words = 1,663,746` = `6.5 MiB/blk`).
- **Disposition for `v4a`:** Does not clear `<= 0.90x v2` (`0.999x`); motivates `v4b_endpoint_compact` targeting all four evidenced bottlenecks.

### Variant `v4b_endpoint_compact` (frozen before implementation or timing)
- **Hypothesis & distinct mechanisms:** Keep the exact `asc` conjugated endpoint induction mathematics (proven 1.58 steps/initial-run) and eliminate all four bottlenecks observed in `v4a`:
  1. **Branch-and-bound Phase-1 discovery (`discover_top_3gram_bnb`):** Fuse `maximal` + Pass 1b `max_2gram[c1]` tracking; early-decline when `enforce_guard` and `max(counts)*200 < n` (skipping Pass 1b+1c) or `max_2gram*200 < n` (skipping Pass 1c); in Pass 1c, seed `best_len` from `argmax(max_2gram)` first and prune every `c1` bucket and every 2-gram interval with `len2 < best_len`, computing exact `lo3` only when a candidate can tie or beat `(best_len, best_lo)`. Expected to cut `disc` from `~108 ms` to `~35–55 ms` and fix the `guard_runs` `> +5%` discovery overhead.
  2. **Fast `O(r)` exchange setup:** Replace per-run 4-cut loops with a 256-entry `cut_bucket` mask + monotone Side-1 `next_u_cut` cursor; write Side-1 links sequentially (`id - 1` / `id + 1`) and patch only the $\le 2$ anchor ranges on Side 1 (`O(1)` pointer splices).
  3. **7-byte inline `u64` word handles + certified spiral specialisation (`CERTIFIED_WIDTH = 32_768`):** Store `1..=7`-byte words directly in the `u64` handle (`bit 63 == 0`), eliminating **62.0%** of all arena rule allocations and writes (`len <= 7`), and store `8..=15` byte inline rules and `>= 16` byte `[left_u64, right_u64]` DAG rules in a 2-`u64` (`16 B`) rule arena (`rules.len()` cut ~2.6×). Specialise `eliminate::<false>` when `widest <= 32_768` to remove per-step spiral division and extra `prev` loads on normal blocks.
  4. **Zero-dead-byte materialisation (`tmp_word` + `memo`):** Expand unmemoized `len >= 16` rules into a small reusable `tmp_word` scratch buffer before checking the direct-mapped `contents` table; on a hit, append 0 bytes to `rep.spelling` and memoize `memo[id] = old_start`, restoring exact `v2`-sized `dict_B` (`~24.5 MB` train / `~25.5 MB` held-out).
- **Falsifier / continuation gate:** Must pass Rule 0 exactness (100% parity with `v0` on all 5,039 exhaustive + 642 binary + 14 synthetic + 24 guards + 431 Wikidata blocks) AND achieve median `C <= 0.90x v2` in at least one build on the 117-block development screen (`bench4b --split train --repeats 3`). If it passes, freeze binaries and proceed to Stage 3 (116-block held-out 7-repeat WARM/EVICT64 + 5-repeat guards in both baseline and native builds).
- **Stage 2 Exactness (Rule 0):** PASS across all invalid inputs (3/3), exhaustive $n=1..6$ (5,039/5,039), binary $n=1..6$ (642/642), synthetic/multicycle (14/14), guards (3×8/8), canonical Wikidata (431/431), and 100% guard-decline parity with `v2`.
- **Stage 2 Census & Dev Screen (`wikidata[0..117]`, baseline x86-64, `data/v4/dev_v4b_base.txt`, VALID spreads `1.0381` WARM / `1.0109` EVICT64, shared devbox load ~4.0):**
  - Structural wins: `rules = 4,452,469` (**-63.2%** vs `v4a`'s `12,084,555`, only `36.8%` of steps!), `rep = 35,980,232 B` (`dict_B = 24,513,560`, zero dead spelling bytes, 102 B smaller than `v2`'s `35,980,334 B`).
  - Baseline WARM dev screen: **`v4b` `C = 1755.48 ms [1730.54..1769.67]` vs `v2` `C = 2267.00 ms [2240.62..2487.13]` (`0.7744× v2`, `-22.6%`, zero overlap!)**; `prop` dropped **`-46.0%`** (`1835.00 -> 990.91 ms`), `disc` dropped **`-24.1%`** (`310.25 -> 235.39 ms`), `C+E / ctrl4` dropped from `3.0904×` to **`2.4012×`**.
  - Baseline EVICT64 dev screen: **`v4b` `C = 1772.57 ms [1759.84..1790.84]` vs `v2` `C = 2264.84 ms [2250.78..2290.35]` (`0.7826× v2`, `-21.7%`, zero overlap!)**, `C+E / ctrl4 = 2.4479×`.
  - **Remaining bottleneck diagnosed:** `tbl` (`504.23 ms` WARM / `484.94 ms` EVICT64 = **28.7% of `v4b`'s entire `C`**!) stayed as slow as `v4a` because `run_v4b_with` pushed `1.56 MiB` of 24-byte `NarrowNode`s inside the same loop as scattering `f_next` (`256 KiB`), continuously evicting `f_next` from L2, and then touched all `1.56 MiB` of `nodes` a second time.

### Variant `v4c_endpoint_staged` (frozen before implementation or timing)
- **Hypothesis & distinct mechanisms:** Keep `v4b`'s exact BnB discovery and `asc` endpoint induction, and attack both `tbl` (28.7% of `C`) and `elim` cache footprint (`NarrowNode` 24 B -> 16 B):
  1. **Decoupled L2-hot Side-0 staging + single sequential `nodes` write:** Build `f_prev`/`f_next` (`u16` = `128 KiB` each for `Narrow`, `u32` for `Wide`) in a first pass over `run_pos`/`run_byte` *without touching `nodes`*, so 256-way F-bucket linking stays L2-resident; then write `nodes[1..=N]` in **one** 100% sequential pass with sequential Side-1 links (`id-1`/`id+1`) and `O(1)` pointer splices for the $\le 2$ anchor ranges.
  2. **16-byte `NarrowNode16` with 44-bit 5-byte inline word handles:** Pack `links0: u32`, `links1: u32`, and `ww: u64` (low 20 bits = `width`, high 44 bits = `word` handle: tag 0 = `1..=5` inline bytes, tag 1 = 23-bit `rule_id` + 20-bit exact `len`), shrinking the `Narrow` node array by **-33.3%** (`24 B -> 16 B/node`, `1.56 MiB -> 1.04 MiB`, 4 nodes per cache line). Split `short_rules` (`len 6..=15`, zero `memo`) from `long_rules` (`len >= 16`, compact `memo` only for `~20.3%` of steps).
- **Falsifier / selection rule for Stage 3:** Verify Rule 0 exactness (100% parity on all suites + 431 Wikidata blocks), then run paired development screen (`ctrl_open_fwd_4lane`, `v2_back_trie_mlp4`, `v4b_endpoint_compact`, `v4c_endpoint_staged`) on `wikidata[0..117]`. Select whichever of `v4b` or `v4c` is strictly faster on the development screen (keeping both in the binary and recording both honestly) for Stage 3 frozen held-out confirmation (`wikidata[117..233]`, 7 repeats WARM/EVICT64, baseline + native) and guards (5 repeats, baseline + native).
- **Stage 2 Exactness & Dev Screen (`wikidata[0..117]`, baseline x86-64, `data/v4/dev_v4c_base.txt`, VALID spreads `1.0176` WARM / `1.0412` EVICT64):**
  - Rule 0 exactness: PASS on all suites + 431/431 Wikidata blocks + 100% guard-decline parity.
  - `v4c_endpoint_staged` cuts `pk_KiB` by **-32.0%** (`3004.1 -> 2041.4 KiB/blk`) and trims `tbl` by `-10.3%` WARM (`556.97 -> 499.46 ms`), but 5-byte inline handles mint `+952k` extra rules (`5,404,281` vs `v4b` `4,452,469`) and add `ww` bit-packing overhead in `elim`, making `v4c` slower than `v4b` in `prop` (`1143.08` vs `1051.34 ms` WARM; `1205.08` vs `1092.12 ms` EVICT64) and total `C` (`1867.51` vs `1847.80 ms` WARM; `1955.28` vs `1836.28 ms` EVICT64). Both still beat `v2` (`2324.89` / `2306.69 ms`) by ~20% with zero overlap.
  - **Root cause found in `tbl` (`500–557 ms`):** `cut_bucket[ci] == 1` triggered on the largest F-bucket containing `[l3, r3)` (~20–40% of all runs!), sending millions of runs through the split slow path; additionally, `v4b`'s separate `f_prev`/`f_next` staging buffers caused a full second 1.56 MiB pass over `nodes` (~80 B/run traffic) and added 512 KiB of scratch.

### Variant `v4d_endpoint_direct7` (frozen before implementation or timing)
- **Hypothesis & distinct mechanism:** Keep `v4b`'s winning 7-byte inline `u64` handles (`4.45M` rules) and `CERTIFIED_WIDTH` loop, remove the `f_prev`/`f_next` staging buffers and second `nodes` pass (linking Side 0 directly into pre-resized `nodes` in one pass — only 256 active cache lines = 16 KiB L1d — and Side 1 sequentially with $\le 5$ range splices), replace `cut_bucket[ci]` with per-bucket `next_t_cut[ci]` so the split slow path runs $\le 8$ times/block instead of millions, and split `short_rules` (`8..=15 B`, zero `memo`) from `long_rules` (`>= 16 B`, compact `~84 KiB` `memo`).
- **Selection rule for Stage 3:** Verify Rule 0 exactness (100% parity + 431 Wikidata blocks), screen `v4b` vs `v4d` on `wikidata[0..117]` (WARM/EVICT64, 3 repeats), and take the faster variant into frozen Stage 3 confirmation (`wikidata[117..233]`, 7 repeats WARM/EVICT64, baseline + native, plus 5-repeat guards in both builds).
- **Stage 2 dev screen (`data/v4/dev_v4d_base.txt`, `VALID` spreads `1.0170` WARM / `1.0449` EVICT64, loadavg `3.12`):**
  - Rule 0 exactness: **100% PASS** (`3/3` invalid rejected, `5,039/5,039` exhaustive, `642/642` binary, `14/14` synthetic, `24/24` guards, `431/431` Wikidata blocks).
  - WARM (`wikidata[0..117]`): `v4d` `C = 1031.72 [1014.79..1062.00]` vs `v4b` `1134.40 [1080.24..1170.46]` vs `v2` `1497.45 [1467.11..1578.61]` (`v4d` is **`0.6890× v2` (`-31.1%`)** and **`0.9095× v4b` (`-9.1%`)**, zero repeat overlap against both; `tbl` cut **`-41.8%`** from `369.33 -> 214.98 ms`; `CE/ctrl4 = 2.2223` vs `v4b` `2.4557` vs `v2` `3.2169`).
  - EVICT64 (`wikidata[0..117]`): `v4d` `C = 1008.24 [1004.76..1024.49]` vs `v4b` `1155.34 [1095.04..1163.23]` vs `v2` `1504.32 [1488.03..1517.76]` (`v4d` is **`0.6702× v2` (`-33.0%`)** and **`0.8727× v4b` (`-12.7%`)**, zero repeat overlap against both; `tbl` cut **`-38.6%`** from `303.30 -> 186.35 ms`; `CE/ctrl4 = 2.2380` vs `v4b` `2.5251` vs `v2` `3.2677`).
  - Length-based peak scratch: `2,423.6 KiB/blk` (`-19.3%` vs `v4b`'s `3,004.1 KiB/blk`).
- **Stage 3 Confirmation Freeze:** Selected **`v4d_endpoint_direct7`** as the primary candidate, confirmed alongside `v4b_endpoint_compact`, `v2_back_trie_mlp4`, and `ctrl_open_fwd_4lane` (`bench4d` / `guards4d`, plus `ctrl_dense_bwt` in guards) on held-out `wikidata[117..233]` (`7` repeats WARM + EVICT64) and guard suites (`5` repeats) in both baseline x86-64 and `-C target-cpu=native` builds from frozen commit `083eac9aaaa2cd73bd458c41ec2cb209e15284d5` (baseline binary SHA-256 `861c0cb5fc2ea4a572e0a0dd7304d85e1c1bb0f86229a9fa2be72130814a4d3b`, native binary SHA-256 `95c4a8594152eb4b78bb13936be632b912f11ed2a5817a9e5e85d09d96d2b525`).
- **Stage 3 Held-Out & Guard Confirmation (`data/v4/`):**
  - **Rule 0 (Exactness):** **PASS** (`100%` on both frozen binaries: `3/3` invalid rejected, `5,039/5,039` exhaustive, `642/642` binary, `14/14` synthetic, `24/24` guards, `431/431` Wikidata blocks).
  - **Rule A (`v4d` vs `v2_back_trie_mlp4`, `<= 0.85x` + zero overlap):** **3/3 VALID held-out cells PASS + 1/4 UNRESOLVED (`VOID × 2` on Baseline EVICT64)** under shared-VM contention (`loadavg ~2.6–3.3`):
    - Baseline WARM (`VALID 1.0980`): `v4d C = 1080.77 [1033.08..1166.04]` vs `v2 1591.08 [1530.74..1986.81]` (**`0.6793× v2`**, `-32.1%`, zero overlap, `+364.7 ms` gap).
    - Native WARM (`VALID 1.1597`): `v4d C = 1042.62 [1011.43..1084.68]` vs `v2 1556.57 [1521.04..1589.40]` (**`0.6698× v2`**, `-33.0%`, zero overlap, `+436.4 ms` gap; also zero overlap vs `v4b` `[1135.66..1300.85]`).
    - Native EVICT64 (`VALID 1.0904`): `v4d C = 1024.19 [1004.87..1112.06]` vs `v2 1546.46 [1518.08..1576.41]` (**`0.6623× v2`**, `-33.8%`, zero overlap, `+406.0 ms` gap; also zero overlap vs `v4b` `[1137.36..1183.52]`).
    - Baseline EVICT64 (`VOID 1.4198` Run 1 / `1.6021` Run 2 -> **UNRESOLVED**, single allowed retry honoured): raw Run 2 median `1052.92 [1011.33..1369.78]` vs `v2 1572.61 [1523.33..1738.06]` (`0.6695× v2`, zero overlap).
    - Held-out scratch (`v4d`): `2,439.7 KiB/blk` avg length-based (`6,707.7 KiB` max len / `10,570.0 KiB` max allocated capacity; vs `v2` `653.0 KiB` avg len). Persistent rep: `36,826,904 B` (`422,682` words, 41 B smaller than `v2`, bit-identical to `v0`).
  - **Rule B (Paid Break-Even vs `ctrl_open_fwd_4lane`):** **FAIL (0/3 VALID cells).** `C+E / ctrl4` drops from `3.02–3.10×` (`v2`) to **`2.0659–2.1154×`** (`v4d`, closing nearly half the remaining gap to VM break-even).
  - **Rule C (Guards):** `guard_runs` **PASS** in 2/2 VALID builds (`baseline 1.2377`: `v4d 17.60` vs `ctrl4 21.32 ms`; `native 1.2387`: `v4d C = 17.30` vs `ctrl4 16.75 ms` = `+3.31%`, `C+E = +2.76% <= +5%`, fixing `#2132`'s `+6.5–8.9%` FAIL); `guard_random` **VALID** in 2/2 builds (`1.0745–1.1531× ctrl4` vs `v2`'s `2.16–2.19×`, cutting discovery overhead by `~87%`); `guard_text` **RECORDED GUARD FAILURE** preserved (`baseline` Run 1 `VALID 1.0383`: `U_1/n = 80.99%`, `442 KB > 320 KB`, `v4d C+E = 8.56` vs `v2 14.64` vs `ctrl4 0.92 ms`; native `VOID × 2` -> `UNRESOLVED`).
- **Final immutable receipt:** `frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md`.





