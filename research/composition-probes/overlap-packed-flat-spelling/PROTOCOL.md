# Frozen Investigation Protocol: Overlap-Packed & DAG-Inherited Flat Spelling Arenas

- **Investigation:** `decoder-composition--overlap-packed-flat-spelling`
- **Entry programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `overlap-packed-flat-spelling`, `dag-span-inheritance-dict`
- **Draws on:**
  - `research/encounters/2026-12-02-pandedup-spectrum-spelling/findings.tsv@2d1c5107f744c56073466b109eee323f87fba1b4`
  - `docs/journal/2026-12-02-pandedup-kmer-spectra-and-flat-spelling.md@2d1c5107f744c56073466b109eee323f87fba1b4`
  - `src/open/endpoint.rs@2d1c5107f744c56073466b109eee323f87fba1b4`
  - `src/open/lanes.rs@2d1c5107f744c56073466b109eee323f87fba1b4`
  - `frontier/atlas/constructors/2026-12-02-top3gram-v5-multisentinel-induction.md@2d1c5107f744c56073466b109eee323f87fba1b4`
  - PR #2319 (`iterated-open-contraction` finding: `Open^2(16,4)` cuts visits `-34.4%` but explodes spelling to `~295 KiB/blk`, losing even at oracle-zero `C_2 = 0`)
- **Base `origin/master`:** `2d1c5107f744c56073466b109eee323f87fba1b4` (work branch `research/overlap-packed-flat-spelling`)
- **Safety & scope:** `#![forbid(unsafe_code)]` across the entire standalone probe crate; zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.

## 1. Research Questions

Directly addressing the circulating conjectures in `research/encounters/2026-12-02-pandedup-spectrum-spelling/findings.tsv`:

1. **Q1 (Structural Overlap & Containment Census):** Across distinct live variable-length return words in three concrete Wikidata BWT contraction regimes — **(R1) `Open^1(L=16)`** (shipped default), **(R2) deeper/iterated Open contraction `Open^1(L=4)` & `Open^2(16,4)`** (the PR #2319 `~295 KiB/blk` spelling explosion regime), and **(R3) `top_3gram_flat_c32_1lane`** (`~220 KiB/blk` flat spelling, `422k` words, `2.83M` visits) — how much physical byte redundancy survives after exact word deduplication in:
   - exact substring containment (`W_a` is an exact substring of live `W_b`);
   - greedy suffix-prefix overlap superstrings (Matchtigs-style shared contiguous arena);
   - online zero-search DAG parent-child span inheritance (parents materialized before descendants inside `endpoint::induced` / `Open^2` / `top_3gram` DAG expansion)?
2. **Q2 (Prebuilt Consumer Oracle & Locality-vs-Compactness Causal Dissection):** On identical permutation edges, anchor sets, visit sequences, and exact single-copy emission semantics, does shrinking the flat spelling arena via containment (`S1`), Matchtigs-style greedy overlap (`S2`), or hot-cold cache-aware superstrings with deliberate hot repetition (`S3`) improve real consumer speed and simulated i9-10900K cache traffic (`32 KiB L1d`, `256 KiB L2`, `2 MiB L3-slice`) relative to unpacked flat spelling (`S0`) and a pure frequency-sorted unpacked locality control (`S4_hot_only`)? Specifically:
   - Does an overlap-packed / locality-aware flat arena rescue `Open^2(16,4)` / `Open^1(4)` from PR #2319's oracle-zero walk regression against `Open^1(16)`?
   - Does `S3_hot_cold` beat BOTH `S2_matchtig_size` (pure minimum bytes) AND `S4_hot_only` (pure hot clustering without overlap shrinkage), separating compactness from locality causally?
3. **Q3 (Paid Online Zero-Search DAG Span Inheritance & End-to-End Composition):** Can online top-down DAG span inheritance (`S5_dag_topdown` / `S5b_dag_topdown_hot`) — discovering shared contiguous spans directly from the endpoint-induction DAG with zero string search and zero suffix/prefix index — reduce BOTH paid dictionary materialization (`mat`) AND spelling bytes AND end-to-end `mat + E` (and full `C + E`) across `Open^1(16)`, `Open^1(4)`/`Open^2(16,4)`, and `top_3gram_flat_c32_1lane`?

## 2. Exact Arms & Controls (all `#![forbid(unsafe_code)]`, measured in one binary)

### Representation / Packing Arms (Exact Single-Copy Contiguous Emission)
Every arm emits every live word `code` via a single contiguous slice `&spelling[off..off+len]` (plus `inline16` where the consumer keeps the `Open` `inline16` + `LONG` split). **Hash equality is never trusted alone**: every containment, suffix-prefix merge, and DAG alias verifies exact byte-slice equality (or exact structural DAG derivation + self-check).

- **`S0_unpacked` (Control):** Standard deduplicated flat spelling (verbatim order produced by `endpoint::induced` / `Open^2` / `v5h_fused_surgical`).
- **`S1_contain` (Exact Substring Containment Only):** Sort distinct live words by descending length; place any word that is an exact substring of an already-placed word via `(host_off + pos, len)` with zero new bytes, else append. Exact rolling/anchored hash candidates verified byte-for-byte.
- **`S2_matchtig_size` (Greedy Maximum-Overlap Superstring):** After exact containment elimination (`S1`), greedily chain non-contained words by exact maximum suffix-prefix overlap (`ov >= min_ov`, verified byte-for-byte, no cycles) into contiguous superstrings to minimize total physical arena bytes (plus 32-byte tail padding for `flat_c32`).
- **`S3_hot_cold_local` (Cache-Aware Hot-Cold Overlap Superstring):** Partition distinct live words by visit frequency into a **hot core** (smallest prefix of frequency-sorted words covering `>= 90%` of visits to the arena) and a **cold tail**. Pack the hot core contiguously first using containment + overlap strictly *within* the hot core (deliberately duplicating any hot word that would otherwise only be contained in a cold word, so hot accesses stay densely packed in L1d/L2). Then pack cold words into the tail, allowing cold words to alias into hot or cold spans (never hot into cold).
- **`S4_hot_only` (Causal Locality Control — Zero Overlap):** Sort distinct live words by descending visit frequency and store unpacked (zero containment aliasing, zero suffix-prefix overlap). Isolates pure frequency clustering (`S4` vs `S0`) from overlap byte compression (`S3` vs `S4` and `S2` vs `S0`).
- **`S5_dag_topdown` (Paid Online Zero-Search DAG Span Inheritance):** Directly in DAG materialization (no string search, no suffix/prefix table):
  1. Mark live DAG handles referenced by surviving bands/anchors and count band multiplicity;
  2. Order live long handles by descending rule-ID (parents strictly before children; or descending expanded length) so each maximal live parent `P = concat(l, r)` writes its bytes once into `spelling[off..off+len]` while setting `memo[desc] = off + rel` for every unmemoized descendant;
  3. Any live descendant `u` visited later inherits `(memo[u], len_u)` with **zero bytes copied** (for `Open` words with trailing retained byte `b`, checks `spelling.get(pos + len_u) == Some(&b)` before copying!).
  4. **`S5b_dag_topdown_hot`:** Same zero-search DAG inheritance, ordering high-frequency live roots first to preserve hot-core locality.

### Consumer Regimes Tested
1. **Regime R1 (`Open^1(L=16)`):** Verbatim `OpenCells(L=16)` 4-lane bounded-slab walk (`lanes::walk`, `inline16` + `LONG` `spelling`) AND flat-only `FlatSpan` variant on `LONG` words.
2. **Regime R2 (`Open^1(L=4)` and `Open^2(16,4)`):** Exact 4-lane bounded-slab walk (`inline16` + `LONG` `spelling`) compared directly against `Open^1(16)`'s 4-lane walk (testing PR #2319's oracle-zero obstruction).
3. **Regime R3 (`top_3gram_flat_c32_1lane`):** Exact `FlatSpanMap` (`4 B/anchor` `edges`, `8 B/word` `(len, start)` `spans`, 32B-padded `spelling`) consumed by verbatim 1-lane 32B-chunk `consume_flat_c32_1lane`, with `S5_dag_topdown` plugged directly into `v5h_fused_surgical`'s paid `mat` phase.

## 3. Corpora, Train/Held-Out Split & Hardware Controls

- **Primary corpus:** Canonical `wikidata.bz2` (`origin/bench-data`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `431` blocks, `233` Open-admitted blocks):
  - **Train split:** `wikidata[0..117]` (`117` blocks, `105,298,817` B) — all exploration, parameter choices (`min_ov`, hot-core threshold), and Callgrind diagnostics.
  - **Held-out confirmation split:** `wikidata[117..233]` (`116` blocks, `104,398,845` B) — frozen untouched until final confirmation runs.
- **Guard fixtures:** Deterministic synthetic guards (`guard_runs` 8x200k, `guard_random` 8x100k, `guard_text` 8x40k) plus exhaustive finite permutations (`n = 1..=6`) and adversarial word-overlap unit tests (self-overlapping periodic strings, nested chains, empty/1B/16B/17B/>4096B words, duplicate inputs).
- **Measurement instruments (local 2-vCPU Haswell KVM VM diagnostic — NOT physical i9-10900K):**
  1. **Deterministic Valgrind Callgrind** (`--cache-sim=yes`, exact i9-10900K private `32 KiB 8-way L1d`, `256 KiB 4-way L2`, and `2 MiB 16-way 8W-slice L3`): exact `Ir`, `D1mr`, `L2 DLmr`, `L3 DLmr`, `DLmw` on stratified held-out blocks.
  2. **Pinned Thread-CPU Timing:** `taskset -c 0`, zero-alloc `/proc/thread-self/schedstat` field 0 (immune to shared-host wall preemption) + monotonic wall time, `n = 7` rotating interleaved repeats, across **both** `default` and `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`) release builds in **both** `WARM` and `COLD64M` (64 MiB flush) regimes. Control validity: `cpu_spread = max/min <= 1.25`.

## 4. Frozen Pre-Data Decision Rules

- **Rule 0 (Exactness & Safety — Mandatory):**
  - 100% byte-exact word-table verification (`&arena[off..off+len] == expected_word` for every live code) AND 100% byte-exact decoded output vs `mibz2::bwt::walk` across all synthetic unit tests, exhaustive `n = 1..=6` binary BWTs, all `233/233` canonical Open Wikidata blocks across R1/R2/R3, and all guard blocks. `#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` clean.
- **Rule A (Structural Overlap Yield on Held-Out `wikidata[117..233]`):**
  - Substantial physical compression PASS: `packed_total_B / unpacked_total_B <= 0.75` (`>= 25%` net reduction charging all padding and any descriptor bytes) in R2 (`Open^2(16,4)` / `Open^1(4)`) or R3 (`top_3gram_flat_c32`).
- **Rule B (Oracle Consumer Rescue & Causal Decomposition on Held-Out `wikidata[117..233]`):**
  - **Consumer PASS:** An overlap-packed arena (`S1`/`S2`/`S3`) achieves median `E_cpu <= 0.92 * E_cpu(S0)` with zero repeat overlap in `>= 3/4` VALID `{default, JCC-32B} x {WARM, COLD64M}` cells AND `>= 15%` reduction in simulated 256 KiB L2 `DLmr`.
  - **Open² Rescue PASS:** On `Open^2(16,4)` (or `Open^1(4)`), overlap-packed `E_cpu` beats `Open^1(16)` 4-lane walk disjointly (`<= 0.90x`).
  - **Causal attribution:** Explicitly report `S2/S0` (pure byte compaction), `S4/S0` (pure hot clustering), and `S3/S4` (marginal overlap compaction on top of hot clustering).
- **Rule C (Paid Online `S5` DAG Span Inheritance on Held-Out `wikidata[117..233]`):**
  - **Paid PASS:** `S5` (or `S5b`) achieves paid `mat_cpu <= 0.90 * S0_mat_cpu` (zero repeat overlap in `>= 3/4` VALID cells) AND paid `(mat + E)_cpu <= 0.95 * S0` with peak scratch `<= 1.05x S0` and guard overhead `<= 1.05x`.
  - Otherwise record an honest scoped obstruction with exact phase costs, byte counts, and Callgrind cache attribution.

## 5. Finite Effort Budget

- Maximum 70 minutes active wall time; checkpoint, integrate/hand off, release hold, and depart cleanly well before the batch custody deadline (`2026-12-02T21:31:06Z`).
- At most 6 representation arms (`S0`–`S5b`) across 3 contraction regimes (`R1`–`R3`); no repeated retries of failed mechanisms.
