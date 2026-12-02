# Pre-Data Registration: Overlap-Packed Flat Spelling Arenas (`overlap-packed-spelling`)

- **Investigation:** `decoder-composition--overlap-packed-spelling`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanism:** `dag-subspan-and-superstring-spelling-arena`
- **Branch / Checkpoint:** `research/overlap-packed-spelling`
- **Base commit:** `458294d5dd2712301973ccf472074c7c0b28c544` (`origin/master`)
- **Draws on (provenance):**
  - `research/encounters/2026-12-02-pandedup-spectrum-spelling/findings.tsv`
  - `docs/journal/2026-12-02-pandedup-kmer-spectra-and-flat-spelling.md`
  - `src/open/endpoint.rs`
  - `src/open/lanes.rs`
- **Date frozen:** 2026-12-02 (before any implementation timing or census data)

---

## 1. Research Question

The 2 December 2026 Pandedup / Matchtigs encounter poses four coupled questions about return-word flat spelling arenas in `mibz2`'s Open-regime BWT inversion, directly motivated by `#2319`'s iterated `Open^2(16, 4)` obstruction (`-34.4%` navigation visits, yet oracle-zero 4-lane walk failed to beat `Open^1(16)` because spelling expanded to `~295 KiB/blk`, exceeding Comet Lake's `256 KiB` private L2, while shifting visits from `INLINE = 16` into `LONG`):

1. **Exact Overlap, Containment & Locality Census (Stage 1):** Across canonical `wikidata.bz2` Open blocks (`train[0..117]`, `heldout[117..233]`) and guard corpora (`text`, `runs`, `records`, `random`, `pattern`, `onebyte`), how much exact redundancy exists among distinct live return words in both `Open^1(16)` and `Open^2(16, 4)` (and `Open^2(16, 8)`)? Decompose payload reduction strictly into:
   - exact **endpoint-DAG parent-to-child subspan containment** (zero string search, $O(|\text{DAG}|)$ online),
   - exact **arbitrary substring containment** across distinct live words,
   - exact **greedy longest suffix-prefix overlap** (Matchtig-style flat superstring), and
   - **weighted visit skew** (fraction of `LONG` visits and bytes served by the top $K$ hot words).
2. **Prebuilt Flat-Arena Oracle Consumer Dissection (Stage 2):** Inside an exact `#![forbid(unsafe_code)]` 4-lane bounded-slab consumer (`<= 80 KiB` arena, matching `src/open/lanes.rs` semantics), compare six flat-arena representations that all preserve single-copy contiguous emission (no recursive SLP/DFS):
   - `C0_flat`: shipped independent flat `spelling` (`src/open/endpoint.rs` order) + `inline16`.
   - `A1_freq`: exact same uncompressed bytes as `C0_flat`, sorted by descending visit count (isolates cache locality without size reduction).
   - `P1_dag`: zero-search online endpoint-DAG subspan sharing (`DagSubspan`: right-spine `(R, b)` suffix sharing, left-child `(L, first(R))` prefix sharing, and `Open^2 -> Open^1` constituent subspan sharing).
   - `P2_super`: exact substring deduplication + greedy maximum exact suffix-prefix superstring packing (`MatchtigSuperstring`: minimizes flat arena bytes).
   - `P3_hottier`: cache-aware hybrid placing the hot `LONG` words covering the top `H = 85%` of `LONG` visits in a tightly packed L1d/L2-hot prefix (allowing deliberate hot-span repetition inside cold superstrings), with the cold tail overlap-packed behind it.
   - `P4_unified`: branch-free unified flat-arena 4-lane walk (all words—including `<= 16 B`—addressed as `(off, len)` in a padded overlap-packed flat arena, eliminating the `INLINE = 16` vs `LONG` split).
   Measure deterministic Valgrind Callgrind (`I1=32K, D1=32K, LL=256K` Comet Lake private L2 geometry AND `LL=2M` 8W-slice L3 geometry: `Ir`, `D1mr`, `DLmr`) and paired steal-free CPU time (`default` and `JCC-32B`, `WARM` and `COLD64M`).
3. **Paid Online Composition (Stage 3):** Implement and price **online `DagSubspan` (`P1_dag`)** inside endpoint materialisation (charging 100% of DAG liveness marking, top-down/root allocation, subspan assignment, descriptor mapping, and peak scratch) against `C0_flat` on `Open^1(16)` and `Open^2(16, 4)` + guards. If Stage 2 establishes `>= 5%` oracle consumer speedup for `P2_super` or `P3_hottier`, also implement and price a bounded online $k$-mer-anchored overlap packer (`P2_online` / `P3_online`) charging all construction, verification, and peak scratch.

---

## 2. Exactness & Safety Contract (Rule 0)

- `#![forbid(unsafe_code)]` across the entire standalone crate `research/composition-probes/overlap-packed-spelling/`.
- `cargo clippy --release --all-targets -- -D warnings` and `cargo fmt --check` clean.
- Zero root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json` edits.
- Exact byte-for-byte and CRC-32/BZIP2 equivalence against `mibz2::decode` (and reference plain emitter) across:
  1. Exhaustive and synthetic unit tests: empty/1B/15B/16B/17B/32B words, identical words, exact prefix/suffix/interior containment, multi-word overlap chains, self-overlapping periodic words, spirals, and malformed `orig_ptr` / corrupted CRC error parity (`ErrorKind` exact).
  2. All 233 Open blocks of canonical `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), split strictly into `train = Open[0..117]` and `heldout = Open[117..233]`.
  3. Guard corpora (`text`, `runs`, `records`, `random`, `pattern`, `onebyte`) from `ab gen`.

---

## 3. Frozen Decision Rules

All tuning and diagnostic development uses `train[0..117]`. Confirmation decisions are evaluated strictly on `heldout[117..233]` and guards.

- **Rule 0 (Exactness & Safety):** PASS iff `0` byte/CRC/error mismatches across all unit, Wikidata, and guard checks, `#![forbid(unsafe_code)]`, clippy clean.
- **Rule 1 (Compactness & 256 KiB L2 Geometry on `heldout[117..233]`):**
  - PASS iff `P2_super` reduces `Open^2(16, 4)` mean `spelling` bytes by `>= 25%` AND reduces median per-block `spelling + inline16` below `256 KiB`.
  - Always report the exact decomposition: `C0_flat -> P1_dag -> SubstrDedup -> P2_super` and `P3_hottier` across `Open^1(16)`, `Open^2(16, 8)`, and `Open^2(16, 4)`.
- **Rule 2 (Oracle Consumer Rescue on `heldout[117..233]`):**
  - Evaluated via deterministic Callgrind (`L2 = 256 KiB` and `L3 = 2 MiB`) and `n = 9` paired alternating rounds (`CLOCK_THREAD_CPUTIME_ID`, steal-free validity check `IQR/median <= 0.10`) on both `default` and `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), `WARM` and `COLD64M`.
  - **Open^2 Oracle Rescue PASS** iff at least one packed `Open^2(16, 4)` arm (`P1`/`P2`/`P3`/`P4`) beats `Open^1(16) C0_flat` at `<= 0.90x` in both `default` and `JCC-32B` `COLD64M` (with non-overlapping 95% bootstrap/paired CI below `0.95`), OR beats `Open^2(16, 4) C0_flat` at `<= 0.95x` with `L2 DLmr <= 0.85x`.
  - **Open^1 Oracle Gain PASS** iff at least one packed `Open^1(16)` arm beats `Open^1(16) C0_flat` at `<= 0.95x` in `COLD64M` across both builds (or cuts `L2 DLmr` by `>= 15%`).
- **Rule 3 (Paid Online Composition on `heldout[117..233]` + guards):**
  - **Paid Open^1 PASS** iff online `P1_dag` (or online overlap packer) achieves paid `C+E <= 0.98x` vs `Open^1(16) C0_flat` in both `default` and `JCC-32B` `COLD64M`, `spelling <= 0.95x`, `peak_scratch <= 1.01x`, and `<= 1.03x` on all guard corpora.
  - Otherwise record a **SCOPED OBSTRUCTION** attributing the exact physical cause (overlap ceiling, locality vs compactness trade-off, `INLINE/LONG` branch saturation, or online construction cost) and preserving all exact operations, census tables, and raw measurements.

---

## 4. Finite Budget & Scope

- **Wall-clock budget:** 75 minutes elapsed (depart cleanly ahead of custody deadline).
- **Compute budget:** `<= 25` CPU minutes across builds, Callgrind runs, and paired benchmarks.
- **No external spend / no workstation queue / no root production edits.**
- **Deliverables:** standalone crate under `research/composition-probes/overlap-packed-spelling/`, `REPORT.md`, `findings.tsv`, archived raw TSVs + `data/MANIFEST.sha256`, and one delta in `frontier/deltas/`.
