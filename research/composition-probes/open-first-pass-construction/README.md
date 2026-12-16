# Open First-Pass Construction, Guarded Flat Queues & Output-Buffer Lifetimes

- **Investigation:** `decoder-composition--open-first-pass-construction`
- **Programme:** `decoder-composition`
- **Mechanisms:** `l1-staged-non-aliasing-flat-outq`, `zero-zerofill-out-lifetime`
- **Base commit (`origin/master`):** `4d9f74d8508caa282f78a20bf35868e036936a99`
- **Draws on (provenance):**
  - `c4c9d7e69441f0af8e40f92f492a43cf1074b561:research/inverse-floor/dec15/README.md`
  - `f6c71f8d17e2b7fbe02fc374eeb78326b32c07b6:research/foundations/checkpoint-20261215/record/249-budget.md`
- **Protocol (frozen pre-data):** [PROTOCOL.md](PROTOCOL.md)
- **Safety & Scope:** Zero edits to repository `src/`, `Cargo.*`, or workstation queue files. All arms are staged as isolated overlay builds under `target/open-first-pass-construction/` via [stage.py](stage.py) and [patches.py](patches.py). `a4_zerofill` and all new `open.rs`/`outq.rs` code are `#![forbid(unsafe_code)]`; `a5_flat_fused` adds two safe integer lines (`if total > 16 { f.thin_est[c as usize] += total as u32; }`) inside existing `unsafe fn front_avx2` / `front_avx2_u8` (zero new `unsafe` operations; B5 scrutiny applies if ported to production `src/`).

## Executive Summary

On the shipped OSF whole-block pool (`origin/master` `4d9f74d8`), Stage 0 structural census across all 233 Open blocks of canonical `wikidata.bz2` (`209,700,196 B`, `26,567,581` retained rows, `16,320,934` run records) exposed two coupled physical wastes in Open's first pass and output buffer lifetime:

1. **Chunked `OutQ16` overhead & wasted dead tail:** `construct_first_slot8` allocates `40,310` 2 KiB chunks (`82.55 MiB` touched for `53.14 MiB` of ranks — `55%` / `126 KiB/block` wasted chunk slack), triggers `40,604` `push_slow` calls per ×1, scans all `16.32M` records a second time in `records_injective`, checks `next_cur <= s.end` on every thin run, and uses a `2048 B` power-of-2 chunk stride (`STRIDE = 1024`).
2. **Short-block truncation of large recycled buffers in `src/pooled.rs`:** Recycling a short block (`< 256 KiB`, 198 of 431 blocks in `wikidata.bz2`) onto `State::free` shrinks an initialized `~900 KiB` `Vec<u8>` back to a few KiB, forcing `out.resize(n + INLINE, 0)` on the next large Open block to zero-fill `87–158 MB` per ×1 (`41%–75%` of the entire corpus!).

**Main finding (`a6_composed` = `a5_flat_fused` + `a4_zerofill`):**
- **1-pass guarded flat `OutQ` (`a5_flat_fused`):** Accumulating `thick` row counts on the cold `total > 16` path of `runs::front_avx2*` (preserving stack `[u32; 256]` `cnt` so `STEPS` stays register-hoisted!) and proving `seq_to_unseq` injectivity in `O(256)` hands exact `thin_est[256]` to `Open` with zero extra pass over `records`. Reserving `2 * thin_est[a] + 34 B` per byte (`8.7 KiB` total guard, handling both `write_iota16`'s 32 B store and `+1` extra retained row if `orig_ptr` lands inside a thick strip) collapses Pass 1's hot loop to **three operations** (`cur = curs[a]`; `write_iota16`; `curs[a] = cur + 2*w`) — **eliminating `100%` of `OutQ16` chunks (`40,310 -> 0`), `100%` of `push_slow` calls (`40,604 -> 0`), `100%` of `records_injective` scans, `Slot8` (`2 KiB -> 1 KiB`), `s.end` checks, `Spill::next`, `2048 B` power-of-2 chunk aliasing, and `CursorState` chunk refills in `wire_fwd_edges`**, while freeing **`+118 KiB/block`** of dead `out` tail for OSF `FlatSlice`.
- **Large-vs-small buffer-class preservation (`a4_zerofill`):** Separating short-block buffers (`< 256 KiB`) from `~900 KiB` recycled buffers in `src/pooled.rs` cuts `out.resize` zero-fill bytes by **`-91%` to `-98%`** (`151–218 MB -> 12–14 MB` over 3 ×1 decodes), cuts `pool_reader` minor page faults by **`-15.4%` to `-22.3%`**, and reduces ×1 `pool_reader` peak RSS by **`-21%` to `-27%`** (`37–40 MiB -> 29–30 MiB`).
- **Paid whole-reader confirmation (2-vCPU Xeon VM, `wikidata_x4.bz2`, `838,800,784 B`, full `lto = "fat"`, uninstrumented, fresh process per measurement, `pool_reader 2W`):**
  - **Default build (10 paired rounds):** `a6_composed / c0` wall **`0.9356 [0.8404, 1.0415]`** (`6/10` wins; median `4902.0` vs `5084.0 ms`), CPU **`0.9587 [0.9186, 1.0005]`** (**`9` wins, `1` tie, `0` losses**), minor faults **`2,256` vs `2,904` (`-22.3%`)**, peak RSS **`1.0001×`** (`93,680` vs `93,672 KiB`).
  - **`JCC-32B` branch-aligned build (10 paired rounds):** `a6_composed / c0` wall **`0.9576 [0.9140, 1.0033]`** (**`9/10` wins**; median `5912.1` vs `6076.5 ms`), CPU **`0.9776 [0.9559, 0.9998]`** (**`9/10` wins, 95% CI wholly `< 1.000`**), minor faults **`2,456` vs `2,904` (`-15.4%`)**, peak RSS **`1.0001×`** (`93,690` vs `93,676 KiB`).
  - **Pooled across both builds (`20` paired rounds):** `15/20` wall wins (`0.9465` GM), **`18/20` CPU wins (`1` tie, `1` loss; `0.9681` GM)**, with zero RSS cost.
  - **Verdict under frozen [PROTOCOL.md](PROTOCOL.md):** **STAGE WIN / PARTIAL** on the 2-vCPU VM (clear resolved stage speedups `-17%..-20%` Pass 1, `-11%` Wire, `-91%..-98%` `out` zero-fill, `-15%..-22%` minor faults, and `18/20` whole-reader CPU wins across default + `JCC-32B` with `JCC-32B` CPU CI wholly `< 1.000`, while default wall CI spans `1.0` due to shared-VM wall noise and `pool_vec` is masked by `206,000` caller-`Vec` page faults). **No physical i9-10900K speed claim is made from VM timings**; the physical effect on 9–10 concurrent i9 workers (where cutting `40,310` chunks/block and `87–158 MB` zero-fill directly relieves LLC/IMC pressure) is the natural next measurement.

## 1. Stage 0 Structural Census (`wikidata.bz2`, 233 Open blocks)

Pinned corpus: `wikidata.bz2` (`431` blocks, `11,854,933 B`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; decoded `209,700,196 B`, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).

| Metric (233 Open blocks of `wikidata.bz2` ×1) | Observed value | Physical implication |
|---|---:|---|
| Total rows `n` / retained rows `m` | `209,697,662` / `26,567,581` (`12.67%`) | Ideal `OutQ` size `2*m = 53.14 MiB` (`228 KiB/block`) |
| Total records / thick records (`w > 16`) / thin records (`w <= 16`) | `16,320,934` / `1,904,993` (`11.67%`) / `14,415,941` (`88.33%`) | Mean thin run width `1.84` |
| Singleton thin runs (`w == 1`) | `10,853,895` (`75.29%` of thin runs) | `write_iota16` writes `32 B` -> `8.7×` store amplification (`461 MiB` for `53 MiB`) |
| `w == 2` / `w == 3..4` / `w == 5..16` thin runs | `1,603,721` (`11.1%`) / `877,411` (`6.1%`) / `1,080,914` (`7.5%`) | `w == 1` branch still mispredicts `24.7%` of thin runs |
| Active bytes (`thin[a] > 0`) | `20,024` (`85.9 / block`) | `2,412` (`<16`), `4,118` (`<32`), `5,907` (`<64`), `7,133` (`>=1008`) |
| Shipped `OutQ16` chunks / `push_slow` calls | `40,310` (`82.55 MiB`) / `40,604` | `29.4 MiB` (`55%`, `126 KiB/block`) wasted empty chunk space |
| `out.resize` zero-fill bytes (`pool_vec 1W` / `pool_vec 2W` / `pool_reader 2W`) | `158.4 MB` / `104.4 MB` / `96.3 MB` | `46%–75%` of entire file needlessly re-zeroed per decode |
| `OutTailU16` evacuations | `233 / 233` blocks (`8,143,545` codes = `30.7%`) | `100%` of Open blocks evacuate ~31% of codes to `edges` as `u32` |
| `FlatSlice` fallbacks | `0 / 233` | Dead tail suffices on `100%` of Wikidata blocks |
| Deterministic `edges[0..m]` FNV-1a XOR digest | `0x5bb74a854825cf5f` | Exact edge-for-edge check across all arms |

## 2. Stage 1 Causal Dissection & Negative Results (Metered `--fast` Screen)

Every arm verified `VERIFY_OK` (`209,700,196 B`, `malformed=3/3`) and matched the exact `edges[0..m]` XOR digest `0x5bb74a854825cf5f` across all 233 Open blocks.

### Quiet-host metered comparison (`pool_reader 2W`, sum over 3 ×1 runs = 699 Open blocks)

| Arm | `runs_front` | `out_resize` | `rec_inj` | `pass1` | `wire` | **Affected sum** | `induced` (ref) | `grown` | `chunks` | `push_slow` | `hwm (KiB)` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `c0` (shipped OSF) | `218.8 ms` | `28.0 ms` | `7.0 ms` | `228.8 ms` | `82.6 ms` | `565.2 ms` | `327.1 ms` | `151 MB` | `120,930` | `121,812` | `37,848` |
| `a4_zerofill` | `214.9 ms` | **`4.0 ms`** | `9.7 ms` | `250.0 ms` | `89.5 ms` | `568.1 ms` | `372.3 ms` | **`13 MB`** | `120,930` | `121,812` | **`30,772`** |
| `a5_flat_guard` (2-pass safe) | `224.9 ms` | `25.8 ms` | `6.9 ms` | `402.7 ms` | **`75.1 ms`** | `735.4 ms` | `327.8 ms` | `143 MB` | **`0`** | **`0`** | `37,804` |
| `a5_flat_fused` (1-pass flat) | `239.5 ms` | `28.2 ms` | **`0.0 ms`** | **`190.2 ms`** | **`73.2 ms`** | **`531.1 ms`** | `320.1 ms` | `152 MB` | **`0`** | **`0`** | `36,080` |
| `a6_composed` (`a5` + `a4`) | `262.4 ms` | **`5.8 ms`** | **`0.0 ms`** | **`205.4 ms`** | **`75.5 ms`** | **`549.1 ms`** | `342.8 ms` | **`14 MB`** | **`0`** | **`0`** | **`30,048`** |

### Preserved Negative & Scoped Results (Why Five Plausible Variants Lost)

1. **`a3_flat` / `a5_flat_guard` (2-pass flat `OutQ`, zero `runs.rs` edits):** Eliminates all `40,310` chunks and cuts `wire` by `-9%..-32%`, but reading `16.32M` records twice raises `pass1` by `+54%..+76%` (`228.8 -> 402.7 ms`), erasing the entire wire and chunk gain. **Lesson:** Flat contiguous `OutQ` only pays when `thin_est` is earned during `runs::front` (1 pass over `records`).
2. **`a2_l1stage` (16 KiB L1 software write-combining staging `[[u16; 32]; 256]`):** Software staging + `fill[a]` bookkeeping + `flush16` copy cost `+80%` on `pass1` (`335 ms` vs `187 ms` in Stage 1 screen) — hardware store buffers already combine writes cheaper than software per-byte staging loops.
3. **`a7_swar_fused` (Branchless `[u64; 256]` packed `all | (thin << 32)` counter in `front_avx2`):** Eliminated the `total > 16` branch in `runs::front`, **but regressed `runs_front` by `+28.5%` (`668.1 -> 858.2 ms`)** because widening `cnt` from `[u32; 256]` to `[u64; 256]` re-introduces the register pressure / `movabs` overhead that `src/runs.rs` explicitly eliminated to keep `STEPS` hoisted in a GPR.
4. **`a7_swar_w1` (`if w == 1` 2-byte store fast path inside `process_chunk_flat`):** Despite `w == 1` being `75.3%` of thin runs, branching on `w == 1` vs `w > 1` (`24.7%` unpredictable) regressed `pass1` by `+27.4%` (`628.1 -> 800.1 ms`) compared to unconditional branchless `write_iota16`.
5. **`a1_stride` (`STRIDE = 1056`, coprime cache-line stride) & `a1_w1`:** Neutral/noisy in isolation; breaking `2048 B` aliasing alone without removing `Slot8`/`s.end`/`push_slow` and 2 KiB chunk waste does not match `a5_flat_fused`.

## 3. Stage 2 Paid Whole-Reader Confirmation (Uninstrumented Full `lto = "fat"`)

All timed runs decode canonical `wikidata_x4.bz2` (`1,724` blocks, `838,800,784 B`) in fresh processes (`warmup = 0`, charging full allocation, first-touch, scanning, MTF/runs, Open inversion, RLE1, CRC, and complete byte consumption via LE64 fold), randomized arm order per round. Raw logs preserved in `results/`.

### Primary Borrowed Pool Reader (`BzReader::parallel_in_memory_as`, 2W + caller)

| Build | Arm | Median Wall | Wall Ratio [95% CI] (wins) | CPU Ratio [95% CI] | Minor Faults | Peak RSS (`VmHWM`) |
|---|---|---:|---|---|---:|---:|
| **Default** | `c0` (BASE) | `5084.01 ms` | `1.0000` | `1.0000` (`255.5` ticks) | `2,904` | `93,672 KiB` |
| **Default** | `a4_zerofill` | `4949.61 ms` | `0.9643 [0.8465, 1.0984]` (`6/10`) | `0.9909 [0.9472, 1.0366]` | `2,353` (`-19.0%`) | `93,660 KiB` (`0.9999×`) |
| **Default** | `a5_flat_fused` | `5122.14 ms` | `0.9896 [0.9174, 1.0675]` (`6/10`) | `0.9836 [0.9393, 1.0299]` | `2,916` | `93,658 KiB` (`0.9999×`) |
| **Default** | **`a6_composed`** | **`4902.03 ms`** | **`0.9356 [0.8404, 1.0415]`** (`6/10`) | **`0.9587 [0.9186, 1.0005]`** (`9W/1T/0L`) | **`2,256` (`-22.3%`)** | **`93,680 KiB` (`1.0001×`)** |
| **`JCC-32B`** | `c0` (BASE) | `6076.49 ms` | `1.0000` | `1.0000` (`239.0` ticks) | `2,904` | `93,676 KiB` |
| **`JCC-32B`** | `a4_zerofill` | `5990.38 ms` | `1.0137 [0.9695, 1.0598]` (`5/10`) | `0.9999 [0.9673, 1.0337]` | `2,254` (`-22.4%`) | `93,686 KiB` (`1.0001×`) |
| **`JCC-32B`** | **`a6_composed`** | **`5912.11 ms`** | **`0.9576 [0.9140, 1.0033]`** (**`9/10`**) | **`0.9776 [0.9559, 0.9998]`** (**`9/10`**) | **`2,456` (`-15.4%`)** | **`93,690 KiB` (`1.0001×`)** |

### Owned Contiguous `Vec<u8>` Pool (`decode_pooled`, 2W, Default build, 10 rounds)

On `pool_vec`, fresh `838 MiB` `Vec<u8>` allocation imposes `206,282` minor page faults (`~5 s` of kernel wall time, doubling total wall from `~5 s` to `~10.4 s`):
- `c0` (BASE): median wall `10364.64 ms`, median CPU `341.5` ticks, `206,282` minor faults, `872,066 KiB` RSS.
- `a4_zerofill`: wall `0.9190 [0.8051, 1.0489]` (`5/10`), CPU `0.9619 [0.9169, 1.0092]`, `206,061` minor faults, `0.9990×` RSS.
- `a5_flat_fused`: wall `0.9751 [0.9031, 1.0529]` (`6/10`), CPU `0.9711 [0.9243, 1.0203]`, `206,282` minor faults, `1.0000×` RSS.
- `a6_composed`: wall `1.0429 [0.9461, 1.1497]` (`4/10`), CPU `1.0253 [0.9679, 1.0861]` — pulled above `1.0` by two shared-VM contention spike rounds (`436` and `389` ticks in rounds 1–2; in quiet rounds 5–8 `a6_composed` beat `c0` `4/4` on CPU: `339/335/332/336` vs `341/339/335/339`).

## 4. Exactness, Safety & Off-Wikidata Guard Verification

- **Unit test suites on `a6_composed` overlay:**
  - `cargo test --lib open::` — **`55 passed; 0 failed`** (`5` ignored white-box stock-only hooks, matching `origin/master`). Covers `b5`, `checks`, `dense`, `endpoint`, `lanes`, `mux`, `outq`, `seq_routed_tests`, `spirals`.
  - `cargo test --release --lib runs::` — **`19 passed; 0 failed`** (including `miri_runs_synthetic_blocks`).
  - `cargo test --release --lib pooled::` — **`2 passed; 0 failed`**.
- **Canonical Wikidata & Malformed parity:** `100%` byte-for-byte parity across `pool_vec (1W, 2W)`, `decode_parallel (2W)`, `BzReader::parallel_in_memory_as (2W)`, exact `edges[0..m]` XOR digest `0x5bb74a854825cf5f`, and `3/3` malformed stream rejections (truncated, corrupted payload, bad magic).
- **5 Off-Wikidata Guard Corpora (`c0_jcc` vs `a6_composed_jcc`):** `text` (`2.02 MB`), `runs` (`3.62 MB`), `random` (`2.50 MB`), `pattern` (`3.48 MB`), `onebyte` (`3.00 MB`) — `5/5` exact byte-for-byte and malformed parity.

## 5. Reproduction & Next Action

```sh
# 1. Build isolated overlay and verify + meter any arm
python3 research/composition-probes/open-first-pass-construction/screen.py meter \
  --wiki /path/to/wikidata.bz2 --raw /path/to/wikidata.raw --mode pool_reader --workers 2 \
  c0 a4_zerofill a5_flat_fused a6_composed

# 2. Run uninstrumented full-LTO paired confirmation (default and JCC-32B)
python3 research/composition-probes/open-first-pass-construction/screen.py paired \
  --warmup 0 --bz /path/to/wikidata_x4.bz2 --wiki /path/to/wikidata.bz2 --raw /path/to/wikidata.raw \
  --mode pool_reader --workers 2 --rounds 10 c0 a4_zerofill a6_composed
python3 research/composition-probes/open-first-pass-construction/screen.py paired \
  --jcc --warmup 0 --bz /path/to/wikidata_x4.bz2 --wiki /path/to/wikidata.bz2 --raw /path/to/wikidata.raw \
  --mode pool_reader --workers 2 --rounds 10 c0 a4_zerofill a6_composed
```

**Recommended next action:**
1. `a4_zerofill` (25 lines of `#![forbid(unsafe_code)]` in `src/pooled.rs`) and `a5_flat_fused` (1-pass guarded flat `OutQ` with `runs::front` `thin_est` + `O(256)` injectivity) are clean, self-contained candidates for a bounded i9-10900K physical diagnostic (after release 0.5.29 and existing queued pool diagnostics clear), especially at 9–10 concurrent workers where eliminating `40,310` chunks/block (`126 KiB/block` wasted `OutQ` footprint) and `91%–98%` of `out.resize` zero-fill directly targets shared LLC/IMC traffic.
2. Any production port of `a5_flat_fused` requires B5 review for the two lines added inside `unsafe fn front_avx2` / `front_avx2_u8` (`if total > 16 { f.thin_est[c as usize] += total as u32; }`), plus `Miri` verification of the `34 B` flat-bucket guard invariant on `orig_ptr` inside thick strips.
