# Frozen Pre-Data Registration: L2-Resident SoA Endpoint Induction & Open-Precontracted First-Return Construction for `top_3gram_flat_c32_1lane` (`v5`)

- **Investigation:** `permutation-constructor-golf--top3gram-l2-hybrid-induction`
- **Programme:** `permutation-constructor-golf`
- **Mechanisms:** `soa-l2-endpoint-induction`, `open-precontracted-first-return`
- **Base commit (`origin/master`):** `bedd226927d226f72a11e72ee682587fc01ef352`
- **Draws on (provenance):**
  - `bedd226927d226f72a11e72ee682587fc01ef352:frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md` (`v4d_endpoint_direct7` current online constructor record: `-32.1%..-33.8%` vs `v2`, `2.07-2.12x ctrl_open_fwd_4lane`, `2,439.7 KiB/blk` avg scratch)
  - `bedd226927d226f72a11e72ee682587fc01ef352:research/permutation-constructor-probes/top3gram-flat-c32/src/endpoint_v4b.rs`
- **Target product contract:** Exact `top_3gram_flat_c32_1lane` (`FlatSpanMap`: `n`, `mark`, `bits`, `l3`, `r3`, `edges`, `extra`, `spans`, `spelling` + 32-byte zero pad, consumed by verbatim `consume_flat_c32_1lane`; gated to `Open`-regime blocks with `m * 200 >= n`).
- **Safety & isolation:** `#![forbid(unsafe_code)]`, zero external crates beyond local path `mibz2`, zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

## 1. Research Question & Two Distinct Mechanisms

`v4d_endpoint_direct7` proved direct conjugated interval-exchange endpoint induction beats backward-LF trie propagation (`v2_back_trie_mlp4`) by `32-34%`, leaving `C+E` at `2.07-2.12x ctrl_open_fwd_4lane` on held-out Wikidata (`116` blocks) with `2,439.7 KiB/blk` avg scratch (`10.57 MiB` max). Its phase ledger (`elim ~48%`, `tbl ~19%`, `mat ~20%`, `disc ~12%`) exposes two distinct untested routes:

1. **Mechanism 1 (`soa-l2-endpoint-induction`, variants `v5a`, `v5b`):**
   - Replace `v4d`'s `24 B/node` AoS `NarrowNode` (`1.56 MiB` for `65k` nodes, `6x` L2, 4 B padding per node) with a **4-array SoA** (`links0: Vec<u32>`, `links1: Vec<u32>`, `width: Vec<u32>`, `word: Vec<u64>`), shrinking each side's active link topology to `256 KiB` (L2-resident, 16 nodes/cache-line) so neighbor pointer updates never pull cold `word`/`width` bytes.
   - Keep `tail0`/`tail1` in registers, replace `aw == bw` `pop_tail0 + insert_after0 + cut0 + pop_tail1` with direct Side-0 replacement (handling adjacent `yn0 == x` explicitly), initialize `links1` in a single sequential pass, fast-path `in_a_f` on non-anchor bytes, and eliminate `tmp_word` double-copying in `mat` by expanding directly onto `rep.spelling` (truncating on dedup hit) with `u64`-word hashing and a direct-mapped `inline_cache` for `len <= 7` handles.
   - In `v5b`, test fused discovery+init, compact rule storage / peak-scratch reduction, and gauge-invariant complement bucket ordering or step-reducing algebraic refinements (selected strictly on train `wikidata[0..117]`).

2. **Mechanism 2 (`open-precontracted-first-return`, variants `v5c`, `v5d`):**
   - **Two-stage hybrid constructor avoiding linked-list elimination over thin runs and rule-DAG materialisation:**
     - **Stage A:** Run `OpenCells` thick-strip (`w > L`, e.g. `L = 16` or `8`) endpoint elimination strictly on the complement `B = [0, n) \ A` (splitting at the `<= 4` boundary points `l3, r3, orig_ptr, orig_ptr + 1` so every row of `A` is retained as a thin/retained row). This contracts `n` rows (`104.4 MB`) down to `m_1` retained rows (`~13.5 M` rows, `~460 KiB` flat `edges`, `~3,500` thick strips fitting completely inside L2!).
     - **Stage B:** Compute the exact first-return map `a -> (next_anchor(a), word(a))` for every `a in A` (`2.83 M` anchors) by a **4-lane MLP forward walk on the contracted flat `edges[0..m_1]`** (and in `v5d`, test band-coherent run/prefix skipping and `L` tuning on train `wikidata[0..117]`), emitting `FlatSpanMap` directly with zero `NarrowNode` linked list, zero `short_rules`/`long_rules`, and zero DAG expansion.

## 2. Matched Controls, Corpus Split & Measurement Contract

- **Matched in-binary controls:**
  - `ctrl_open_fwd_4lane`: verbatim `OpenCells` forward 4-lane online decoder (paid break-even comparator).
  - `v2_back_trie_mlp4`: PR #2132 backward-trie online constructor.
  - `v4d_endpoint_direct7`: PR #2278 current world-record endpoint-induction online constructor.
- **Pinned corpus (`origin/bench-data` `a0692452`):**
  - `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 233 Open-admitted):
    - **Train / dev split:** `wikidata[0..117]` (`117` Open blocks) — used exclusively for Stage 1 variant iteration and finalist selection.
    - **Held-out split:** `wikidata[117..233]` (`116` Open blocks, `104,398,845` B) — touched ONLY once finalists are frozen in code.
- **Guard suite (identical to `#2132` and `#2278`):**
  - `guard_runs` (`8 x 200k` alternating long runs), `guard_random` (`8 x 100k` seeded PRNG, forced Open), `guard_text` (`8 x 40k` synthetic JSON-like BWT).
- **Timing & validity protocol:**
  - Single-thread pinned to CPU 0 (`taskset -c 0`).
  - Record **both** nanosecond thread CPU time (`/proc/thread-self/schedstat` field 0, `#![forbid(unsafe_code)]`) and monotonic wall time (`Instant::now()`) per repeat for every phase (`disc`, `tbl`, `prop`, `pad`, `C`, `E`, `C+E`), plus `tot_MB`, `pk_KiB` (length-based scratch), `cap_KiB` (allocated capacity), `visits`, `distinct_words`, `U_1/n`.
  - **Primary clock:** thread CPU time (immune to shared-VM wall preemption). A cell is `VALID` iff `ctrl_open_fwd_4lane` `C+E` thread-CPU `max/min <= 1.25` (wall-time `max/min` also archived verbatim). At most one retry per `VOID` cell; all `VOID` runs retained append-only.
  - **Confirmation matrix (Stage 2):** `{baseline x86-64, jcc32, native} x {WARM, EVICT64 (64 MiB flush)}`, `n = 7` rotating interleaved repeats (`1` unrecorded warmup pass per arm).
  - **Guard matrix (Stage 3):** `{baseline x86-64, jcc32, native} x {WARM}`, `n = 5` rotating interleaved repeats.

## 3. Frozen Pre-Data Decision Rules

- **Rule 0 (Exactness & Safety — hard gate):**
  - `#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --release` pass cleanly.
  - `0` mismatches on: `3/3` invalid-input rejections, `5,039/5,039` exhaustive permutations (`n = 1..=6`), `642/642` binary BWT strings (`n = 1..=6`), `15/15` synthetic/multicycle/spiral/edge-case blocks (including `rotation_one_anchor_1024`, `aw == bw` adjacent tail `yn0 == x`, boundary `orig_ptr`, and `> 65,535` wide-node block), `24/24` guard blocks, and `431/431` canonical `wikidata.bz2` blocks (`100%` per-anchor `(next_anchor, word_slice)` parity against `v4d_endpoint_direct7` and byte-identical `consume_flat_c32_1lane` replay vs `mibz2::bwt::walk`).
- **Rule A (New Online Constructor Record vs `v4d_endpoint_direct7`):**
  - **PASS** iff a frozen finalist achieves median thread-CPU `C <= 0.80x v4d_endpoint_direct7` (`>= 20%` speedup) AND zero repeat overlap on thread-CPU `C` (`max(finalist) < min(v4d)`) across all `VALID` held-out cells, with length-based peak scratch `pk_KiB <= 1.05x v4d`.
- **Rule B (Paid End-to-End Break-Even vs `ctrl_open_fwd_4lane`):**
  - **PASS** iff a frozen finalist achieves median thread-CPU `C+E <= 0.95x ctrl_open_fwd_4lane` AND zero repeat overlap on thread-CPU `C+E` across all `VALID` held-out cells.
- **Rule C (Guards):**
  - `guard_runs`: `8/8` declined (`0` Phase-2 work) and median thread-CPU `C+E <= 1.05x ctrl_open_fwd_4lane` across VALID builds.
  - `guard_random`: `8/8` declined (`0` Phase-2 work) and median thread-CPU `C+E <= 1.20x ctrl_open_fwd_4lane` across VALID builds.
  - `guard_text`: measured and recorded honestly (prior `U_1/n = 80.99%` guard failure preserved unless eliminated by a general guard).

## 4. Finite Effort & Compute Budget

- Maximum 4 algorithmic variants (`v5a`–`v5d`) in Stage 1 dev screen; at most 2 frozen finalists promoted to Stage 2 held-out confirmation.
- At most 1 retry per `VOID` confirmation cell.
- Complete within the bounded session window (target `<= 90 minutes` total, well before lease expiry and swarm custody deadline).
