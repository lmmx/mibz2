# Pre-Data Registration: Move-Structure Band Squaring (`decoder-composition--move-band-squaring`)

- **Claim / Investigation:** `decoder-composition--move-band-squaring`
- **Mechanism:** `move-pointer-band-squaring`
- **Base commit:** `2f59b48b0020f68502809790d4c103fb0528069e` (`origin/master`)
- **Work branch / checkpoint:** `research/move-band-squaring`
- **Draws on (provenance):**
  - `frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md@2f59b48b`
  - `frontier/atlas/products/2026-12-01-labelled-band-composition.md@2f59b48b`
  - `frontier/atlas/products/2026-12-01-pla-band-navigation.md@2f59b48b`
  - `frontier/atlas/products/2026-11-30-return-band-balancing.md@2f59b48b`

## 1. Question

Can an exact, `#![forbid(unsafe_code)]`, run-space move-structure band-squaring decoder (`M_1 -> M_2 -> M_4 -> M_8 -> M_{16}`):
1. construct $M_1$ directly from `Runs` in $O(r)$ via 256 monotone bucket cursors (zero sorting, zero binary search, zero $4n$ row array),
2. square in move-pointer space ($M_k \to M_{2k}$) with linear-array $d$-balancing ($\text{splits} \le \lfloor (B_0 - 1)/(d - 1) \rfloor$, $\max \text{ff} \le 2d - 1$) and forward-order little-endian word packing `(word_i << 8k) | word_j` (eliminating byte reversal),
3. emit all $n$ output bytes in $K$ parallel lanes using $k$-window band-sentinel stitching (1 flag bit per band, $\le S \cdot k$ tagged bands, exact for all $n, k, \gcd(n, k)$, periodic and multicycle BWTs),

replacing `OpenCells`'s `Pass1` (`OutQ16`, 37.5% `Ir`), `endpoint::induced` (25.9% `Ir`), `Wire` (3.3% `Ir`), dictionary lookups, and `LONG` branches, and beat shipped `OpenCells` on paid `C + E` and memory on real Open Wikidata blocks?

## 2. Exact Contract & Safety Invariants

- **Safety:** `#![forbid(unsafe_code)]` across the entire probe crate; zero edits to `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json`.
- **Exact semantics:**
  - Given any finite BWT block $(L, \text{orig\_ptr})$ (or its `Runs` representation) with $n \ge 1$ and $0 \le \text{orig\_ptr} < n$, output must be 100% byte-identical to `mibz2::bwt::walk` / `mibz2::bwt::OpenCells` / `mibz2::bwt::Segmented`.
  - Must hold for arbitrary $n$ (including $n < k$, $n \not\equiv 0 \pmod k$, $\gcd(n, k) > 1$), single-cycle, periodic, fixed-point, and multicycle permutations (tracing only the cycle of `orig_ptr`, matching `mibz2::bwt::walk`).
  - Malformed inputs (`n == 0`, `orig_ptr >= n`, corrupt `Runs` length mismatch) must return explicit `Err(...)` without panicking.
- **Full paid cost accounting:**
  - **BWT stage (`Runs -> out`):** Charge all construction (`M_1` build from `Runs`, squaring `M_1 -> ... -> M_k`, any `d`-balancing, sentinel setup) as `C`, all emission (multi-lane walk + exact stitching/copying into contiguous `out: Vec<u8>`) as `E`, and `C + E` total, alongside persistent representation bytes and peak scratch bytes.
  - **Matched controls:** Run verbatim `mibz2::bwt::OpenCells` (`ctrl_mibz2_open`) and `mibz2::bwt::Segmented` (`ctrl_mibz2_segmented`) on the exact same pre-decoded `Runs` / `L` inputs in the same interleaved loop.
  - **Composed stage (`Runs -> Invert -> RLE1+CRC -> out`):** Compare full post-MTF block decode (exact RLE1-expanded bytes + exact CRC32 against `mibz2::decode_block`) for any surviving fast variant.

## 3. Workloads & Measurement Protocol

- **Corpora:**
  - **Primary Open workload:** Pinned `corpora/wikidata.bz2` (built from `origin/bench-data` `windows/wikidata-20261019`, SHA-256 verified against `bench/wikidata.json`), split into `wikidata_train` (first 117 Open blocks) for iterative variant development (`V1`–`V5`) and **`wikidata_heldout` (last 116 Open blocks, ~104.40 MB)** reserved strictly for Stage 2 confirmation.
  - **Dense non-Open corpora (guard / regime boundary):** `docs_md`, `src_rs`, `repo_json` (built with `bzip2 -9` from repository files; SHA-256 recorded in manifest).
  - **Synthetic guards:** `guard_runs` (long runs / RLE2-heavy), `guard_random` (incompressible high-entropy), `guard_periodic` (short period / multicycle stress), plus malformed-input tests.
- **Measurement environment:**
  - Single pinned core (`taskset -c 0`), thread CPU time via `/proc/thread-self/schedstat` (immune to shared-devbox preemption) AND wall time (`Instant::now()`).
  - Cache controls: both `WARM` and `COLD_64M` (64 MiB L3-flush buffer touched between every arm invocation).
  - Builds: baseline x86-64 (`--release`), JCC-32B aligned (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), and native (`-C target-cpu=native`).
  - Interleaved rounds: `n = 5` in Stage 1 dev screens (`wikidata_train`), `n = 7` in Stage 2 confirmation (`wikidata_heldout`), with control spread `max/min <= 1.25` required for `VALID` cells (any `> 1.25` cell retained honestly as `VOID`).
  - Deterministic instruction and cache telemetry: Valgrind Callgrind (`--cache-sim=yes --LL=2097152,16,64` modelling a 2 MiB per-worker L3 slice and 256 KiB L2) on a pinned subset of real Wikidata Open blocks for `Ir`, `D1mr`, `DLmr`.

## 4. Frozen Decision Rules

- **Rule 0 (Exactness & Safety — mandatory):** `#![forbid(unsafe_code)]`; `0` failures across: (a) exhaustive binary ($n = 1..9$) & ternary ($n = 1..6$) BWT + arbitrary-permutation unit tests covering Theorems 1–4, (b) `300` seeded periodic/multicycle/non-divisible-$n$ stress cases, (c) malformed-input rejection tests, and (d) `100%` byte-exact parity against `mibz2::bwt::walk` on all 233 Open Wikidata blocks, dense corpora, and synthetic guards.
- **Rule 1 (Move-Pointer Band-Native Falsifier — closes `transport-geometry` Question #2):** On `wikidata_heldout` (`116` Open blocks), the best move-pointer band-squaring variant achieves `E <= 190 ms` (`>= 5x` faster than `v5_band_native_k8`'s shift-directory `971.5–1,033.9 ms`) AND `C <= 180 ms` (`>= 10x` faster than `v5_band_native_k8`'s Weiner-tree `1,781.6–1,807.5 ms`) across all `VALID` cells.
- **Rule 2 (Paid Decoder Composition vs Shipped `OpenCells`):** On `wikidata_heldout` across the `4` confirmation cells (`base` / `native` or `JCC-32B` × `WARM` / `COLD_64M`, `VALID` spread `<= 1.25`):
  - Paid `C + E <= 0.90x ctrl_mibz2_open` with zero repeat overlap in `>= 3/4` `VALID` cells,
  - Peak scratch `<= 1.50x ctrl_mibz2_open`,
  - Dense/random guards bail in `O(1)` via `r/n` gate with `<= 1.02x` overhead.
- **Rule 3 (Mechanism Attribution & Composed Check):** Deterministic Callgrind `Ir`/`DLmr` breakdown separates algorithmic work from L2/L3 cache footprint against `ctrl_mibz2_open`. If any variant passes Rule 2 (or approaches `< 1.05x`), measure composed `Runs -> Invert -> RLE1+CRC` vs shipped `OpenCells + unrle_in_place + CRC32`.

## 5. Finite Effort Budget & Stop Condition

- **Budget:** At most 5 variant iterations (`V1`–`V5`) within one session (`<= 2` hours wall compute), all logged append-only in `research/composition-probes/move-band-squaring/`.
- **Stop:** Stop on Rule 2 PASS (ready for adoption/hardware-validation handoff) OR after exhausting `V1`–`V5` with a decisive scoped obstruction naming the exact measured cost locus (`C` vs `E` vs `d`-balancing vs L2/L3 footprint) and preserving all exact operations, theorems, and raw evidence.
