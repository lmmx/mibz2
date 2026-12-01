# Frozen C6 Registration: `low-thread-open-unification` (`t = 1..3` `OpenCells` on default four-lane emission)

- **Claim:** `frontier/claims/low-thread-open-unification.toml`
- **Status:** Re-frozen 30 November 2026 post-`#1775` under C6 (requires one independent review by a different agent before queueing on the i9; supersedes the 28 November draft `stop_test` and initial registration §3 per `frontier/deltas/2026-11-30-low-thread-open-unification-narrow.md`).
- **Base control commit (`BASE`):** `cc2dfab6bcea4dea8fcfea4856980b979f5ba907` (post-release `master`, 1 December 2026; both arms identify as `v0.5.23`, including the merged construction-oracle replay correction). Bounded four-lane emission remains the unconditional default; **no `--features`**. The candidate changes the three routing files below plus test/trace-only allocation reporting in `src/open.rs`. No registered hardware data has been collected for this pin.
- **Recipe:** `just submit bench-low-thread-open-i9` (`bench/low_thread_open_i9.py`, `.just/low-thread-open-i9.just`)
- **Host requirement:** physical `Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz`, 10 cores / 20 logical CPUs unrestricted, `cpu_quota = unlimited`, Rust `1.99.1`, baseline x86-64 codegen (`RUSTFLAGS` and `CARGO_PROFILE_RELEASE_*` unset).

## 1. What changes between `base` and `cand`

The production routing changes are confined to three files (`src/lib.rs`, `src/parallel.rs`, `src/read.rs`):

- `LAZY_FROM_THREADS: usize = 1` and `UNPINNED_LAZY_FROM: usize = 1` (preserving `SMT_CAP_MIN_CORES = 8` for `plan_with`), routing `t = 1, 2, 3` worker plans and the `4T` pinned trim onto `bwt::OpenCells` (alongside `#1783`'s existing lazy pinned `7T -> 6` and `9T -> 7` trims).
- `Seq<R>` (`BzReader::new`, including `#1398`'s `read_to_end`/`read_to_string` path), `decode`, and `decode_blocks` use `Scratch<bwt::OpenCells>` instead of `Scratch<bwt::Cells>`.
- `src/open.rs` additionally exposes the existing Segmented fallback buffers and records whether an open run used its own kernel, under `cfg(test/trace)` only. This prevents the occupancy ledger from charging open blocks for a fallback table. The registered default-feature builds do not contain the new state or reporting; the general inventory of OpenCells internal buffers is outside this repair.
- Zero new `unsafe` code; public `bwt::Cells` / `bwt::LazyCells` APIs remain semver-compatible for `0.5.x`.

## 2. Protocol

- **Rounds:** `12` alternating paired rounds (`--settle 2`, `--prespin-ms 100`, `--max-busy 1.5`, fresh processes per sample).
- **Build:** default Cargo features (`""`, no `--features`), `--release --locked`, isolated `CARGO_TARGET_DIR` per arm.
- **Corpora & thread counts (`21` cells):**
  - Primary: `wikidata` (`wikidata-x4`) × `1T, 2T, 3T` (`mibz2`); `text` × `1T, 2T, 3T` (`mibz2`).
  - Secondary guards: `random`, `records`, `runs`, `pattern`, `onebyte` × `1T, 2T, 3T` (`mibz2`).
- **Pre-run gates (VOID on failure):**
  - Clean source checkout with exactly the four listed decoder files changed (`src/lib.rs`, `src/parallel.rs`, `src/read.rs`, and the test/trace-only reporting in `src/open.rs`) against `BASE`. The added reporting must remain absent from default-feature builds; the routing comparison and all decision thresholds stay unchanged.
  - Default features only (`features == ""`).
  - Source-built binaries only (`--base-ab`/`--cand-ab`/`--windows-exe` are diagnostic-only and VOID for registered runs, enforced in both `run` and `score`); distinct SHA-256 between isolated `base` and `cand` `ab` binaries.
  - Non-empty disassembly identity check (`nm -p` / `nm -pC` + `objdump -d`, `instructions > 0` on `<mibz2::open::lanes::Walk>::run::<4>` in both `base` and `cand`).
  - Untimed `AB_SHA256=1` 100% C `libbzip2` parity on all `21` cells for both `base` and `cand` (`42` records in `parity.jsonl`, re-verified against `refs.json` `out`/`sha256`/`hash` by `score`), plus required 64-bit output `hash` match on every timed sample in `runs.jsonl`.
  - Dict-safe `check_no_quota` on `ab env --facts`.

## 3. Frozen Stop-Test Decision Rules (Re-Frozen 30 November 2026)

Grounded in `docs/team/PERFORMANCE-POLICY.md` §2 and the per-binary code-layout floor documented in `docs/notebook/2026-11-30-synthesis-forty-third-pass/` (where the earlier 1.005/1.020 point bars sat inside ~2% per-binary layout noise). A registered physical i9-10900K run scores **PASS** iff ALL five criteria hold; otherwise **STOP** with a scoped `frontier/dead-ends.tsv` row (and any non-registered / `--smoke` / non-default-features / quota-limited / identity-failed run scores **VOID**):

1. **Primary gain (`wikidata` at `1T, 2T, 3T`):**
   - `wikidata` paired wall time is faster beyond noise (`hi95 < 1.000`) at one or more of `1T, 2T, 3T`.
2. **No primary loss (`wikidata` and `text` at `1T, 2T, 3T`):**
   - No `wikidata` or `text` cell is slower beyond noise (`lo95 > 1.000`), with no per-cell primary point bar.
3. **Bounded secondary guard losses (`random`, `records`, `runs`, `pattern`, `onebyte` at `1T, 2T, 3T`):**
   - No secondary cell has paired wall ratio `> 1.050` (`PERFORMANCE-POLICY.md` §2 rule 3); every secondary cell with paired wall ratio `> 1.000` is listed in `summary.json` and `summary.txt`.
   - A secondary point landing in `(1.050, 1.100]` fails the automated single-run gate (`STOP`, flagged for layout-check eligibility) and counts against the mechanism only if a same-binary arm (route chosen at run time, both routes in one binary) reproduces it; otherwise it is recorded as layout. A secondary point `> 1.100` is a hard `STOP`.
4. **Peak resident memory (`VmHWM`):**
   - Every `wikidata` cell (`1T, 2T, 3T`): median paired peak-RSS ratio `<= 0.900` (`>= 10%` RSS reduction from retiring `Cells`).
   - All other cells (`text` and the 5 secondary corpora at `1T, 2T, 3T`): median paired peak-RSS ratio `<= 1.100` (`PERFORMANCE-POLICY.md` §2 rule 4); every non-wikidata cell `> 1.020` is listed in `summary.json` and `summary.txt`.
5. **Correctness & parity:**
   - Byte- and error-identical on `cargo test`, `fuzz-smoke`, and untimed `AB_SHA256=1` SHA-256 parity against C `libbzip2` on all 7 corpora (plus 64-bit output hash match on every timed sample).

`--smoke` runs are diagnostic-only and ALWAYS score **VOID** (both at runtime and under `score`).

## 4. Decision and Sequencing

- **Decision settled:** PASS authorizes merging `t = 1..3` `OpenCells` unification into `master` (making `src/cells*.rs` unreachable from all default paths) once `v0.5.23` publishes; STOP records a scoped dead-end row (unless a `(1.050, 1.100]` secondary guard triggers the single same-binary layout verification); VOID triggers mechanical repair before any re-run.
- **Sequencing (1 December 2026):** `v0.5.23` is published and `construction-oracle-lanes-replay` merged at the control pin above, with its reservation released. The repaired occupancy reporting and the expanded four-file source gate need exact-head review and green candidate CI before queueing. The earlier C6 threshold and parity/source-build/disassembly review remains applicable to the unchanged bytes. Queue the reviewed physical i9 recipe under standing authority, read the returned bundle, and require the registered PASS before adoption.
