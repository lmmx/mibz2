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
*(Entries appended before timing each distinct variant.)*
