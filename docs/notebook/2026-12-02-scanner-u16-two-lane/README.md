# Compact `u16` `B=10` Root LUTs and Zero-Boundary Two-Lane Huffman Scanner Investigation

*Lab notebook, 2 December 2026. Consolidation evaluation under claim `scanner-two-lane-interleave` (session `6a292811788e`), pinned against `origin/master` commit `edadb7ed898569fe1a6450864fa96a06fa1a3696` (`v0.5.23` + `#1117` A2 fast build + `#1343` `B=10` `K=3` `u32` 4-step overlapped refill). Pre-data registration frozen before timing in `registration.md`. Local VM diagnostic only — NOT i9-10900K adoption evidence.*

## 1. Verdict (under the frozen pre-data decision rule)

**STOP / DEFER** on the `u16` `B=10` multi-symbol root-LUT lever (`U1`/`U2`/`U2K4` BMI2 `pdep`, `U3_side` shared `u32` side table) and on the shared identical-table lever (`0 / 1,845` identical used tables across all 7 corpora). `scanner-two-lane-interleave` remains deferred at `status = "idea"`, priority 5.

**Core causal finding:** shrinking root-LUT entry width (`u32 -> u16`, `48 KiB -> 24–30 KiB < 32 KiB` L1d) **does not** break the 32 KiB L1d Pareto trap on skewed multi-symbol corpora (`wikidata`, `text`) on 4-wide / 2-load-port x86-64:

1. **Identical code-length tables never occur in practice (`0 / 1,845` across all 7 corpora):** `0 / 1,606` used tables on `wikidata`, `0 / 90` on `text`, `0 / 149` across the other five corpora. Sharing root entries across identical tables within a block has zero leverage.
2. **Every `u16` multi-symbol unpacking mechanism costs more in execution ports and register spills than L1d residency recovers on skewed corpora (`+6.8` to `+26.5 pp` behind `C2L_u32_hlp`, and `+3.4` to `+23.0 pp` behind `C0_single_u32` even in single-lane):**
   - A `#1343` `u32` root entry already holds `[s0, s1, s2]` unpacked in bytes `0..2` (`e >> 6` = 1 ALU uop, 0 extra loads, 0 Port-1 `pdep`).
   - Any `u16` entry packing `K >= 2` symbols into 8–10 bits cannot hold 2–3 raw bytes alongside `nb` (4 bits) and `cnt` (2 bits). Unpacking via BMI2 `pdep (%mask, %c, 4)` (`U1`, `U2`, `U2K4`) or a shared `u32` side table (`U3_side`) doubles load-port traffic (`2 -> 4` loads/paired step), adds Port-1 `pdep` serialization (1/cycle) or dependent 4-cycle L1d load latency, and increases live pointers past 10 registers (spilling `la`/`blive`/`out_a` or `la`/`lb`/`pack_a`/`pack_b` on 15-GPR x86-64).
   - Even `U2K4` — which cuts dynamic root lookups **below `#1343` `u32`** (`-1.68%` `wikidata`, `-4.30%` `text`, `-4.30%` `runs`) — regresses to `1.181–1.183×` (`wikidata`) and `1.234–1.240×` (`text`) in two-lane (`1.144–1.160×` / `1.093–1.127×` even in single-lane).
3. **On `!multi` uniform corpora (`records`, `random`, where `u16` holds `s0` directly at `e >> 6` with zero unpacking), the 32 KiB L1d residency win is real and reproducible:** on `records` (`6.00` used tables/block, `48 KiB -> 24 KiB`), `u16` cuts two-lane CPU by **`-4.3` to `-6.2 pp`** below `C2L_u32_hlp` (`0.892–0.904×` vs `0.953×` `base`; `0.873–0.898×` vs `0.935×` `jcc32`, `17/17` wins).
4. **Post-`#1343` `C2L_u32_hlp` with zero-selector-boundary `drive_pair_u32_bmi2`, cold inline `SUB_PTR`, rolling `MAX_SPEC_QUEUE = 4`, and 1-block solo delegation improves sharply over pre-`#1343` Step 1 (`82ddf946`), passing `wikidata` and all 5 guards but still missing `text`:**
   - `wikidata`: **`0.9156×`** `[0.8986, 0.9280]` (`base`, `16/17` wins) and **`0.9076×`** `[0.8835, 0.9107]` (`jcc32`, `16/17` wins) — passes `<= 0.920×` in both builds because `wikidata` averages only **`3.73` used tables/block** (`1,606 / 431`, so `2 × 3.73 × 4 KiB = 29.8 KiB < 32 KiB` L1d).
   - Guards (`base` / `jcc32`): `runs` `0.982× / 0.998×`, `random` `0.799× / 0.774×` (`17/17`), `records` `0.953× / 0.935×`, `onebyte` `0.975× / 0.947×`, `pattern` `0.948× / 0.928×` — all `<= 1.000×`.
   - `text`: **`0.9896×`** `[0.9708, 1.0231]` (`base`) and **`0.9806×`** `[0.9547, 1.0041]` (`jcc32`) — misses `<= 0.940×` by `4.1–5.0 pp` because `text` uses all **`6.00` tables/block** (`90 / 15`, `48.0 KiB > 32 KiB` L1d), rotating every 64.6 symbols.
5. **Matched `u8` `SymBuf` output (`bench_base_u8_n17.tsv`, `bench_jcc32_u8_n17.tsv`) confirms identical ordering:** removing `u8 -> u16` widening lowers `C0` slightly (`63.6 -> 61.1 ms` `base`, `59.7 -> 60.3 ms` `jcc32` on `wikidata`) and leaves every `u16` multi-symbol arm losing (`U2_2L_u8` `1.008–1.047×` `wikidata` / `1.126–1.128×` `text`; `U3_2L_u8` `1.082–1.115×` / `1.063–1.073×`), while `C2L_u32_u8_hlp` scores `0.923× / 0.886×` `wikidata` and `1.022× / 1.007×` `text`.

---

## 2. Hardware, Builds & Pinned Corpora

- **CPU:** `Intel(R) Xeon(R) CPU @ 2.30GHz` (Haswell-EP class, 2 vCPUs, **32 KiB L1d**, 256 KiB L2, 45 MiB L3, 4-wide dispatch, 2 load ports, AVX2 + BMI2).
- **Compiler:** `rustc 1.99.1`, standalone workspace crate `probe/` (zero external crates, verbatim copies of `edadb7ed:src/bits.rs` and `edadb7ed:src/huff.rs` plus `SymSink` generic flush).
- **Builds:**
  - `base`: `-C opt-level=3 -C codegen-units=16 -C debuginfo=line-tables-only`
  - `jcc32`: same + `RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`
- **Timing metric:** `CLOCK_THREAD_CPUTIME_ID` (`n = 17` interleaved rotated repeats per corpus per build), reporting paired median ratio (`arm / C0`), exact 95.1% binomial order-statistic CI (`[sorted[4], sorted[12]]`), `wins/17`, and median wall-clock ratio. Every arm pays full A2 (header, bitmap, MTF selectors, delta lengths, table build) + A3 (Huffman decode + output write).

| Corpus | Bytes | Blocks | Symbols | SHA-256 |
|---|---:|---:|---:|---|
| `wikidata.bz2` | 11,854,933 | 431 | 24,979,299 | `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` |
| `text.bz2` | 2,378,190 | 15 | 5,260,909 | `dfdb0c7c4c1fc17ec6f317c4be87aba1cfbc9aa3fc25a6ef81779f56e13b034c` |
| `runs.bz2` | 37,995 | 1 | 62,343 | `af3be4d130faf312fe087baee037ca0d802dcf9cd6aefeefe9d9373b25a92fb8` |
| `random.bz2` | 7,097,921 | 9 | 7,999,538 | `10d444e6204289af739688e54a348940d7915957172ea65035b08b72dfdc3f18` |
| `records.bz2` | 9,587,840 | 11 | 9,599,931 | `ff8b5f6ed3dd44459908a01a588f6979b2544c6a444c9520741a2aa96c391f8c` |
| `onebyte.bz2` | 51 | 1 | 41 | `22924f5b3187645f97653ae4923df14d2597816c2e57f2c7228bc844119c4a9e` |
| `pattern.bz2` | 1,116 | 22 | 2,661 | `0f07e2a274b9189677c0f22fd3fc8d15f17324b1f49e651a321239321d4e1407` |

*(Generated via `cargo run --release --example windows` for `wikidata.bz2` and `ab gen target/u16-corpora 4` for the 6 synthetic corpora.)*

---

## 3. Phase 0: Exact Dynamic Lookup & Table Census (`census.tsv`)

Four compact `B=10` `u16` encodings were built and bit-position-verified against `#1343` `u32` (`K=3`, `PAIR_GATE_SEL=64`, `TRIPLE_GATE_SEL=1024`):

- **`U1` (`2 KiB/table`, `bits 4..5 == 0` zero-mask `shlx`):** `K1(0..255)`, `K2(0..15, 0..15)`, `K3(0..7, 0..7, 0..3)`, BMI2 `pdep` unpack (`PDEP_MASK_U1[c]`).
- **`U2` (`2 KiB/table`, 10-bit payload):** `K1(0..255)`, `K2(0..31, 0..31)`, `K3(0..15, 0..7, 0..7)`, `and $0xf` + BMI2 `pdep` unpack (`PDEP_MASK_U2[c]`).
- **`U2K4` (`2 KiB/table`, 3-bit tag + 9-bit payload + 64B `K4_DESC`):** `K=1/2/3/4` including `K=4` `0..3` quads (`pdep 0x0303_0303`).
- **`U3_side` (`2 KiB/table` + shared `3 KiB/block` `pack[256..1024]`):** `bits 4..5 == 0` zero-mask `shlx`, `pack[256..512] = 0..255` (`K=1`), 256 pairs (`K=2`) + 256 triples (`K=3`) per block, full `0..255` symbol domain, **zero `pdep`**.

| Corpus | Blocks | Used tbls/blk | Identical tbls | `u32` lookups | `u32` sym/lk | `u32` SubLut% | `U1` over% | `U2` over% | `U2K4` over% (`K=4%`) | `U3_side` over% |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata` | 431 | **3.73** | **0 / 1,606** | 11,969,124 | 2.087 | 1.42% | +12.04% | +1.63% | **-1.68%** (9.9%) | +10.41% |
| `text` | 15 | **6.00** | **0 / 90** | 2,440,188 | 2.156 | 2.26% | +5.84% | +0.68% | **-4.30%** (15.7%) | +1.73% |
| `runs` | 1 | 6.00 | 0 / 6 | 41,087 | 1.517 | 0.63% | +0.06% | +0.03% | **-4.30%** (12.4%) | +0.00% |
| `random` | 9 | 6.00 | 0 / 54 | 7,999,511 | 1.000 | 0.23% | +0.00% | +0.00% | +0.00% (0.0%) | +0.00% |
| `records` | 11 | 6.00 | 0 / 66 | 9,599,931 | 1.000 | 0.00% | +0.00% | +0.00% | +0.00% (0.0%) | +0.00% |
| `onebyte` | 1 | 1.00 | 0 / 1 | 41 | 1.000 | 0.00% | +0.00% | +0.00% | +0.00% (0.0%) | +0.00% |
| `pattern` | 22 | 1.00 | 0 / 22 | 2,661 | 1.000 | 0.00% | +0.00% | +0.00% | +0.00% (0.0%) | +0.00% |

---

## 4. Phase 1: Exactness & Disassembly Audit (`verify.txt`, `verify_jcc32.txt`, `objdump_audit.txt`)

- **Exactness:** All 14 arms (`U1_1L`, `U2_1L`, `U2K4_1L`, `U3_1L`, `C2L_u32_hlp`, `U1_2L_hlp`, `U2_2L_hlp`, `U2K4_2L_hlp`, `U3_2L_hlp`, `U3_2L_inl`, `H_2L_hybrid_hlp`, plus `C0_single_u32_u8`, `C2L_u32_u8_hlp`, `H_2L_hybrid_u8_hlp` via `SymBuf::to_u16_vec()`) matched `C0_single_u32` 100% block-by-block, symbol-by-symbol, CRC, `orig_ptr`, `eob`, and final bit position across all 7 corpora in both `base` and `jcc32`.
- **Adversarial parity:** Planted false `BLOCK_MAGIC` candidates (`bit_pos = 532`, `12377`) were verified and silently discarded; truncated `text.bz2` matched `ErrorKind::Truncated` across all single- and two-lane arms. All 3 unit tests (`bits` 2/2, `finder` 1/1 across all 8 bit shifts) passed.
- **Disassembly audit (`objdump -dC`, both `base` and `jcc32`):**
  - **`0 vzeroupper`** across all 7 hot BMI2 functions (`decode_runs_u32_bmi2`, `drive_pair_u32_bmi2`, `drive_pair_u1_bmi2`, `drive_pair_u2_bmi2`, `drive_pair_k4_bmi2`, `drive_pair_u3_bmi2`, `drive_pair_hybrid_bmi2`).
  - **Codegen diagnosis (iteration 1 -> final):**
    1. Initial per-selector `pair_loop` function-call boundary + `mulx`/`imul` batch division exited every ~32–50 symbols (~600k exits on `wikidata`, ~150k on `text`), holding `C2L_u32_hlp` back at `1.081×` `wikidata` / `1.166×` `text`. Moving selector switching inside one BMI2 driver (`drive_pair_*_bmi2`, zero `mulx`/`imul`, cold `#[inline(never)]` `try_inline_sub_*`) cut `C2L_u32_hlp` by **-16.5 pp** on `wikidata` (`1.081× -> 0.916×`) and **-17.7 pp** on `text` (`1.166× -> 0.990×`).
    2. `#[inline(always)]` on `try_inline_sub_*` spilled `la` and `lb`; switching to `#[cold] #[inline(never)]` taking scalar state by value gave `drive_pair_u32_bmi2` a **100% zero-spill 10-register** hot 4-step span (`abuf=%r9`, `bbuf=%r10`, `la=%rdx`, `lb=%rsi`, `alive=%r14d`, `blive=%r12d`, `out_a=%r11`, `out_b=%r13`, `in_a=%r8`, `in_b=%rdi`).
    3. By contrast, `drive_pair_u2_bmi2` (11 live values including `%r11 = PDEP_MASK_U2` + `and $0xf` temps) still spills `la`/`blive`/`out_a` and executes 2 memory-operand `pdep (%r11, %c, 4)` instructions per paired step; `drive_pair_u3_bmi2` (12 live values including `pack_a`/`pack_b`) spills `la`/`lb`/`pack_a`/`pack_b` and executes 4 L1d loads per paired step.

---

## 5. Phase 2: Full `n = 17` Paired Results (`base` and `jcc32`)

All ratios are paired median `CLOCK_THREAD_CPUTIME_ID` (`arm / C0_single_u32`) with exact 95.1% binomial order-statistic CI (`[lo, hi]`) and `wins/17`. Full raw TSVs are preserved in `bench_base_n17.tsv`, `bench_jcc32_n17.tsv`, `bench_base_u8_n17.tsv`, and `bench_jcc32_u8_n17.tsv`.

### 5.1 Primary `Vec<u16>` output — `base` vs `jcc32` (`n = 17`)

| Arm | `wikidata` `base` / `jcc32` | `text` `base` / `jcc32` | `runs` `base` / `jcc32` | `random` `base` / `jcc32` | `records` `base` / `jcc32` | `onebyte` `base` / `jcc32` | `pattern` `base` / `jcc32` |
|---|---:|---:|---:|---:|---:|---:|---:|
| **`C0_single_u32`** (ms) | `63.61` / `59.75` | `14.19` / `13.40` | `0.203` / `0.188` | `31.98` / `31.44` | `41.54` / `39.35` | `0.001` / `0.001` | `0.020` / `0.019` |
| `U1_1L_pdep` | `1.146` / `1.094` | `1.089` / `1.037` | `1.018` / `1.023` | `0.982` / `0.972` | `0.947` / `0.957` | `0.846` / `0.888` | `0.952` / `0.922` |
| `U2_1L_pdep` | `1.068` / `1.034` | `1.040` / `1.016` | `1.036` / `1.050` | `0.982` / `0.992` | `0.951` / `0.976` | `0.885` / `0.895` | `0.948` / `0.954` |
| `U2K4_1L_pdep` | `1.160` / `1.144` | `1.127` / `1.093` | `1.088` / `1.117` | `0.909` / `0.905` | `0.880` / `0.886` | `1.026` / `0.879` | `0.948` / `0.928` |
| `U3_1L_side` | `1.230` / `1.214` | `1.099` / `1.112` | `1.087` / `1.138` | `0.919` / `0.902` | `0.916` / `0.900` | `1.048` / `1.061` | `0.988` / `0.992` |
| **`C2L_u32_hlp`** | **`0.916`** / **`0.908`** | `0.990` / `0.981` | `0.982` / `0.998` | **`0.799`** / **`0.774`** | `0.953` / `0.935` | `0.975` / `0.947` | `0.948` / `0.928` |
| `C2L_u32_inl` | `0.966` / `0.967` | `1.040` / `1.032` | `1.045` / `1.071` | `0.879` / `0.839` | `1.017` / `1.004` | `1.172` / `1.179` | `0.998` / `0.963` |
| `U1_2L_pdep_hlp` | `1.039` / `1.062` | `1.089` / `1.097` | `0.996` / `1.059` | `0.795` / `0.760` | **`0.892`** / `0.897` | `0.901` / `0.950` | `0.933` / `0.901` |
| `U2_2L_pdep_hlp` | `1.038` / `1.001` | `1.106` / `1.077` | `1.062` / `1.053` | `0.808` / `0.779` | `0.910` / `0.898` | `0.940` / `0.915` | `0.951` / `0.917` |
| `U2K4_2L_pdep_hlp` | `1.181` / `1.183` | `1.234` / `1.240` | `1.081` / `1.127` | `0.808` / `0.775` | `0.916` / `0.916` | `0.920` / `0.887` | `0.953` / `0.896` |
| `U3_2L_side_hlp` | `1.119` / `1.112` | `1.057` / `1.030` | `1.119` / `1.162` | **`0.773`** / `0.762` | `0.902` / **`0.873`** | `1.050` / `1.064` | `0.975` / `0.943` |
| `H_2L_hybrid_hlp` | `0.938` / `0.932` | `1.028` / `1.027` | `1.007` / `1.033` | `0.792` / `0.774` | `0.904` / `0.893` | `0.916` / `0.929` | `0.910` / `0.930` |
| `H_2L_hybrid_inl` | `1.000` / `0.983` | `1.085` / `1.052` | `1.068` / `1.086` | `0.872` / `0.832` | `0.991` / `0.968` | `1.299` / `1.133` | `0.991` / `0.963` |

*(Selected 95% CIs on `wikidata` / `text` — `base` | `jcc32`: `C2L_u32_hlp` `wikidata` `[0.899, 0.928]` (`16/17`) | `[0.884, 0.911]` (`16/17`), `text` `[0.971, 1.023]` (`9/17`) | `[0.955, 1.004]` (`11/17`); `U2_2L_pdep_hlp` `wikidata` `[1.020, 1.078]` (`1/17`) | `[0.991, 1.043]` (`8/17`), `text` `[1.063, 1.150]` (`0/17`) | `[1.017, 1.082]` (`1/17`); `U3_2L_side_hlp` `wikidata` `[1.106, 1.135]` (`0/17`) | `[1.083, 1.119]` (`0/17`), `text` `[1.034, 1.072]` (`2/17`) | `[1.005, 1.047]` (`3/17`).)*

### 5.2 Matched `u8` `SymBuf` output — `base` vs `jcc32` (`n = 17`)

| Arm (vs `C0_single_u32_u8`) | `wikidata` `base` / `jcc32` | `text` `base` / `jcc32` | `runs` `base` / `jcc32` | `random` `base` / `jcc32` | `records` `base` / `jcc32` | `onebyte` `base` / `jcc32` | `pattern` `base` / `jcc32` |
|---|---:|---:|---:|---:|---:|---:|---:|
| **`C0_single_u32_u8`** (ms) | `61.14` / `60.31` | `13.45` / `12.57` | `0.193` / `0.185` | `31.35` / `31.37` | `38.05` / `38.45` | `0.001` / `0.001` | `0.018` / `0.019` |
| `C2L_u32_u8_hlp` | `0.923` / **`0.886`** | `1.022` / `1.007` | `0.993` / `1.033` | `0.779` / `0.778` | `0.936` / `0.941` | `1.039` / `1.090` | `0.922` / `0.935` |
| `U2_2L_u8_hlp` | `1.047` / `1.008` | `1.126` / `1.128` | `1.079` / `1.068` | `0.780` / `0.766` | `0.906` / `0.890` | `0.940` / `0.860` | `0.916` / `0.883` |
| `U3_2L_u8_hlp` | `1.115` / `1.082` | `1.073` / `1.063` | `1.125` / `1.126` | `0.757` / `0.740` | `0.889` / `0.877` | `1.097` / `1.061` | `0.984` / `0.954` |
| `H_2L_hybrid_u8_hlp` | `0.924` / `0.910` | `1.043` / `1.009` | `1.023` / `1.039` | `0.765` / `0.763` | `0.902` / `0.897` | `0.918` / `0.912` | `0.928` / `0.905` |

---

## 6. Reproducibility

From the repository root (with `lbzip2` installed for `examples/windows`):

```bash
# 1. Generate pinned corpora
mkdir -p target/u16-corpora
cargo run --release --example windows -- target/u16-corpora/windows
cp target/u16-corpora/windows/wikidata.bz2 target/u16-corpora/wikidata.bz2
cargo run --release --bin ab -- gen target/u16-corpora 4

# 2. Build & run base probe
PROBE=docs/notebook/2026-12-02-scanner-u16-two-lane/probe
cargo build --release --manifest-path "$PROBE/Cargo.toml"
cargo test --release --manifest-path "$PROBE/Cargo.toml"
"$PROBE/target/release/scanner-u16-two-lane-probe" census target/u16-corpora
"$PROBE/target/release/scanner-u16-two-lane-probe" verify target/u16-corpora
"$PROBE/target/release/scanner-u16-two-lane-probe" bench target/u16-corpora 17
"$PROBE/target/release/scanner-u16-two-lane-probe" bench_u8 target/u16-corpora 17

# 3. Build & run jcc32 probe
RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" \
  cargo build --release --manifest-path "$PROBE/Cargo.toml"
"$PROBE/target/release/scanner-u16-two-lane-probe" verify target/u16-corpora
"$PROBE/target/release/scanner-u16-two-lane-probe" bench target/u16-corpora 17
"$PROBE/target/release/scanner-u16-two-lane-probe" bench_u8 target/u16-corpora 17
```

*(Note: `U2K4_1L_pdep` and `U3_1L_side` also scored `0.880–0.919×` in single-lane on `!multi` uniform corpora `records`/`random` in both `base` and `jcc32`, where their 5-step single-symbol loop uses `12 KiB` `u16` tables and direct `dst[k] = (e >> sh) as u8` without the `batches!` `[u8; 20]` slice copy; that `!multi`-only single-lane observation is outside `scanner-two-lane-interleave`'s skewed-corpus scope and is recorded without opening a discretionary follow-on.)*
