# Pre-Data Registration: `decoder-composition--wide-overlaid-pipelined-open`

- **Programme:** `decoder-composition` (non-exclusive entry point; `frontier/CAPABILITIES.md`)
- **Investigation:** `decoder-composition--wide-overlaid-pipelined-open`
- **Hold session:** `17a073ccb088` (atomic hold `hold/decoder-composition--wide-overlaid-pipelined-open`)
- **Mechanisms:** `wide-limit-stream-outq16`, `safe-edges-overlaid-soa-endpoint`, `pipelined-multilane-open-walk`
- **Draws on (pinned to `origin/master` `bedd226927d226f72a11e72ee682587fc01ef352`):**
  - `research/composition-probes/parallel-fused-open-pipeline` (#2316: chunk-streamed `Huffman -> L1d MTF -> OutQ16` + `SafeF4` parallel magic scan)
  - `docs/notebook/2026-12-02-explore-open-limit-landscape/README.md` (`LIMIT = 24..32` cuts `Induced` `-38.9% Ir` once `OutQ16` removes `w <= 16` `push_slow` cliff)
  - `docs/notebook/2026-12-02-explore-open-work-anatomy/README.md` (`E2` unpacked SoA endpoint links cut `Induced` `-18.5%..-20.3% Ir`; `Walk::run::<4>` is at a tight unpipelined 4-lane local optimum)
  - `docs/notebook/2026-12-02-explore-machine-capacity/README.md` (10 GB/s total work budget `18.75 Ir/B -> <= 10.3 Ir/B`)
- **Safety invariant:** `#![forbid(unsafe_code)]` across the entire standalone crate (`research/composition-probes/wide-overlaid-pipelined-open/src/lib.rs` and modules; only `main.rs` Linux `clock_gettime` timer if needed — or pure `std::time::Instant` + `/proc/thread-self/stat` / `getrusage` — actually `#![forbid(unsafe_code)]` in library code, zero root `src/` edits).

## 1. Research Question

`explore-machine-capacity` showed that hitting 10 GB/s on Wikidata x4 is a total-work problem (`18.75 Ir/B -> <= 10.3 Ir/B`), with `OpenCells` construction (`7.64 Ir/B`) and 4-lane walk (`3.68 Ir/B`) accounting for ~60% of all instructions. PR #2316 (`parallel-fused-open-pipeline`) cut 1T CPU by `-9%..-19%` by fusing `Huffman -> L1d MTF -> OutQ16` directly, but kept:
1. `LIMIT = 16` (`OutQ16` hardcoded to `w <= 16`, hitting `push_slow` above 16);
2. Packed `Narrow` bitfield endpoint links (`src/open/endpoint.rs`) plus dead `&mut Counts` updates;
3. Unpipelined 4-lane `Walk::run::<4>` (`SLAB = 4 KiB`, 4 concurrent `edges[j]` loads serialized against word emission).

We test whether **co-designing three coupled cross-stage mechanisms** in safe Rust (`#![forbid(unsafe_code)]`):

1. **M1 (`wide-limit-stream-outq16`)**: Generalize chunk-streamed `Huffman -> L1d MTF -> OutQ16` to a 32-rank guarded chunk (`STRIDE = 1024`, `C = 992`, `GUARD = 32`) with a branchless `push_wide` fast path for `w <= 32` (and `Cap::dense` recalibrated so dense Open blocks at `LIMIT = 24..32` are never falsely ejected to `Segmented`), removing the `+161M Ir` `push_slow` cliff discovered in `explore-open-limit-landscape`.
2. **M2 (`safe-edges-overlaid-soa-endpoint`)**: Zero-RSS safe-Rust unpacked SoA endpoint induction (`prev_l`, `next_l`, `prev_r`, `next_r`, `width`, `word`, `bottom` carved as disjoint `&mut [u32]` slices inside the already-allocated `edges` buffer, `0 B` extra peak worker heap, plus compiled-out dead stats). Jointly with `LIMIT = 24..32`, this targets a ~50% cut in `Induced` work (`-38.9%` from `LIMIT = 32` composed with `-19%` from unpacked links).
3. **M3 (`pipelined-multilane-open-walk`)**: Co-design the bounded-slab forward walk (`<= 80 KiB/worker` total arena) with higher `LIMIT`'s `+L2`-miss shift by comparing four exact walk engines:
   - `W4` (shipped unpipelined 4-lane, `SLAB = 4 KiB`, `16 KiB` active slabs, `16` anchors);
   - `WP4` (1-step software-pipelined 4-lane: pre-issues next-step `edges[j_next[0..4]]` loads before emitting current-step words, overlapping L2/L3 load latency with word copies at identical `16 KiB` slabs / `<= 80 KiB` arena);
   - `W6` (6-lane bounded-slab walk, `SLAB = 2 KiB`, `12 KiB` active slabs, `24` anchors, `<= 60 KiB` arena);
   - `W8` (8-lane bounded-slab walk, `SLAB = 2 KiB`, `16 KiB` active slabs, `32` anchors, `<= 80 KiB` arena).

## 2. Controls and Arms

All arms decode the exact same bzip2 bytes end-to-end (including Huffman, MTF, BWT inverse, RLE1, and CRC32 verification):

- **`C0_ship`**: shipped `mibz2::decode` / `BzReader::parallel(2)` (production reference).
- **`C1_fused_L16_W4`**: matched `#2316`-equivalent fused `Huffman -> L1d MTF -> OutQ16` (`LIMIT = 16`, shipped packed `Narrow` endpoint, shipped unpipelined `W4`).
- **Factorial ablation arms (Stage 1 & Stage 2):**
  - `A_L16_E2_W4`: M2 alone (`E2` overlaid SoA endpoint at `LIMIT = 16`, `W4`)
  - `A_L24_E2_W4`: M1 (`LIMIT = 24`) + M2 (`E2`) + `W4`
  - `A_L32_E2_W4`: M1 (`LIMIT = 32`) + M2 (`E2`) + `W4`
  - `A_L16_E2_WP4`: M2 + `WP4` (pipelined 4-lane) at `LIMIT = 16`
  - `A_L24_E2_WP4`: M1 (`LIMIT = 24`) + M2 + `WP4`
  - `A_L32_E2_WP4`: M1 (`LIMIT = 32`) + M2 + `WP4`
  - `A_L24_E2_W6`: M1 (`LIMIT = 24`) + M2 + `W6` (6-lane `2 KiB` slab)
  - `A_L32_E2_W6`: M1 (`LIMIT = 32`) + M2 + `W6`
  - `A_L24_E2_W8`: M1 (`LIMIT = 24`) + M2 + `W8` (8-lane `2 KiB` slab)
  - `A_L32_E2_W8`: M1 (`LIMIT = 32`) + M2 + `W8`
  - Plus any justified V2 rescue variant (appended without overwriting V1) diagnosed from Stage 1 Callgrind/disassembly.

## 3. Corpora and Hardware Scope

- **Hardware (local diagnostic only, NOT physical i9-10900K):** 2-vCPU `Intel(R) Xeon(R) CPU @ 2.30GHz` (AVX2, BMI1, BMI2, POPCNT), `rustc 1.100.0`, Valgrind Callgrind.
- **Pinned deterministic corpora (generated in-crate with SHA-256 recorded in `data/MANIFEST.sha256`):**
  - **Primary Open-regime panel (4 corpora):**
    1. `keyed_r08` (`fused-scan-mtf`, 14 full Open blocks, `r/n ~ 0.08`)
    2. `keyed_r13` (`fused-scan-mtf`, 14 full Open blocks, `r/n ~ 0.13`)
    3. `open_low_rn` (Wikidata-like structured records, 12 full Open blocks, `r/n ~ 0.08`)
    4. `open_mid_rn` (Wikidata-like denser records, 12 full Open blocks, `r/n ~ 0.16–0.17`)
  - **Guard panel (7 corpora):** `text`, `runs`, `records`, `random`, `pattern`, `onebyte`, `open_low_rn_runts` (12 full Open blocks interleaved with 12 `< 1 KiB` runts).

## 4. Frozen Decision Rules

- **Rule 0 (Exactness, Safety & Memory — Hard Gate):**
  - `#![forbid(unsafe_code)]` on all decoder/kernel modules; `cargo clippy --release --all-targets -- -D warnings` and `cargo test --release` clean (`0` failures).
  - `100%` byte-exact and CRC32-exact against `mibz2::decode` across all 11 corpora × all arms, plus small blocks (`1..4096`), multi-stream 4x, false magic (`>= 8`), chimeric Open->text/random blocks, multicycle/wide fallback blocks, and 13/13 malformed `ErrorKind` parity tests.
  - Peak per-worker `Kernel` heap bytes `<= 1.05x` `C1_fused_L16_W4`, lane arena strictly `<= 80 KiB/worker`, and `E2` overlay adds `0 B` extra allocation beyond `edges`.
- **Rule 1 (Deterministic Instruction & Cache Work — Callgrind):**
  - Measured via `valgrind --tool=callgrind --cache-sim=yes` at exact i9 L1d/L2 (`32 KiB 8-way`, `256 KiB 4-way`) and 8W per-worker L3 slice (`2 MiB 16-way`).
  - Pass if best composed candidate cuts total end-to-end `Ir/B` by `>= 5.0%` vs `C1_fused_L16_W4` (and `>= 15.0%` vs `C0_ship`) across primary Open corpora while keeping `2 MiB` L3 `DLmr <= 1.05x` `C1`.
- **Rule 2 (Paid 1T Steal-Free CPU Confirmation):**
  - Both `default` (`-C opt-level=3 -C codegen-units=1 -C target-cpu=native`) and `JCC-32B` (`+ -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`) binaries, both `WARM` and `COLD64M` (64 MiB L3-evict buffer), `n = 11` rotated interleaved repeats (`warmup = 2`), steal-free `CLOCK_THREAD_CPUTIME_ID`.
  - Cell validity: `IQR / median <= 0.08` for both candidate and control (`VALID`; else `VOID`, retained raw).
  - Pass if best composed candidate achieves paired median ratio `<= 0.95` with bootstrap 95% CI upper `< 1.00` vs `C1_fused_L16_W4` on `>= 3/4` primary Open corpora in BOTH `default` and `JCC-32B` (`WARM` and `COLD64M`), AND `<= 0.85` vs `C0_ship`.
- **Rule 3 (Paid 2T Parallel & Guards):**
  - On `t = 2` (`SafeF4` parallel magic scan + `AtomicUsize` work stealing), best composed candidate beats `BzReader::parallel(2)` (`<= 0.70`) and matches or beats `C1_fused_L16_W4(2T)` (`<= 1.00`).
  - On non-Open guards (`runs`, `records`, `random`, `pattern`, `onebyte`, `open_low_rn_runts`), zero regression `> 1.03x` vs `C1_fused_L16_W4` (and `text` retains its documented standalone crate-private `runs::fill` boundary scope).

## 5. Finite Effort and Compute Budget

- Maximum wall budget: 120 minutes; maximum compute: 60 minutes.
- Maximum iterations: V1 (baseline + full M1/M2/M3 factorial + Callgrind anatomy) → V2 (at most 2 targeted rescues if Callgrind/disassembly reveals a fixable bottleneck, e.g. spill/unroll cliff or `E2` cache layout) → V3 (frozen confirmation on `default` + `JCC-32B`, `WARM` + `COLD64M`, `t = 1, 2`).
- Stop early on a decisive scoped obstruction (e.g. if `WP4`/`W6`/`W8` all spill registers and lose to `W4`, or if `E2` overlay + `LIMIT = 24..32` fails to beat `C1` on both `Ir` and paired CPU), recording exact raw data and the obstruction honestly.
