# Frozen Protocol: Band-Space Disjoint-Class Contraction (`BandBipartite`) for `f1a`

**Claim:** `permutation-constructor-golf`
**Status:** Frozen before any timing data (RULES C1a; `frontier/claims/permutation-constructor-golf.toml`)
**Probe crate:** `research/permutation-constructor-probes/band-bipartite-f1a/` (`#![forbid(unsafe_code)]`, standalone, zero root `Cargo.toml` or `src/` edits)

## 1. Target Contract & Distinct Mechanism

**Target:** Atlas product `f1a` (`F1a_repair_inl16`: `tau = 2`, inline words `<= 16 B`, **0% one-use inline words**, exact production `Open` forward `emit` consumer at 1 lane and 4 lanes).

**Why prior post-A6c constructors stopped (`#992`, `#1013`, `#1038`, O1/O2):**
- Post-A6c `F`-bucket contraction (`#1013`, `#1038`) materialised `edges[0..m]` (`13.53M` rows on held-out) and then chased pointers across `edges[0..m]`. Even bare `prep_tag + pure_chase4` hit `30.6 ms` (train), and full `r1_clean1_2part` contraction cost `95.94–98.86 ms`.
- Labelled powers `O1` shattered (`1.8` rows/piece on `T`), and independent row-gather doubling `O2` cost `66–78 ms` per round over `13.53M` rows (`4.9–5.8 ns/row`).

**Distinct mechanism (`BandBipartite` — zero row-graph chasing, operates between `A6b` and `A6c`):**
1. **Destination-order band partition (`O(B log B)` / radix, `B ≈ 7.1k/blk`):** Sort `A6b`'s `B` bands by `b.dst()`, producing a contiguous disjoint partition `bands_by_dst` of `[0, m)`. Every retained vertex `j in [0, m)` sits in a unique `DstBand` `b'` with outgoing word `w_out(j) = b'.code` and successor `next(j) = Q_{b'.bucket}[b'.z_start + (j - b'.dst)]`.
2. **Sequential band-intersection digram census (`O(R_thin + B)`, zero `edges` reads):** Merge `A6a`'s thin runs in strictly increasing `j = 0..m` order against `cursors[a]` in `bands` (giving `w_in(j) = b.code`) and a single monotone pointer `di` in `bands_by_dst` (giving `w_out(j) = b'.code`). Every intersection interval `[j, j + span)` shares an exact digram `(w_in, w_out)`. Accumulate exact counts for mergeable pairs (`len(w_in) + len(w_out) <= 16`).
3. **Disjoint-class independent-set theorem & greedy Max-Directed-Cut:**
   - Filter digrams to `count >= tau = 2` (strictly enforcing 0% one-use words).
   - Partition word codes into disjoint sets `A` (`side = 0`) and `B` (`side = 1`) via deterministic greedy weighted Max-Directed-Cut over the sparse reused-digram graph.
   - Define `D_cut = {(c1, c2) : side[c1] = 0, side[c2] = 1, count(c1, c2) >= 2, len(c1) + len(c2) <= 16}`, and eliminated vertices `S = {j in [0, m) \ {mark} : (w_in(j), w_out(j)) in D_cut}`.
   - **Exactness invariant:** Because `A ∩ B = ∅`, for any `j in S`, `w_in(next(j)) = w_out(j) in B => next(j) not in S`, and `w_out(prev(j)) = w_in(j) in A => prev(j) not in S`. Thus `S` is mathematically guaranteed to be an independent set on **every** permutation (BWT or non-BWT, single-cycle or multi-cycle, any 1-cycle automatically excluded since `w_in == w_out`).
4. **Direct fused wiring replacing `A6c` (zero reads from `edges`, sequential `Q_a` reads):**
   - Walk the same `(thin_run ∩ b ∩ b')` intervals. For kept `j` with kept `u`, write `(w_in, j)`; for eliminated `j in S` (both `u` and `v = next(j)` guaranteed kept), read `v` sequentially from `Q_{b'.bucket}` and write `(fused_code, v)`. Skip eliminated `u in S`.
   - Compact variant uses an L1d-resident bitvector + 64-bit-block prefix-sum `rank1` (`~21.8 KiB` for `m = 116k`) to renumber `[0, m) -> [0, m')` where `m' = m - |S|`, shrinking `edges` directly toward L2.

## 2. Candidate Arms & Train Selection

All arms charge **every** phase: `A6a` (including `q_ranks`), `A6b`, `band_sort`, `census+cut`, `dict_mat`, `rank_build`, `wire`, `lanes` (where applicable), and actual `emit` consumer.

- **Controls (matched in-harness):**
  - `ctrl_fwd`: Open `A6a + A6b + A6c_fwd` + 1-lane forward `emit`.
  - `ctrl_fwd_4lane`: Open `A6a + A6b + A6c_fwd` + 4-lane anchor setup + 4-lane forward `emit`.
- **Candidate arms:**
  - `B1_uncompact`: `BandBipartite` (full short-word cut) wired directly into `edges[0..m]` (no rank table), 1-lane forward `emit`.
  - `B2_compact`: `BandBipartite` (full short-word cut) compacted via L1d `rank1` into `edges[0..m']`, 1-lane forward `emit`.
  - `B3_compact_4lane`: `B2_compact` + 4-lane anchor setup + 4-lane forward `emit`.
  - `B4_lit_only_compact`: Train ablation restricting the digram table to literal×literal (`c1 < 256 && c2 < 256`) in a flat `256×256` L2 table (zero hashing) + L1d `rank1` compaction, 1-lane forward `emit`.
- **Train-only selection (`train[0..117]`):**
  - Compare `B4_lit_only_compact` vs `B2_compact` (full short-word cut) and select `min_cut_frac in {0.0, 0.15, 0.25}` on train before running held-out. Report ALL arms transparently on held-out without hiding losing arms.

## 3. Exactness & Guard Verification (Mandatory Before Timing)

1. **Exhaustive generic finite permutations (`n = 1..=6`):** All `1 + 2 + 6 + 24 + 120 + 720 = 873` permutations (all cycle types, fixed points, involutions, multicycles) with synthetic byte labels verified exact on orbit reconstruction and bijection preservation, plus explicit invalid-input rejection (`n = 0`, `p >= n`, duplicate/out-of-range permutation checks).
2. **Synthetic BWT & non-BWT stress suite:** `n = 1`, `n = 2 (p = 0, 1)`, constant `64`, dense `4k`, periodic `abac^256`, `aaab^512`, `ab^500`, run-heavy `4k`, generalized de Bruijn / structured JSON-like, and arbitrary non-BWT multicycle (`n = 64`, `n = 4096`).
3. **Corpus exactness:** 100% byte-identical to `mibz2::bwt::walk` on all `233` admitted + `198` forced non-admitted blocks of `wikidata.bz2`, and on all deterministic guard corpora (`runs`, `text`, `random`).

## 4. Corpus, Split, Hardware & Repeat Design

- **Primary corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), built from `origin/bench-data`, split identically to `#992`/`#1013`/`#1038`:
  - **Train:** first `117` Open-admitted blocks (`105,298,817` rows).
  - **Held-out:** last `116` Open-admitted blocks (`104,398,845` rows).
- **Guard suites (deterministic, fixed seed, kept separate from admitted Wikidata metrics):**
  - `guard_runs`: thick-run-dominated synthetic blocks (`16 × 900k` rows).
  - `guard_text`: repetitive ASCII prose/JSON synthetic blocks (`16 × 900k` rows).
  - `guard_random`: high-entropy pseudo-random blocks (Open forced, `8 × 200k` rows) verifying clean fallback and overhead bound.
- **Execution:** Single thread pinned to CPU 0 (`taskset -c 0`), 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, 32 KiB L1d, 256 KiB L2, 45 MiB L3). Both **baseline x86-64** and **`-C target-cpu=native`**. **7 interleaved repeats** on held-out (**3** on train), measuring both **warm** (per-block in-situ) and **cold** (64 MiB flush before each arm pass). Report median and `min..max`.

## 5. Frozen Decision & Marginal-Value Rules

- **First baseline record:** Any exact, guard-verified arm establishes the first comparable online constructor baseline for `f1a` in `frontier/atlas/constructors/` (unpriced; no fabricated current decoder price).
- **H1 (zero-chase constructor overhead vs `#1038`):** Compare contraction overhead `ΔC = total_C - C_ctrl_fwd` against `#1038`'s `r1_clean1_2part` (`95.94–98.86 ms`) and bare `prep+chase4` floor (`30.6 ms` on train).
- **H2 (paid `C + E` comparison):** Compare full paid `C + E` against matched `ctrl_fwd` (1-lane) and `ctrl_fwd_4lane` (4-lane), plus guard overhead `<= 5%` on `guard_runs`/`guard_random`.
- **Stop / disposition:** No unchanged retries, no root dependency or default-code changes, no workstation queue entry or spending. Record exact results, persistent/peak memory, phase breakdown, and scoped disposition whether H2 passes or fails.
