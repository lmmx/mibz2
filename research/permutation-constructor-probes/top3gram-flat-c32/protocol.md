# Frozen Protocol: First Exact Online Constructor Baseline for `top_3gram_flat_c32_1lane`

**Claim:** `permutation-constructor-golf`
**Status:** Frozen before any timing data (RULES C1a; `frontier/claims/permutation-constructor-golf.toml`)
**Probe crate:** `research/permutation-constructor-probes/top3gram-flat-c32/` (`#![forbid(unsafe_code)]`, standalone, zero root `Cargo.toml`, `src/`, or `frontier/atlas/catalog.json` edits)

## 1. Target Contract & Distinct Mechanisms

**Target product:** `top_3gram_flat_c32_1lane` (witnessed prebuilt in `frontier/atlas/products/2026-12-01-kgram-flat-frontier.md`, PR #2109):
- **Anchor set:** $A = I(\text{top\_3gram}) \cup \{\text{orig\_ptr}\}$, where $I(\text{top\_3gram}) = [L_3, R_3)$ is the longest contiguous BWT 3-gram interval (ties broken by smallest $L_3$, mathematically identical to `find_top_kgram_interval(&fl, &f_byte, 3)` on every finite string $L$).
- **Exact representation (`FlatSpanMap`):**
  - `edges: Vec<u32>` (`4 B/anchor`, packing `(code << bits) | next_anchor` when `|V| <= 1 << (32 - bits)`, else `next_anchor` with `extra: Vec<u32>` holding `code`);
  - `spans: Vec<u64>` (`8 B/word`, packing `(len << 32) | start`);
  - `spelling: Vec<u8>` (concatenated emitted words + 32-byte trailing pad for zero-`memcpy` 32-byte chunk copies);
  - `mark: u32`, `bits: u32`.
- **Consumer:** Exact 1-lane `consume_flat_c32_1lane` (32-byte safe chunk copy loop + periodic `repeat(n, out)`), verified 100% byte-identical to `mibz2::bwt::walk`.
- **Scope admission gate (`Open`-regime only, per Q2 cross-corpus obstruction in #2109):**
  - Admitted only when `open_cap(records.len(), n, orig_ptr, forced)` admits the block (`1/64 <= r/n < 0.21`) **and** post-discovery top-3-gram density satisfies `m * 200 >= n` (`m / n >= 0.5%`, mean word length `<= 200 B`). When declined (unless forced in exactness testing), falls back cleanly before Phase 2.

**Shared Phase 1 — Exact $O(r)$ Run-Space Top-3-Gram Discovery (zero `FL` array, zero `F_byte` array):**
- Because $(F[x], F[\text{FL}[x]], F[\text{FL}^2[x]])$ is lexicographically non-decreasing in $x$ for every string $L$, every $k$-gram interval is a single contiguous interval.
- Pass 1a merges maximal $L$-runs from `records: &[u16]` into `run_pos`, `run_byte`, and `counts[256]`.
- Pass 1b sweeps $L$-runs across $F$-bucket boundaries $I(c_2)$ to compute `run_dst` and collect non-empty 2-gram interval lengths `two_grams[c_1]` in exact lexicographic `(c_1, c_2)` order (zero sorting, ~12 KiB).
- Pass 1c sweeps $L$-runs across `two_grams[c_1]` intervals, tracking `cur_dst[c_0]` to evaluate every non-empty 3-gram interval `[hi3 - len3, hi3)` and pick the exact `(L_3, R_3)` with smallest `L_3` on ties.

**Three distinct online Phase-2 mechanisms (all from `records: &[u16]`, `#![forbid(unsafe_code)]`):**
1. **`v0_fl_chase` (Direct Packed-`FL` Online Baseline):**
   - Builds a packed `fl_packed: Vec<u32>` (`(f_byte << 20) | fl_y`, `4*n` bytes, no separate `l_buf` or `f_byte`) directly from maximal $L$-runs, then chases each anchor in $A$ forward through `fl_packed` with a flat open-addressing word hash table referencing `spelling` directly (zero per-word `Vec<u8>` allocations).
2. **`v1_back_trie` (Zero-`FL`, Zero-`HashMap`, Packed-`u64` $L$-Run Backward-$\text{LF}$ Affine-Segment Trie):**
   - Never allocates `fl` (`4*n` B) and never uses a `HashMap` for word deduplication.
   - Packs each $L$-run into one `u64`: `end | ((dst.wrapping_sub(pos) & 0xF_FFFF) << 20) | (byte << 40)` (`8 B/run`), indexed by an L2-resident 32-row coarse table `bucket_run[x >> 5]`.
   - Exploits the exact backward-trie theorem: starting from $A = [L_3, R_3) \cup \{\text{orig\_ptr}\}$, every backward step $\text{LF}_c([u, v))$ maps a contiguous BWT interval to one contiguous interval that is either 100% inside $[L_3, R_3)$ (a provably unique leaf word, filling `edges` sequentially across affine segments) or 100% disjoint from $[L_3, R_3)$ (recurse). Singleton nodes (`width == 1`) execute a zero-allocation scalar backward loop. (`orig_ptr` outside $[L_3, R_3)$ is handled explicitly by point-splitting if encountered and as its own width-1 root.)
3. **`v2_back_trie_mlp4` (Zero-`FL`, Zero-`HashMap` Backward-$\text{LF}$ Trie + 4-Way Pipelined Singleton MLP Chase):**
   - Identical Phase 1 and multi-row trie DFS as `v1_back_trie`, but buffers independent singleton nodes (`width == 1`) into a small L1d-hot batch queue (up to 32 singletons with a compact suffix arena) and drains 4 lanes concurrently per step to overlap independent L3 `runs` cache misses.

## 2. Matched Controls

- `ctrl_open_fwd_1lane`: Production `OpenCells` online constructor (`A6a + A6b + A6c_fwd`, mirrored from `band-bipartite-f1a/src/open_core.rs`) + 1-lane forward `emit`.
- `ctrl_open_fwd_4lane`: Production `OpenCells` online constructor + 4-lane anchor setup + 4-lane forward `emit` (primary paid `C + E` comparator).
- `ctrl_dense_bwt`: `mibz2::bwt::build` + `mibz2::bwt::walk` (reference for non-Open guards).

All arms charge every constructor phase (`discover`, `table/fl`, `prop/chase`, `pad/final`) and actual `emit` consumer, plus tracked peak scratch (`pk_KiB/blk`) and persistent representation bytes (`struct_B + dict_B`).

## 3. Exactness & Guard Verification (Mandatory Before Timing)

1. **Exhaustive generic finite permutations (`n = 1..=6`):** All `873` bijections × all `orig_ptr` (`5,039` cases) + invalid-input rejections (`n = 0`, `orig_ptr >= n`, record sum mismatch). Verify $O(r)$ `(L_3, R_3)` equals brute-force `find_top_kgram_interval`, every anchor edge matches brute-force `FlatSpanMap`, and all three arms decode byte-identically to `mibz2::bwt::walk`.
2. **Synthetic BWT, self-overlapping 3-gram, and non-BWT multicycle stress suite:** `n = 1`, `n = 2 (p = 0, 1)`, constant `"a"^64`, periodic `"abac"^256`, `"aaab"^512`, `"aba"^300`, `"ab"^500`, run-heavy `4k`, de Bruijn `B(2,6)`, JSON-like, and non-BWT multicycle (`n = 64`, `n = 4096`).
3. **Full Wikidata exactness (`431` blocks):** All `233` Open-admitted + `198` forced non-admitted blocks of `wikidata.bz2` verified for bit-exact `(L_3, R_3)` and 100% byte-exact decoded output across all 3 arms.
4. **Deterministic guard corpora:** `guard_runs` (`8 × 200k`), `guard_text` (`8 × 40k` BWT), and `guard_random` (`8 × 100k` forced) verified 100% byte-exact when forced and verified for clean admission/fallback under normal gating.

## 4. Corpus, Split, Hardware & Repeat Design

- **Primary corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, built from `origin/bench-data` `a0692452`), split identically to `#992`/`#1013`/`#2060`/`#2109`:
  - **Train:** first `117` Open-admitted blocks (`105,298,817` B).
  - **Held-out:** last `116` Open-admitted blocks (`104,398,845` B) — evaluated ONLY after code and protocol are frozen.
- **Hardware & builds:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1`, pinned single-thread (`taskset -c 0`), both **baseline x86-64** and **`-C target-cpu=native`**.
- **Repeats & cache regimes:** **7 rotating interleaved repeats** on held-out Wikidata in both **WARM** and **EVICT64** (64 MiB flush before each arm pass); **5 WARM repeats** on guards. Record complete per-repeat raw TSVs, median `[min..max]`, binary SHA-256 digests, and `/proc/loadavg` / process `maxrss`.

## 5. Frozen Decision & Marginal-Value Rules (Strict C2)

- **Rule 0 (Exactness & Interval Parity):** 100% pass across all exhaustive, synthetic, Wikidata (`431` blocks), and guard checks in both baseline and native builds. Any failure is an immediate STOP.
- **Rule 1 (Validity & First Online Baseline):** A build run is `VALID` iff `ctrl_open_fwd_4lane` `C + E` repeat spread `max / min <= 1.25` in both WARM and EVICT64 (contended runs retained transparently as `VOID`). Any `VALID`, Rule-0-passing arm establishes the **first comparable exact online constructor baseline** for `top_3gram_flat_c32_1lane` (unpriced receipt in `frontier/atlas/constructors/`; valuation owns `catalog.json` import).
- **Rule 2 (Zero-`FL` / Zero-`HashMap` Mechanism Test — `H1`):** Compare `v1_back_trie` and `v2_back_trie_mlp4` against matched `v0_fl_chase` across all 4 held-out cells (`baseline`/`native` × `WARM`/`EVICT64`). Declare a clear zero-`FL` constructor win only if `C_cand / C_v0 <= 0.90` and peak scratch is strictly lower in 4/4 cells; otherwise report per-cell ratios, phase breakdown, and root cause honestly.
- **Rule 3 (Paid `C + E` vs Production `ctrl_open_fwd_4lane` — `H2`):** Compare full paid `C + E` of the best online `top_3gram_flat_c32_1lane` arm against matched `ctrl_open_fwd_4lane` across all 4 held-out cells (`<= 0.95` in 4/4 cells for a paid VM break-even witness; standalone VM receipt only, not a decoder adoption claim or i9 measurement).
- **Rule 4 (Guards):** Clean fallback on `guard_runs` (`C` within `+5%` of `ctrl_open_fwd_4lane`, 0% transcript blowup) and `guard_random` (rejected by post-discovery `m * 200 >= n` gate with 0% Phase-2 work and 0% transcript blowup).
- **Rule 5 (Conservation & Scope):** Preserve all raw logs, per-repeat TSVs, and any VOID/guard failures verbatim. No unchanged reruns to flip a verdict, no root `Cargo.toml`/`src/`/`catalog.json` edits, no workstation queue entry or spending.
