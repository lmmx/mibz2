# Zero-OutQ / `U3_full` Transfer Audit & Protocol (`zero-outq-transfer`)

- **Claim:** `frontier/claims/zero-outq-transfer.toml` (research only; no production `src/` merge under this claim)
- **Base pin (`origin/master`, shipped v0.5.33):** `f2e6f4da4d3b0847926e49fbe23c4c6d224d1849` (`src/` identical to tag `v0.5.33` `3271d52f660922c0d5d08856b407fa67e069f665`)
- **Precursor evidence audited:** `#3485` (`research/composition-probes/zero-outq-band-direct-osf/REPORT.md` & `transfer/README.md`), `#3501` (`docs/journal/2026-12-17-packed-quantum-uninit-spell-readback.md`), `#3612` (shipped v0.5.33 `Program` deferred interval tour), dead-ends rows 177 (`#3630`, `deferred-tour-writer-cost`), 181 (`#3678`, `fill-free-construction`), and 185 (`#3696`, `instruction-count-ideation` round 3).

---

## 1. Pre-Measurement Supersession Audit vs Shipped v0.5.33

On shipped v0.5.33 (`decode_parallel` direct contiguous route, `src/placed/contiguous.rs` -> `src/open.rs::try_program` -> `src/open/out_tail_tour/program.rs`), **932/932** Open blocks on Wikidata x4 (`838,765,216 / 838,800,784 B` = `99.9958%`) execute `Program::capture` + `Program::finish` (`Program::emit` -> `Program::spell`) directly into the final contiguous destination slice.

Every constituent of `#3485` (`U3_full`: `M2b + M3b + M3e`, plus `transfer/`: `early`, `late`, `legacy`) is accounted for against shipped v0.5.33:

| `#3485` Constituent | Original Mechanism | Status on Shipped v0.5.33 `decode_parallel` | Disposition |
|---|---|---|---|
| `M1`/`M1d`/`M1c`, `M3a`/`M3f` | Direct band wiring; multi-lane spelling | Scoped STOP in `#3485` (`1.18x` CPU; `+30M Ir`) | Closed |
| `transfer/` `late` | Checked `u16` page chains + dictionary across pool, spelled directly into `dst` | **Shipped in v0.5.33 (`#3612`, `Program`)** (`src/open/out_tail_tour/program.rs`) | Shipped |
| `transfer/` `early` | Edited links + dictionary across pool | Dominated by `late` in `transfer/` (`1.13x` vs `1.10x`, 485 vs 297 MB payload) and superseded by `Program` | Superseded |
| `M2b` — zero-zero-fill `construct_capped` (`out.resize(n + 16, 0)`) | `MaybeUninit<u8>` output lifetime eliminating per-block 900 KiB `memset` | **Retired on i9 by `#3501`** (`u_only` API `1.0061 [0.9938, 1.0185]`, CPU `1.0063`, 16 pairs, 10T Wikidata x4) AND **killed on v0.5.33 by `#3678` (dead-ends row 181)**: `s.rle` persists per worker and never shrinks on runts (`n >= 65_536` guard on `try_program`), so fill is `0.40%` of `decode_parallel` Ir (`0.088 B/B`) and the unsound `reserve + set_len` upper bound measured `0.9946` default / `1.0175` 32B | Retired / Superseded |
| `M2b` — `FlatUninitElim::eliminate` bounds-check removal | `-5.16M Ir` (`-14.4%`) in `#3485` | **Killed on v0.5.33 by `#3696` (dead-ends row 185)**: `-35.6%` unchecked elimination Ir yielded `0.999` default / `0.994` 32B wall (bound by dependent link chain) | Retired |
| `M2b` — `TourUninit` (`try_walk_uninit`) | Uninit `out` in Phase 1/2 walk | **Bypassed on v0.5.33 `decode_parallel`**: 932/932 Open blocks use `Program::record` -> `Program::spell`; `buf.pre` (~278 KiB/Buffer) never shrinks once grown | Superseded |
| `M3b` — Short-word hash dedup (`sd`, 2048-entry table in `seal`) | `1.54x` smaller `inline16` | **Scoped negative in `#3501`** (`p_u_sd_o` `+2.5%` slower than `p_u_s_o` once literal lookups are bypassed; `Program::spell` bypasses literal lookups for `81.56%` of codes) | Retired |
| **`M3e` — Zero-PLT Inline `LONG` Copy** | Replace GLIBC `memcpy@PLT` on `LONG` words | **SURVIVING & EXPLICITLY OPEN (dead-ends row 177, `#3630`)**: shipped `out_tail_tour.rs:77` has `copy_long_slice`, but `Program::spell` (`src/open/out_tail_tour/program.rs:191`) still calls `memcpy@GLIBC_2.14` **`6,832,204` times** per Wikidata x4 (`681.8 MB`, `81.29%` of output bytes, mean `99.8 B`), forcing caller-saved register spills/reloads (`widths.ptr`, `slots.ptr`, `dst.len`) on every `LONG` word (`objdump` verified at `f2e6f4da4`) | **Evaluate (`Arm L`)** |
| **`M3b-nodup` (`SelfDesc16`) + `M3e`** | Pack short length (`0..=15`) in `slot[15]` (`0xFF` = `LONG`, demoting `len == 16` to `LONG`), eliminating `widths[w]` lookup + bounds check | Retired on pre-`#3612` fused settlement in `#3501` (`p_u_s_o` vs `u_o` `1.00003`), **not yet priced on `Program::spell`** where non-literal codes (`19.60M`, `18.44%`) still pay two bounds checks and two array loads (`widths[w]` + `slots[w]`) | **Evaluate (`Arm LS`)** |

Because `M2b` is fully superseded/retired on v0.5.33 `decode_parallel`, **zero `MaybeUninit<u8>` or new `unsafe` code is required**: both surviving arms keep `src/open/out_tail_tour/program.rs` at `#![forbid(unsafe_code)]`.

---

## 2. Staged Arms (Isolated Copies of Pinned `f2e6f4da4`, Zero Production `src/` Edits)

All three arms are staged into isolated copies of `f2e6f4da4` via `stage.py` and compiled identically under both `default` and `JCC-32B` (`RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'`):

1. **`stock`**: Unmodified `f2e6f4da4` `Program::spell` (plus the minimal `zot_decode` benchmark entrypoint calling `placed::contiguous::budget::attempt_budget` with fallback to `decode_parallel_shaped` charged, matching `#3630`).
2. **`arm_l` (`M3e` only, `#![forbid(unsafe_code)]`)**: Identical to `stock` with `Program::spell`'s branchless auto-vectorized 16-code `low[]`/mask loop untouched, replacing ONLY `dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes)` on `LONG` words (in `'groups` and the final partial-group tail) with a pure-safe inline 32B/16B copy (`copy_long_safe`, with a scalar byte-copy fallback for `< 16` so zero `memcpy@PLT` call is emitted in `'groups`).
3. **`arm_ls` (`M3e + SelfDesc16`, `#![forbid(unsafe_code)]`)**: `arm_l` plus zero-hash `SelfDesc16` (`slot[15] = len` for `0..=15`, `LONG = 0xFF` for `len >= 16` with 16-byte words stored in `long`), repacked once into `Program.slots` on `Program::capture` (keeping `seal_compact`, `interval_rle`, and all non-`Program` paths byte-for-byte untouched), so `Program::spell` reads `let slot = &self.slots[w]; let len = slot[15];` with one bounds check and zero `self.widths` accesses.

If `objdump -d` shows LLVM still emits a `call *memcpy` inside `arm_l`'s `'groups` loop despite `copy_long_safe`, a B5-audited `arm_lu` arm using the existing `out_tail_tour::copy_long_slice` (already shipped in `src/open/out_tail_tour.rs:77`) will be added, audited under B5, and checked under Miri before timing.

---

## 3. Exactness, Safety, and Verification Gates (All Must Pass Before Timing)

1. **Unit tests:** `cargo test --release --lib open::` and `placed::contiguous::` pass on every staged arm.
2. **Full-corpus exactness against libbzip2 (`bzip2 -dc`):**
   - `wikidata-x4.bz2` (`0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`, decoded `838,800,784 B`, SHA-256 matched against `bzip2 -dc`, **932/932** deferred-tour programs accepted) at `W = 1` and `W = 4`, in both `default` and `JCC-32B` builds.
   - `text-x4.bz2` (`db78d4b159a5d80953ae68ac7012fc0887e131ffb608c41a90b80d5c620aa4a6`, decoded `222,255,236 B`, SHA-256 matched against `bzip2 -dc`) at `W = 1` and `W = 4`, in both `default` and `JCC-32B` builds.
3. **Malformed-input parity:** Identical `ErrorKind` and full `Debug` error parity with `stock` on 5 truncations, 24 deterministic bit flips, block-CRC corruption, and stream-CRC corruption across `wikidata.bz2` and `text-x4.bz2`.
4. **Safety & disassembly audit:** Confirm `#![forbid(unsafe_code)]` on `program.rs` (0 new `unsafe`), and inspect `objdump -d` of `Program::spell` in both `default` and `JCC-32B` builds to confirm 0 `call *memcpy` in `'groups` and inspect 32-byte branch boundaries.

---

## 4. Measurement Design & Frozen Decision Rule

### Stage A — VM Screening (4-vCPU Xeon @ 2.30 GHz, Rust `1.99.1`)
1. **Deterministic Callgrind (`wikidata.bz2`, `209,700,196 B`, `W = 1` direct contiguous route):** Report `Ir`, `Ir/output byte`, `Dw`, `D1mr`, `D1mw`, `Bcm`, `Bi`, and `memcpy@PLT` calls for `stock`, `arm_l`, and `arm_ls` in both `default` and `JCC-32B`.
2. **Paired interleaved VM benchmarks (`wikidata-x4.bz2` and `text-x4.bz2`, `W = 4` and `W = 1`, `N = 9` interleaved rounds after 1 discarded warmup, untrimmed, both `default` and `JCC-32B`):** Report `api_s` (complete call), wall, process CPU (`user + sys`), minor page faults (`minflt`), and peak RSS (`VmHWM`), with paired geometric mean ratios and 95% Student CIs.

### Frozen VM-to-i9 Gate
- **Pre-i9 STOP** (zero i9 spend; record exact arithmetic and scoped `frontier/dead-ends.tsv` row) if:
  1. Any arm fails exactness, malformed parity, or safety; OR
  2. Neither `arm_l` nor `arm_ls` beats `stock` under `JCC-32B` on the VM: specifically, if for every candidate arm, `JCC-32B` `wikidata-x4` `W = 4` paired CPU ratio point estimate is `>= 0.995` AND `JCC-32B` `W = 1` paired user CPU ratio point estimate is `>= 0.995` AND whole-decode Callgrind `Ir` reduction is `< 1.0%` (ruling out any transfer capable of clearing the i9 noise/alignment bar).
- **Proceed to ONE short paired i9 cooperative recipe (`bench-zero-outq-transfer-i9`, `expect=15m`)** if at least one candidate arm passes all exactness/safety checks AND beats the pre-i9 STOP gate above without regressing `text-x4` (`<= 1.020`) or peak RSS (`<= 1.010`).

### Frozen i9 Decision Rule (if Stage B runs)
Paired 10T unpinned `mibz2::decode_parallel` on the i9-10900K in BOTH `default` and `JCC-32B` builds (`wikidata-x4.bz2` primary; `wikidata.bz2`, `text-x4.bz2`, `random.bz2` guards; 2 batches x 6 rounds = 12 paired rounds per build):
- **TRANSFER** (register a separate production follow-up claim for a later `swarm`; no `src/` merge under this claim): candidate beats `stock` on `wikidata-x4` complete `api_s` with upper 95% CI `< 0.985` (>= 1.5% conservative gain, clearing both the measurement floor and branch-alignment control) in **both** `default` and `JCC-32B` builds, no guard regresses past `1.02` (`PERFORMANCE-POLICY.md`), and peak RSS `<= 1.01x`.
- **STOP** (scoped `frontier/dead-ends.tsv` row): otherwise.
