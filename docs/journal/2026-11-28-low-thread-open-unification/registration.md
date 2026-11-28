# Frozen C6 Registration: `low-thread-open-unification` (`t = 1..3` `OpenCells` on `#1312`)

- **Claim:** `frontier/claims/low-thread-open-unification.toml`
- **Base control commit (`BASE`):** `701366e11f883cd650922d6727c3a254d9449f5f` (with `--features forward-anchor-lanes` until `#1324` promotes bounded 80 KiB four-lane emission to default; update `BASE` to the post-`#1324` master commit and drop `--features` before queueing on the i9)
- **Recipe:** `just submit bench-low-thread-open-i9` (`bench/low_thread_open_i9.py`, `.just/low-thread-open-i9.just`)
- **Host requirement:** physical `Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz`, 10 cores / 20 logical CPUs unrestricted, `cpu_quota = unlimited`, Rust `1.99.1`, baseline x86-64 codegen (`RUSTFLAGS` and `CARGO_PROFILE_RELEASE_*` unset).

## 1. What changes between `base` and `cand`

Only three decoder routing files change (`src/lib.rs`, `src/parallel.rs`, `src/read.rs`):

- `LAZY_FROM_THREADS: usize = 1` and `UNPINNED_LAZY_FROM: usize = 1` (preserving `SMT_CAP_MIN_CORES = 8` for `plan_with`), routing `t = 1, 2, 3` worker plans and the `4T` pinned trim onto `bwt::OpenCells`.
- `Seq<R>` (`BzReader::new`), `decode`, and `decode_blocks` use `Scratch<bwt::OpenCells>` instead of `Scratch<bwt::Cells>`.
- Zero new `unsafe` code; public `bwt::Cells` / `bwt::LazyCells` APIs remain semver-compatible.

## 2. Protocol

- **Rounds:** `12` alternating paired rounds (`--settle 2`, `--prespin-ms 100`, `--max-busy 1.5`, fresh processes per sample).
- **Corpora & thread counts (`21` cells):**
  - Primary: `wikidata` (`wikidata-x4`) × `1T, 2T, 3T` (`mibz2`); `text` × `1T, 2T, 3T` (`mibz2`).
  - Secondary guards: `random`, `records`, `runs`, `pattern`, `onebyte` × `1T, 2T, 3T` (`mibz2`).
- **Pre-run gates (VOID on failure):**
  - Clean source checkout with exact 3-file decoder diff (`src/lib.rs`, `src/parallel.rs`, `src/read.rs`).
  - Distinct SHA-256 between isolated `base` and `cand` `ab` binaries.
  - Non-empty disassembly identity check (`nm -p` / `nm -pC` + `objdump -d`, `instructions > 0` on every checked symbol): `cand` routes `mibz2::decode` through `OpenCells`, `base` through `Cells`.
  - Untimed `AB_SHA256=1` 100% C `libbzip2` parity on all `21` cells for both `base` and `cand`.
  - Dict-safe `check_no_quota` on `ab env --facts`.

## 3. Frozen Stop-Test Decision Rules

A registered physical i9-10900K run scores **PASS** iff ALL three criteria hold; otherwise **STOP** (and any non-registered / `--smoke` / quota-limited / identity-failed run scores **VOID**):

1. **Primary corpora (`wikidata` and `text` at `1T, 2T, 3T`):**
   - No primary cell is statistically slower than baseline (`lo95 <= 1.000`) AND every primary cell's paired wall ratio is `<= 1.005`.
   - Every `wikidata` cell (`1T, 2T, 3T`) achieves paired wall ratio `<= 1.000`, with at least one strictly faster (`hi95 < 1.000`).
2. **Secondary guard corpora (`random`, `records`, `runs`, `pattern`, `onebyte` at `1T, 2T, 3T`):**
   - No secondary cell is more than 2% slower: paired wall ratio `<= 1.020` on every secondary cell.
3. **Peak resident memory (`VmHWM`):**
   - Every `wikidata` cell (`1T, 2T, 3T`): median paired peak-RSS ratio `<= 0.900` (`>= 10%` RSS reduction from retiring `Cells`).
   - All other cells (`text` and 5 secondary corpora at `1T, 2T, 3T`): median paired peak-RSS ratio `<= 1.005`.

`--smoke` runs are diagnostic-only and ALWAYS score **VOID** (both at runtime and under `score`).
