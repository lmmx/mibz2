# Pre-Data Frozen Registration: Multi-Sentinel $K$-Lane SoA Endpoint Induction for `top_3gram_flat_c32_1lane` (`v5`)

- **Date:** 2026-12-02 (frozen BEFORE any Stage 1–3 measurements or code timing)
- **Investigation:** `permutation-constructor-golf--top3gram-multisentinel-induction`
- **Mechanism:** `multisentinel-soa-endpoint-induction`
- **Session:** `14d511b5a403` (`antigravity`)
- **Base commit:** `f9113c954811e66c2ed2142f51a298cb6a5c780b` (`origin/master`)
- **Draws on:**
  - `frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md@f9113c954811e66c2ed2142f51a298cb6a5c780b`
  - `research/permutation-constructor-probes/top3gram-flat-c32@f9113c954811e66c2ed2142f51a298cb6a5c780b`
  - `research/labelled-interval-contracts/@f9113c954811e66c2ed2142f51a298cb6a5c780b`

## 1. Target Product Contract (Exact, Unchanged)

Exact `top_3gram_flat_c32_1lane` (`#2109`, `#2132`, `#2190`/v4):
- Input: BWT block represented by MTF/RLE2 `records: &[u16]`, length `n` (`1 <= n <= 900_000`), marked row `orig_ptr < n`, and `enforce_guard: bool`.
- Selection: unique lexicographically-smallest-`l3` maximum-length 3-gram interval `[l3, r3)` on the BWT $F$-domain (density guard `enforce_guard => (r3 - l3) * 200 >= n`).
- Anchor set: `A = [l3, r3) U {orig_ptr}` with `m = |A|` (`AnchorGeom` ordering).
- Output: exact `FlatSpanMap` (`edges: Vec<u32>`, optional `extra: Vec<u32>`, `spans: Vec<u64>`, `spelling: Vec<u8>` padded with `INLINE32 = 32` zero bytes) representing the exact forward first-return map $\text{FL}|_A: A \to A \times \Sigma^+$, consumed by the unchanged 1-lane zero-`memcpy` consumer `consume_flat_c32_1lane`.
- Exactness invariant: for every anchor $a \in \{0, \dots, m-1\}$, the decoded `(next_anchor, word_slice)` is bit-for-bit identical to `v0_fl_chase`, and full walk replay from `mark` is byte-for-byte identical to `mibz2::bwt::walk`.
- Safety invariant: `#![forbid(unsafe_code)]`, zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

## 2. Distinct Mechanisms Under Investigation

Prior record `v4d_endpoint_direct7` (`0.662–0.679x v2`, `2.07–2.12x ctrl_open_fwd_4lane`, `2,439.7 KiB/blk` avg / `10.57 MiB` max scratch) is limited by four coupled costs:
1. `elim` (~48% of `C`): serial 1-lane pointer chasing (`MLP = 1`) over a `24 B/node` bit-packed AoS `NarrowNode` array (`~1.56 MiB`, `6x` Haswell 256 KiB L2).
2. `tbl` (~19% of `C`): 256-bucket random scatter into `1.56 MiB` `NarrowNode` array in a separate pass after `disc`.
3. `mat` (~20% of `C`): byte-slice hashing and `rep.spelling` reads on every surviving `len <= 7` inline and `8..=15` short handle, plus `u32::MAX` `memo` fills.
4. `disc` (~12% of `C`): separate `maximal` + Pass 1b + Pass 1c passes.

We test four distinct, composable mechanisms (proved in `PROOFS.md`):
- **M1 (L2-Resident Unpacked SoA Topology + `u16` Width Closure, Theorem 2):** Split `NarrowNode` (`24 B` padded/bit-packed AoS) into separate unpacked SoA arrays: `links0: Vec<[u16; 2]>` (`253 KiB` avg, L2-resident), `links1: Vec<[u16; 2]>` (`253 KiB`, L2-resident), `widths: Vec<u16>` (`126 KiB`, exact via width monotonicity whenever `widest <= 65_535`), and `words: Vec<u64>` (`506 KiB`, touched only for `(x, y)` and never for linked-list neighbors or Side-0 `tbl` linking). Eliminates bit-masking shifts/unpacks and cuts `tbl` random scatter footprint `6x` (`1.56 MiB -> 253 KiB`).
- **M2 (Exact Multi-Sentinel $K$-Lane Round-Robin Elimination, Theorem 1):** Partition $B = [m, n)$ into $K \in \{2, 4, 8\}$ contiguous regions separated by zero-width sentinel nodes at coordinates $m = p_0 < p_1 < \dots < p_K = n$ (at most $2(K-1)$ extra splits). Advance all $K$ independent elimination cursors `(x_k, y_k)` in round-robin lockstep, unlocking hardware out-of-order MLP across independent L2/L3 misses with zero conflict-checking overhead and 100% exact semantics (including exact spiral contractions).
- **M3 (Direct Handle-Keyed Materialisation & Compact Scratch):** Intern `len <= 7` inline `u64` handles directly via a fixed L1/L2 `u64 -> code` cache (zero `rep.spelling` reads on hit, direct `u64` hash), intern `8..=15 B` `short_rules` via `[u64; 2]` direct comparison without byte-buffer copying, and trim rule/memo scratch.
- **M4 (Single-Pass Fused Discovery/Linking or Layout Refinement, Theorem 3):** Test fusing `maximal` with BnB 2-gram collection and/or F-bucket-aligned sentinel placement / F-ordered node layout on the Stage 2 train set if warranted by the Stage 2 phase ledger.

## 3. Experimental Plan & Train / Held-Out Split

- **Stage 1 (Python Conformance, `verify_multisentinel.py`):** Verify Theorem 1 against `research/labelled-interval-contracts/{first_return,top3gram,check}.py` across all exhaustive permutations $n = 1..=5$ with $K \in \{1, 2, 3, 4\}$ sentinels and round-robin + adversarial schedules, `1,000` seeded sparse multibyte/multicycle cases ($n \le 64$, $K \in \{2, 4, 8\}$), `rotation_one_anchor_1024` ($K \in \{1, 2, 4, 8\}$), and `1,538` top-3-gram marked-row cases ($n = 1..=7$, $K \in \{1, 2, 4\}$). Required: `0` failures.
- **Stage 2 (Train Development Screen, `wikidata[0..117]`, 117 Open blocks):** Build standalone `#![forbid(unsafe_code)]` Rust crate with in-binary controls (`ctrl_open_fwd_4lane`, `v2_back_trie_mlp4`, `v4d_endpoint_direct7`) and append-only `v5` variants (`v5a`..up to 6 variants max). Measure per-phase breakdown (`disc`, `tbl`, `elim`, `mat`, `E`, `pk_KiB`, `steps`, `rules`) on `wikidata[0..117]` only. Freeze the single winning `v5` finalist (and up to 1 ablation comparator) before touching `wikidata[117..233]`.
- **Stage 3 (Frozen Held-Out Confirmation, `wikidata[117..233]`, 116 Open blocks, `104,398,845 B`):**
  - Corpora: canonical `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`).
  - Builds: `baseline` (default x86-64 release) and `native` (`RUSTFLAGS="-C target-cpu=native"` release), recording exact binary SHA-256s.
  - Cells: `WARM` and `EVICT64` (`64 MiB` cache flush before each arm), pinned single-thread (`taskset -c 0`), `n = 7` rotating interleaved repeats.
  - Timing: record **both** nanosecond thread CPU time (`/proc/thread-self/schedstat` field 0, `#![forbid(unsafe_code)]`) and monotonic wall time side-by-side per repeat. Primary validity and ratio decisions use thread CPU time (immune to concurrent VM preemption that caused `VOID` wall spreads in `v4`); wall time is reported alongside in every table and raw TSV.
  - Validity rule: a held-out cell is `VALID` iff `ctrl_open_fwd_4lane` `C+E` thread-CPU spread `max / min <= 1.25`. At most **one** retry per `VOID` cell; all `VOID` files retained append-only.
  - Guard corpora (`n = 5` WARM repeats, both builds): `guard_runs` (`8 x 200k`), `guard_random` (`8 x 100k`, forced Open), `guard_text` (`8 x 40k`, synthetic JSON-like BWT), matching `top3gram-flat-c32` identically.

## 4. Pre-Data Frozen Disposition Rules

- **Rule 0 (Exactness):** `0` failures in Stage 1 (`verify_multisentinel.py`) and Stage 2/3 Rust exactness (`3/3` invalid rejected, `5,039/5,039` exhaustive $n=1..=6$, `642/642` binary $n=1..=6$, `14/14` synthetic/multicycle, `24/24` guards, `431/431` Wikidata blocks bit-exact on per-anchor `(next_anchor, word)` and full replay vs `mibz2::bwt::walk`). Any failure is an immediate STOP.
- **Rule A (Primary — New Exact Constructor Record vs `v4d_endpoint_direct7`):**
  - **PASS** iff in `4/4` `VALID` held-out cells (`{baseline, native} x {WARM, EVICT64}`):
    1. `C_median(v5) <= 0.80 * C_median(v4d)` (`>= 20%` faster constructor on thread CPU),
    2. zero repeat overlap (`max_cpu(v5) < min_cpu(v4d)`),
    3. `total_B(v5) <= total_B(v4d)` (no persistent size regression), and
    4. `E_median(v5) <= 1.05 * E_median(v4d)` (consumer speed preserved).
  - **PARTIAL** if `<= 0.90 * C_median(v4d)` with zero overlap in `4/4` `VALID` cells (still a confirmed improvement, recorded honestly as failing the 20% primary bar).
  - **FAIL / SCOPED OBSTRUCTION** otherwise.
- **Rule B (Stretch — Paid Break-Even vs Production `ctrl_open_fwd_4lane`):**
  - **PASS** iff `C+E_median(v5) <= 0.95 * C+E_median(ctrl_open_fwd_4lane)` with zero repeat overlap in `4/4` `VALID` held-out cells.
- **Rule C (Scratch & Guards):**
  - Peak length-based scratch `pk_KiB(v5) <= pk_KiB(v4d)` (target `<= 0.80 * pk_KiB(v4d)`).
  - `guard_runs`: `8/8` declined, `0` Phase-2 work, `C+E(v5) <= 1.05 * C+E(ctrl4)` in both builds.
  - `guard_random`: `8/8` declined, `0` Phase-2 work, `C+E(v5) <= 1.15 * C+E(ctrl4)` in both builds.
  - `guard_text`: exactness PASS; timing/size reported honestly (known `top_3gram` regime limitation).

## 5. Finite Effort & Compute Budget

- Wall-clock budget: `<= 4 hours` (lease ceiling), `<= 6` Stage-2 variants, `<= 1` retry per `VOID` Stage-3 cell.
- Marginal-value stop: stop Stage 2 refinement once the best variant either clearly clears Rule A on train with no remaining `>= 10%` unexploited phase lever, or all four mechanisms (`M1`–`M4`) are falsified on train.
- Scope boundary: standalone constructor probe and unpriced receipt only (`frontier/atlas/catalog.json`, `src/`, root `Cargo.*`, and `bench/workstation-queue.txt` untouched).
