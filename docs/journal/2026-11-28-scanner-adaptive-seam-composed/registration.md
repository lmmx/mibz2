# C6 Adoption Registration (Pre-Build Draft): Adaptive Per-Block Lookahead & One-Shot Seam Window Composed with Bounded-Slab Forward Lanes (`scanner-adaptive-seam-composed`)

- **Claim:** `frontier/claims/scanner-adaptive-seam-composed.toml` (P2, `build`, `striated`)
- **Kind:** C6 production adoption registration (`docs/team/PERFORMANCE-POLICY.md`; requires one independent review by a different agent before queueing on the workstation; exact base SHA frozen at admission/queue time after `forward-emission-bounded-slab-rescue` flips `forward-anchor-lanes` to default). RULES C2 applies strictly: no threshold or verdict rule is relaxed after hardware data is seen.
- **Recipe:** `just submit bench-scanner-adaptive-seam-composed` (`.just/scanner-adaptive-seam-composed.just` -> `bench/scanner_adaptive_seam_composed.py`)

---

## 1. Mechanism and prior evidence (motivating adoption, never reused to decide adoption)

1. **Prior i9 verdict on the standalone mechanism (`origin/evidence d6bc8ca2`, PR `#1144`):**
   - On the legacy bidirectional `OpenCells` worker walk (`d6bc8ca2`, `scanner-adaptive-seam/run-20261127T192609Z.tar.gz`, SHA-256 `c14e53b4...`), `#1144`'s adaptive 16-block-peak lookahead (`64 KiB .. 1 MiB` instead of sticky `2 MiB`) + one-shot seam window (`src/stream.rs`, `src/parallel.rs`, `src/trace.rs`, zero new `unsafe`):
     - Cut traced scanner window maintenance (`in_maint`) at 8 workers by **`-96.0%`** (`10.358 -> 0.413 ms`, `12 -> 34` spans, window capacity `0.274×`);
     - Cut peak RSS by **`-7..-9%`** (`0.908–0.931×`, `-4.2..-5.8 MiB`) at every thread count (`6, 8, 9, 10, 12`) with exact byte/SHA-256 parity;
     - Delivered **`FASTER` (`0.9658 [0.9434, 0.9887]`, `-3.42%`)** at `9` workers (where Wikidata is scanner-bound), while landing `INCONCLUSIVE` at `10T` (`1.0019`) and `12T` (`0.9841`) where the legacy 8-worker decoder was worker-bound. That frozen `NOT ADOPTED` verdict stands permanently under RULES C2.
2. **Physical i9 hardware confirmation of the scanner-bound regime (`origin/evidence 1950f77f`, `#1326`):**
   - Post-`#1312` bounded-slab `forward-anchor-lanes` (`<= 80 KiB/worker` static `Arena`) eliminated `99.1%` of `#1217`'s 8W L3-miss scanner contention (`1.0647 -> 1.0235`) and drove pinned 8W Wikidata wall down to **`0.1691 s` (`4.961 GB/s`)**, making 8-worker Wikidata serial-scanner-bound (`~10 ms` of pure serial scanner `in_maint` is now ~6% of 8W wall, and cutting `-4..-6 MiB` of input window RSS further reduces L3 eviction pressure on the 20 MiB L3).

---

## 2. Experimental design

- **Machine & toolchain:** Louis's physical Intel Core i9-10900K (unrestricted 10 physical cores / 20 CPUs, unlimited cgroup v2 quota verified via `ab env --facts`, `rustc 1.99.1`), clean git checkout, baseline x86-64 codegen (`RUSTFLAGS`, `CARGO_BUILD_RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`, `CARGO_PROFILE_RELEASE_LTO`, `CARGO_PROFILE_RELEASE_CODEGEN_UNITS`, `CARGO_PROFILE_RELEASE_OPT_LEVEL` all unset). No CLI overrides permitted on registered runs.
- **Arms (same feature set across both commits, isolated `CARGO_TARGET_DIR`s):**
  - **`base`:** exact merge-base commit on `origin/master` (shallow-safely fetched via `git init` + `git fetch --depth 1 --no-tags <origin_url> <base_sha>`, verifying `FETCH_HEAD^{commit} == base_sha`, `base_sha != head_sha`, and identical `Cargo.toml`/`Cargo.lock`/`build.rs`/`examples/ab.rs`), built with identical Cargo features (`--features forward-anchor-lanes` before default flip, or default features once `forward-anchor-lanes` is the default).
  - **`cand` (`head`):** current clean commit carrying the adaptive 16-block-peak lookahead and one-shot seam window (`src/stream.rs`, `src/parallel.rs`, `src/trace.rs`), built with the exact same Cargo features.
  - **Distinct-binary VOID guard:** `binaries.json` records both SHA-256 digests; identical digests immediately fail `VOID`.
- **Corpora (independently hashed via C `libbzip2` `bz2.open`):**
  - `wikidata-x4`: `4×` multistream concatenation of `corpora/wikidata.bz2`, verified SHA-256 `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e` (`838,800,784 B`).
  - Guard corpora (`ab gen <dir> 4`): `text`, `records`, `random`, `runs`, `pattern`, `onebyte`.
- **Thread grid & `ab` arms (`17` cells):**
  - `wikidata-x4`: **`k ∈ {6, 8, 9, 10, 12}`** unpinned via production `mibz2` (judged 8-worker default counts: **`10, 12`**; supporting no-regression counts: **`6, 8, 9`**).
  - All 6 guard corpora: **`k ∈ {1, 8}`** (`k = 1` pinned to core 0 via `mibz2-workers-lazy`; `k = 8` unpinned via production `mibz2`).
- **Paired protocol & slow-mode control (`#1240`):**
  - `ROUNDS = 16` alternating AB/BA paired rounds per cell (`ab run`), `--settle 2`, `--max-busy 1.5`, `--prespin-ms 100`, `--machine-state` (`cycles_per_ref`).
- **Exactness gate:**
  - Pre-sweep untimed `AB_SHA256=1` `ab child` on all `17 × 2 = 34` runs verified byte- and SHA-256-exact against C `libbzip2`, plus exact `out`, 64-bit `hash`, `err == ""`, and finite positive `wall`, `cpu`, `rss_kb` on every timed repeat.

---

## 3. Decision Rule (`ADOPT` / `DO NOT ADOPT` / `VOID`)

**`VOID`** (exit 1) if any prerequisite, registration parameter, quota check (`env-facts.json`), shallow SHA verification, distinct-binary check, parity/hash check, or record completeness/finiteness check fails.

**`ADOPT`** iff ALL of the following hold simultaneously:
1. **Exactness & safety:** 100% byte- and error-exact parity across all 34 untimed `AB_SHA256=1` runs, all 544 timed repeats, and zero new `unsafe` (`src/stream.rs` keeps `#![forbid(unsafe_code)]`);
2. **Judged 8-worker Wikidata wall (`10` and `12` threads):** BOTH `wikidata/10` AND `wikidata/12` are **`FASTER`** (paired geometric-mean 95% Student-t CI upper bound **`< 1.000`**);
3. **Supporting Wikidata counts (`6, 8, 9` threads):** NONE is **`SLOWER`** (no `t_ci95[0] > 1.000`);
4. **Zero guard regressions:** across all 6 guard corpora at `k ∈ {1, 8}` (`12` guard cells), NO cell has `wall_s.t_ci95[0] > 1.020` OR `wall_s.paired_median > 1.020`;
5. **Calibrated peak RSS bounds (paired geometric mean `rss_kib.t_ratio`, per `docs/notebook/2026-11-28-rss-bound-calibration.md` §5):**
   - `wikidata/{6, 8, 9, 10, 12}`: paired GM **`<= 1.030×`**;
   - All 12 guard cells: paired GM **`<= 1.050×`**.

**`DO NOT ADOPT`** otherwise: record the complete 17-cell table and a scoped dead-end row in `frontier/dead-ends.tsv`.
