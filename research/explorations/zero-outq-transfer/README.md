# Zero-OutQ / `U3_full` Transfer Audit & Screen (`zero-outq-transfer`)

**Verdict: PRE-i9 STOP** (frozen rule triggered on every candidate arm; zero production `src/` edits, zero i9 spend).

- **Claim:** `frontier/claims/zero-outq-transfer.toml`
- **Base pin (`origin/master`, shipped v0.5.33):** `f2e6f4da4d3b0847926e49fbe23c4c6d224d1849` (`src/` identical to tag `v0.5.33` `3271d52f660922c0d5d08856b407fa67e069f665`)
- **Pre-data frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md) (committed at `4e03664b5` and pin-corrected at `604be3626` before any timing or Callgrind run)
- **Host:** 4-vCPU Intel Xeon @ 2.30 GHz (AVX2/BMI2/PCLMULQDQ, `rustc 1.99.1`, Linux, Valgrind Callgrind)
- **Corpora (SHA-256 verified):**
  - `wikidata.bz2` (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, `209,700,196 B` decoded)
  - `wikidata-x4.bz2` (`0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`, 1,724 blocks, `838,800,784 B` decoded, **932/932** deferred-tour programs accepted)
  - `text-x4.bz2` (`db78d4b159a5d80953ae68ac7012fc0887e131ffb608c41a90b80d5c620aa4a6`, `222,255,236 B` decoded)

---

## 1. Executive Summary

Auditing every constituent of `#3485` (`U3_full`: `M2b + M3b + M3e`, plus `transfer/`: `early`, `late`, `legacy`) against shipped v0.5.33 (`#3612` `Program` deferred interval tour on the direct contiguous route), `#3501` (`bench-packed-quantum-uninit-spell-i9`), and dead-ends rows 177 (`#3630`), 181 (`#3678`), and 185 (`#3696`) establishes that:

1. **`M2b` (`MaybeUninit<u8>` zero-zero-fill), `transfer/` (`late`/`early`), and `M3b` short-word hash dedup are already shipped, retired on i9, or superseded on v0.5.33 `decode_parallel`:**
   - `transfer/` `late` **is** shipped v0.5.33 (`#3612` `Program`, `src/open/out_tail_tour/program.rs`), handling **932/932** Open blocks (`99.9958%` of Wikidata x4 bytes). `early` lost to `late` and is superseded.
   - `M2b` construction zero-fill elimination was retired on physical i9 by `#3501` (`u_only` API `1.0061 [0.9938, 1.0185]`, CPU `1.0063`, 16 pairs, 10T Wikidata x4) and killed on v0.5.33 by `#3678` (dead-ends row 181: `s.rle` persists per worker and never shrinks on runts because `try_program` requires `n >= 65_536`, leaving `0.40%` of `decode_parallel` Ir and an unsound upper bound of `0.9946` default / `1.0175` 32B). `M2b`'s unchecked `FlatUninitElim` was killed by `#3696` (dead-ends row 185: `-35.6%` elim Ir gave `0.999` default / `0.994` 32B wall). `TourUninit` is bypassed completely by `Program::spell` (932/932 Open blocks). **Zero `MaybeUninit<u8>` or new `unsafe` code remains needed.**
   - `M3b` short-word hash dedup (`sd`) was already a scoped negative in `#3501` (`+2.5%` regression once literal lookups are bypassed, as in `Program::spell` where `81.56%` of codes are 1-byte literals).
2. **The only surviving non-superseded mechanisms — `M3e` (`arm_l`, zero-PLT inline `LONG` copy on unchanged `Program::spell`, explicitly left open by row 177 `#3630`) and `M3e + SelfDesc16` (`arm_ls`, packing short length in `slot[15]` with zero hash dedup) — both fail the frozen pre-i9 gate in both `default` and `JCC-32B` builds:**
   - Both arms keep `src/open/out_tail_tour/program.rs` at `#![forbid(unsafe_code)]`, pass **24/24** byte-exact SHA-256 checks against `bzip2 -dc` on `wikidata-x4.bz2` and `text-x4.bz2`, **6/6** malformed-input parity checks, **4/4** `program::checks`, **21/21** `placed::contiguous::`, and **932/932** `wikidata_x4_programs_accepted`.
   - **`arm_l` (`M3e` only):** eliminates all `1.708M` `LONG` `memcpy@PLT` calls on `wikidata.bz2` (`Bi`: `2.689M -> 0.981M`, `-63.5%`, saving `-36.60M` `memcpy` `Ir`), yet **increases** whole-decode `Ir` by `+0.78%` default / `+1.08%` `JCC-32B` (`13.4545 -> 13.5597` and `13.7729 -> 13.9221 Ir/B`), adds `+866K` / `+768K` branch mispredictions (`Bcm`), and regresses `wikidata-x4` paired timing in every cell (`default` W4 CPU `1.0155`, user `1.0250`; `jcc32` W4 API `1.0418`, CPU `1.0179`, user `1.0436`; `jcc32` W1 CPU `1.0203`, user `1.0302`).
   - **`arm_ls` (`M3e + SelfDesc16`):** cuts `Program::spell` `Ir` by `-18.67M` vs `arm_l` (`-9.45M Dr`) by eliminating `self.widths[w]` lookups and bounds checks, yet still nets `+0.24%` total `Ir` over `stock` in both builds (`13.4868` default / `13.8060` `JCC-32B` `Ir/B`), `+972K` / `+947K` `Bcm`, and regresses every `wikidata-x4` cell (`default` W4 CPU `1.0469`; `jcc32` W4 API `1.0126`, CPU `1.0061`; `jcc32` W1 CPU `1.0063`, user `1.0066`).
3. **Why & mathematical ceiling (no i9 spend justified):**
   - On baseline x86-64 builds (without `-C target-feature=+avx2`), safe inline 32B/16B `copy_long_safe` compiles to 16-byte SSE2 `movdqu` loops, whereas GLIBC `memcpy@GLIBC_2.14` dispatches via IFUNC to `__memcpy_avx_unaligned_erms` (32-byte AVX2 `vmovdqu` + ERMS `rep movsb`). Across `LONG` words averaging `99.8 B` (`38.7%` `>= 65 B`), SSE2 `movdqu` executes `+58.61M` inline instructions to save `36.60M` `memcpy` instructions (`+22.01M` net `Ir`) and adds `+866K Bcm` on variable-length tail branches.
   - More fundamentally, Callgrind pins the **entire** `LONG` `memcpy` cost in shipped `Program::spell` (`__memcpy_avx_unaligned_erms`) at only **`36.60M Ir` out of `2,821.40M Ir` (`1.30%` of whole-decode `Ir`)** on `wikidata.bz2`. Even an ideal zero-overhead AVX2 inline `LONG` copy could at best reclaim PLT/IFUNC dispatch overhead (`~10-12 Ir x 1.708M = 17-20M Ir = 0.6-0.7%` of total `Ir`) — and `SelfDesc16`'s net `-0.54%` `Ir` was already retired on physical i9 in `#3501` (`1.00003x`). Neither individually nor combined can `#3485`'s surviving mechanisms approach the 8.5% branch-alignment bar or the i9 1.5-2% production threshold.

---

## 2. Verification, Exactness, Safety, and Disassembly Audit

- **Unit tests (`cargo test --release --offline --lib`):** `stock`, `arm_l`, and `arm_ls` each passed `4/4` `open::out_tail_tour::program::checks::*`, `21/21` `placed::contiguous::*`, and `1/1` `wikidata_x4_programs_accepted` (**`838,800,784` output bytes, `932` programs accepted**).
- **Full-corpus exactness (`results/exactness.tsv`):** **24/24 PASS** against `bzip2 -dc` (libbzip2) across `{default, jcc32} x {stock, arm_l, arm_ls} x {W=1, W=4}` on `wikidata-x4.bz2` (`838,800,784 B`, SHA-256 `02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`) and `text-x4.bz2` (`222,255,236 B`, SHA-256 `5cc8bebc7dcc4fe8e82fba0cd7806db7c5ed20a3f6b03d769ee3a82fc7efc204`).
- **Malformed-input parity (`results/malformed_*.txt`):** **6/6 binaries identical** (exact `ErrorKind` and full `Debug` error string) on 5 truncations, 24 deterministic bit flips, 1 block-CRC flip, and 1 stream-CRC flip on both `wikidata.bz2` and `text-x4.bz2` at `W = 4`.
- **Safety / B5 / Miri:** Zero `MaybeUninit<u8>` and zero new `unsafe`; `src/open/out_tail_tour/program.rs` retains `#![forbid(unsafe_code)]` on all arms.
- **Disassembly (`results/asm_*.txt`, `results/asm_summary.txt`):**
  - `stock`: `Program::spell` emits `call *memcpy@GLIBC_2.14` on every `LONG` word (`a9841` in `default`, `ad962` in `jcc32`), forcing caller-saved register reloads (`widths.ptr`, `slots.ptr`, `dst.len`) on return.
  - `arm_l` and `arm_ls`: on the hot `len >= 16` `LONG` path (`a98ba..a98ea` in `default/arm_l`), LLVM emits pure inline SSE2 `movdqu` 32B/16B loops with **zero `memcpy@PLT` calls and zero caller-saved spills**; the only retained `call *memcpy` in `'groups` sits in the dead cold `len < 16` branch (verified by Callgrind `Bi` dropping by `-1,708,065`, matching 100% of `LONG` words on `wikidata.bz2`).

---

## 3. Deterministic Callgrind Attribution (`wikidata.bz2`, `209,700,196 B`, `W = 1` Direct Contiguous)

Raw data: [`results/callgrind_wikidata.tsv`](results/callgrind_wikidata.tsv)

| Build | Arm | Total `Ir` | `ΔIr` | `Ir / B` | `Dr` | `Dw` | `Bcm` | `Bi` | `spell` `Ir` | `memcpy` `Ir` | `spell+memcpy` `Ir` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `default` | `stock` | `2,821.40M` | — | `13.4545` | `494.79M` | `336.08M` | `15.45M` | `2.689M` | `287.30M` | `55.96M` | `343.26M` |
| `default` | `arm_l` | `2,843.48M` | `+0.78%` | `13.5597` | `499.29M` | `338.07M` | `16.32M` | `0.981M` | `345.91M` | `19.36M` | `365.27M` (`+22.01M`) |
| `default` | `arm_ls` | `2,828.19M` | `+0.24%` | `13.4868` | `485.34M` | `338.27M` | `16.43M` | `0.981M` | `327.24M` | `19.36M` | `346.60M` (`+3.34M`) |
| `jcc32` | `stock` | `2,888.18M` | — | `13.7729` | `494.79M` | `336.08M` | `15.88M` | `2.689M` | `300.70M` | `55.96M` | `356.67M` |
| `jcc32` | `arm_l` | `2,919.46M` | `+1.08%` | `13.9221` | `499.29M` | `338.07M` | `16.65M` | `0.981M` | `368.52M` | `19.36M` | `387.88M` (`+31.21M`) |
| `jcc32` | `arm_ls` | `2,895.11M` | `+0.24%` | `13.8060` | `485.34M` | `338.27M` | `16.82M` | `0.981M` | `340.39M` | `19.36M` | `359.75M` (`+3.08M`) |

*(Note: `jcc32` adds ~67M NOP-padding instructions counted by Valgrind while running 5.7-6.6% faster on hardware by avoiding Intel JCC-erratum DSB flushes.)*

---

## 4. Dual-Build Interleaved Paired VM Timings (`N = 9` Rounds, 1 Warmup, Untrimmed)

Raw data: [`results/raw_*.jsonl`](results/), summary: [`results/vm_timing_summary.txt`](results/vm_timing_summary.txt)

### 4a. `default` build

| Cell | Arm | Med API (ms) | API ratio [95% CI] (wins) | Med CPU (s) | CPU ratio [95% CI] (wins) | User CPU ratio [95% CI] | Med flt | Peak RSS (MiB) |
|---|---|---:|---|---:|---|---|---:|---:|
| `wikidata-x4` `W=4` | `stock` | `750.97` | `1.0000` | `2.9008` | `1.0000` | `1.0000` (`2.3663s`) | `210,914` | `870.4` |
| `wikidata-x4` `W=4` | `arm_l` | `776.62` | `1.0128 [0.9689, 1.0587]` (4/9) | `2.9550` | `1.0155 [1.0006, 1.0307]` (3/9) | `1.0250 [1.0061, 1.0441]` (1/9) | `210,730` | `869.8` |
| `wikidata-x4` `W=4` | `arm_ls` | `795.31` | `1.0434 [0.9851, 1.1050]` (1/9) | `3.0526` | `1.0469 [1.0247, 1.0695]` (1/9) | `1.0494 [1.0162, 1.0837]` (1/9) | `210,885` | `870.3` |
| `wikidata-x4` `W=1` | `stock` | `2806.28` | `1.0000` | `2.7791` | `1.0000` | `1.0000` (`2.2639s`) | `205,949` | `851.2` |
| `wikidata-x4` `W=1` | `arm_l` | `2827.87` | `1.0028 [0.9790, 1.0272]` (3/9) | `2.8145` | `1.0110 [0.9909, 1.0316]` (2/9) | `1.0255 [0.9954, 1.0566]` (2/9) | `205,946` | `851.2` |
| `wikidata-x4` `W=1` | `arm_ls` | `2910.99` | `1.0072 [0.9144, 1.1095]` (2/9) | `2.9004` | `1.0391 [1.0106, 1.0684]` (3/9) | `1.0582 [1.0140, 1.1044]` (3/9) | `205,946` | `851.2` |
| `text-x4` `W=4` | `stock` | `1429.46` | `1.0000` | `4.1224` | `1.0000` | `1.0000` (`3.6731s`) | `141,993` | `343.2` |
| `text-x4` `W=4` | `arm_l` | `1427.12` | `1.0043 [0.9462, 1.0660]` (4/9) | `4.1293` | `1.0144 [0.9799, 1.0501]` (3/9) | `1.0056 [0.9770, 1.0350]` (5/9) | `140,847` | `339.2` |
| `text-x4` `W=4` | `arm_ls` | `1460.34` | `1.0607 [0.9638, 1.1673]` (3/9) | `4.3153` | `1.0272 [0.9904, 1.0654]` (2/9) | `1.0292 [0.9848, 1.0756]` (3/9) | `141,351` | `340.8` |

### 4b. `JCC-32B` build (`RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'`)

| Cell | Arm | Med API (ms) | API ratio [95% CI] (wins) | Med CPU (s) | CPU ratio [95% CI] (wins) | User CPU ratio [95% CI] | Med flt | Peak RSS (MiB) |
|---|---|---:|---|---:|---|---|---:|---:|
| `wikidata-x4` `W=4` | `stock` | **`717.38`** | `1.0000` | **`2.8145`** | `1.0000` | `1.0000` (`2.2304s`) | `210,923` | `870.5` |
| `wikidata-x4` `W=4` | `arm_l` | `725.48` | `1.0418 [0.9965, 1.0891]` (1/9) | `2.8335` | `1.0179 [0.9807, 1.0565]` (2/9) | `1.0436 [0.9883, 1.1020]` (2/9) | `210,826` | `870.2` |
| `wikidata-x4` `W=4` | `arm_ls` | `739.60` | `1.0126 [0.9709, 1.0560]` (3/9) | `2.8523` | `1.0061 [0.9711, 1.0422]` (6/9) | `1.0123 [0.9739, 1.0522]` (4/9) | `210,932` | `870.5` |
| `wikidata-x4` `W=1` | `stock` | **`2647.47`** | `1.0000` | **`2.6189`** | `1.0000` | `1.0000` (`2.1139s`) | `205,949` | `851.2` |
| `wikidata-x4` `W=1` | `arm_l` | `2692.94` | `1.0175 [0.9866, 1.0495]` (3/9) | `2.6556` | `1.0203 [0.9911, 1.0504]` (3/9) | `1.0302 [0.9949, 1.0669]` (3/9) | `205,947` | `851.4` |
| `wikidata-x4` `W=1` | `arm_ls` | `2682.59` | `1.0032 [0.9853, 1.0214]` (5/9) | `2.6448` | `1.0063 [0.9918, 1.0210]` (3/9) | `1.0066 [0.9861, 1.0274]` (4/9) | `205,947` | `851.4` |
| `text-x4` `W=4` | `stock` | `1043.89` | `1.0000` | `3.8274` | `1.0000` | `1.0000` (`3.4178s`) | `141,884` | `343.7` |
| `text-x4` `W=4` | `arm_l` | `1051.83` | `0.9988 [0.9540, 1.0458]` (5/9) | `3.8727` | `1.0079 [0.9807, 1.0358]` (3/9) | `1.0066 [0.9809, 1.0329]` (4/9) | `141,407` | `343.3` |
| `text-x4` `W=4` | `arm_ls` | `1053.70` | `1.0090 [0.9413, 1.0815]` (6/9) | `3.8497` | `1.0150 [0.9627, 1.0702]` (3/9) | `1.0119 [0.9603, 1.0662]` (6/9) | `141,303` | `342.5` |

---

## 5. Verdict & Scope

- **Frozen Pre-i9 STOP gate satisfied on every arm:**
  - `arm_l`: `JCC-32B` W4 CPU `1.0179` (`>= 0.995`), W1 user CPU `1.0302` (`>= 0.995`), Callgrind `Ir` `+0.78%` / `+1.08%` (`< 1.0%` reduction).
  - `arm_ls`: `JCC-32B` W4 CPU `1.0061` (`>= 0.995`), W1 user CPU `1.0066` (`>= 0.995`), Callgrind `Ir` `+0.24%` / `+0.24%` (`< 1.0%` reduction).
- **Disposition:** Close `zero-outq-transfer` as **STOP** before i9 spend, record a scoped row in `frontier/dead-ends.tsv`, and leave `src/`, `Cargo.*`, and `bench/workstation-queue.txt` untouched.
- **Note on shipped `stock`:** Reconfirmed `#3630`'s finding that `JCC-32B` alignment alone speeds up shipped v0.5.33 `stock` by `-4.5%` to `-5.7%` API (`-5.7%` to `-7.0%` user CPU) on this Xeon host.

---

## 6. Reproduction

```bash
PIN=f2e6f4da4d3b0847926e49fbe23c4c6d224d1849
for arm in stock arm_l arm_ls; do
  python3 research/explorations/zero-outq-transfer/stage.py "$PIN" "$arm" "target/zot-stage/$arm"
  cargo build --release --offline --manifest-path "target/zot-stage/$arm/Cargo.toml" --example zot_bench --target-dir "target/zot-build/default-$arm"
  cp "target/zot-build/default-$arm/release/examples/zot_bench" "target/zot-bins/default/$arm"
  RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries' cargo build --release --offline --manifest-path "target/zot-stage/$arm/Cargo.toml" --example zot_bench --target-dir "target/zot-build/jcc32-$arm"
  cp "target/zot-build/jcc32-$arm/release/examples/zot_bench" "target/zot-bins/jcc32/$arm"
done
python3 research/explorations/zero-outq-transfer/run_vm.py all 9
```
