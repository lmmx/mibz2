# Results: Fixed-Budget Linear Sequential Generators on Nonperiodic Residual BWT Output

- **Investigation:** `permutation-product-discovery--nonperiodic-linear-sequential-laws`
- **Mechanisms:** `fixed-budget-bitplane-lsm-residual`, `nonperiodic-gf256-and-modular-lsm-residual`
- **Pre-data protocol freeze:** commit `da9793abfb0be1fec0f3ec1f2c6c9b34bd00b876`, [`PROTOCOL.md`](PROTOCOL.md) (SHA-256 `7235294610cb5dd1938166f93c623dc2ace8becff8f5c25af1f08649bc5a49a3`)
- **Frozen Stage 2 implementation:** commit `3670eae97e142b4dff72e1eaca4c1401eb134626` (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` 7/7 PASS; zero edits to `src/`, root `Cargo.toml`, `frontier/atlas/catalog.json`, or `bench/workstation-queue.txt`)
- **Frozen binaries ([`data/binaries.sha256`](data/binaries.sha256)):**
  - `baseline` x86-64: `cf99362eb3c343e8d85b456881778716d6d04fe23c8e2c2bd25550ae42010c59`
  - `native` (`-C target-cpu=native`): `01d4f69bb6c39c36df23eb4806389ff68ff842fb1d7d7eb2d04e02216b229111`
- **Corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; `431` total blocks: `117` train `wikidata[0..117]`, `116` held-out `wikidata[117..233]` = `104,398,845` B / `13,525,480` Open edges, `198` nonadmitted blocks) + deterministic `guard_runs`, `guard_text`, `guard_random` (`24` blocks) + §5/§6 primitive LFSR positive-control witnesses ($d=12, 16$).
- **Hardware & timing:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned CPU 0 (`taskset -c 0`), `n = 7` interleaved rotating repeats, nanosecond thread CPU (`/proc/thread-self/schedstat` field 0) + monotonic wall time side-by-side. Raw data archive: [`data/MANIFEST.sha256`](data/MANIFEST.sha256).

---

## 1. Frozen Rule Dispositions

- **Rule 0 (Exactness, Positive-Control Witness & Detector Calibration): PASS (100%).**
  - Open-edge oracle (`LIMIT = 16`) matches `mibz2::bwt::OpenCells::invert_runs` and stored block CRC bit-for-bit on **`431/431` Wikidata blocks** (`209,700,196` B) and **`24/24` guard blocks** (`0` mismatches). Held-out edge count `13,525,480` (`7.72 B/edge`) and train edge count `13,042,101` (`8.07 B/edge`) replicate `open-selective-contraction/RESULTS.md` (`13.53 M` / `13.04 M`) identically.
  - Exhaustive Theorem 5 verification passes all 5 claims + Section 6 one-pass recogniser on $d=12, e=6, f=3$ ($N = 4{,}095$, $h_{12,6} = 65$, `63/63` distinct return words) and $d=16, e=8, f=4$ ($N = 65{,}535$, $h_{16,8} = 257$, `255/255` distinct return words).
  - Detector positive controls recover `64/64` binary LFSR windows (`l_lcm = 17, d_min = 17` due to constant-1 ASCII planes 4–5 contributing the exact $(x+1)$ factor), `64/64` 8-bitplane LFSR windows (`l_lcm = 16, d_min = 16`), `C2` sparse-exception LFSR (`exc = 2`), `GF(2^8)` primitive LFSR (`L = 4`), `Z/256Z` arithmetic ramp (`order = 2`), and reject pure periodic, transient+periodic, and multi-period superposition fixtures.
- **Rule 1 (Promotion to Held-Out Prebuilt Hybrid Consumer on Wikidata, $\ge 1.0\%$ Open edges): NOT MET (`0.00000%` across all classes).**
- **Rule 2 (Scoped Structural Obstruction on Real Wikidata Residual Output): DECISIVE REJECTION.**
  - Across held-out `wikidata[117..233]` (`13,525,480` Open edges across `104.40 MB`), **`0` windows and `0` Open edges (`0.00000%`)** survive as genuinely nonperiodic generators under EVERY frozen model (Class A $\mathbb{F}_2$ across all 6 scales `W64_B16..W1024_B64` + reverse order + post-RLE1 `unrle`, Class B $\mathbb{F}_{2^8}$, Class C1 $\mathbb{Z}/256\mathbb{Z}$, and Class C2 Pigeonhole sparse-exception $\mathbb{F}_2$). Identical `0.00000%` on train `wikidata[0..117]`, `wikidata_nonadmitted`, and all 3 guards.

---

## 2. Executable Positive-Control Witness: §5/§6 LFSR Kernel vs Open (`d = 16, N = 65,535`)

On the primitive $d=16$ LFSR cyclic BWT ($x^{16} + x^5 + x^3 + x^2 + 1$, $N = 65{,}535$ rows, `55,296` runs, max run width `2`, so `OpenCells` retains 100% = `65,535` rows at `1.000 B/edge`), the Section 6 fixed-batch observability-matrix kernel (`w = 64`, `J = (A^{-1})^{64}`, `O_64`) emits byte-exact output in `1024 × 65,535 B = 67.11 MB` per repeat (`n = 7` interleaved rotating repeats, CPU 0, all spreads `<= 1.24` VALID; note raw log header printed literal `256` from an earlier string while `iters = 1024` executed `67.11 MB`):

| Arm (footprint) | Baseline CPU med (`[min..max]`, spread) | Baseline MB/s | Native CPU med (`[min..max]`, spread) | Native MB/s | Speedup vs `bwt::walk` / `Open` |
|---|---:|---:|---:|---:|---:|
| Prebuilt `bwt::walk` (`TVector` `262 KiB`) | `395.06 ms` (`[383.9..414.9]`, `1.081`) | `170` | `383.85 ms` (`[383.5..399.2]`, `1.041`) | `175` | `1.00x` / — |
| Paid `ForcedOpenCells` (`build + emit`) | `505.10 ms` (`[489.4..519.2]`, `1.061`) | `133` | `496.44 ms` (`[494.0..515.6]`, `1.044`) | `135` | — / `1.00x` |
| Prebuilt §6 `matrix-160B` (`160 B`) | `47.99 ms` (`[47.4..52.0]`, `1.097`) | `1,398` | `51.97 ms` (`[48.0..59.5]`, `1.239`) | `1,291` | **`7.39–8.23x`** / **`9.55–10.52x`** |
| Prebuilt §6 `nibble-640B` (`640 B`) | `36.00 ms` (`[36.0..40.0]`, `1.111`) | `1,864` | `31.99 ms` (`[31.6..36.0]`, `1.137`) | `2,098` | **`10.97–12.00x`** / **`14.03–15.52x`** |
| Paid §6 `recog + compile + nibble-640B` | `261.45 ms` (`[252.5..268.1]`, `1.062`) | `257` | `235.90 ms` (`[235.8..244.0]`, `1.035`) | `284` | — / **`1.93–2.10x`** |

This establishes a verified prebuilt (and paid!) computational witness on the native linear-register domain (`0.48–0.54 ns/B`, `30.5–34.3 ns / 64B batch`, `1,638x` smaller table than `TVector`), proving that our detector and kernel machinery work cleanly and that the held-out failure below is a genuine structural property of real Wikidata columns.

---

## 3. Held-Out Screening (`wikidata_heldout[117..233]`, `116` Blocks, `104.40 MB`, `13,525,480` Open Edges)

| Frozen Model & Window Regime | Windows | Covered Open Edges | False Positives (`abs/per/evp/mul`) | Genuinely Nonperiodic Survivors (Win / Edges / % E) | Ho–Kalman $d_{\min} \le B$ |
|---|---:|---:|---:|---:|---:|
| `A_W64_B16` ($\mathbb{F}_2$, $B=16, P=32, V \ge 32$) | `803,203` | `13,524,530` | `0 / 0 / 0 / 0` | `0` / `0` / **`0.00000%`** | `0` |
| `A_W128_B32` ($\mathbb{F}_2$, $B=32, P=64, V \ge 64$) | `512,382` | `13,523,906` | `0 / 0 / 0 / 0` | `0` / `0` / **`0.00000%`** | `0` |
| `A_W192_B64` ($\mathbb{F}_2$, $B=64, P=128, V \ge 64$) | `370,683` | `13,523,389` | `0 / 0 / 0 / 0` | `0` / `0` / **`0.00000%`** | `0` |
| `A_W256_B64` ($\mathbb{F}_2$, $B=64, P=128, V \ge 128$) | `305,071` | `13,522,843` | `0 / 0 / 0 / 0` | `0` / `0` / **`0.00000%`** | `0` |
| `A_W512_B64` ($\mathbb{F}_2$, $B=64, P=128, V \ge 384$) | `172,615` | `13,520,426` | `0 / 0 / 0 / 0` | `0` / `0` / **`0.00000%`** | `0` |
| `A_W1024_B64` ($\mathbb{F}_2$, $B=64, P=128, V \ge 896$) | `93,835` | `13,516,639` | `0 / 0 / 0 / 0` | `0` / `0` / **`0.00000%`** | `0` |
| `A_W256_B64_REV` (reverse / LF order) | `305,071` | `13,522,843` | `0 / 0 / 0 / 0` | `0` / `0` / **`0.00000%`** | `0` |
| `POST_RLE1_W256_B64` (`unrle` JSON text) | `407,736` | — | `0` periodic | `0` / — / **`0.00000%`** | `0` |
| `B_GF256_W128` ($\mathbb{F}_{2^8}$, $L \le 8 = 64$ b) | `512,382` | `13,523,906` | `0 / 0 / 0 / 0` | `0` / `0` / **`0.00000%`** | `0` |
| `B_GF256_W256` ($\mathbb{F}_{2^8}$, $L \le 8 = 64$ b) | `305,071` | `13,522,843` | `0 / 0 / 0 / 0` | `0` / `0` / **`0.00000%`** | `0` |
| `C1_MOD256_W64` ($\mathbb{Z}/256\mathbb{Z}$, $\Delta^r \equiv 0$) | `803,203` | `13,524,530` | `0 / 0 / 0 / 0` | `0` / `0` / **`0.00000%`** | `0` |
| `C1_MOD256_W256` ($\mathbb{Z}/256\mathbb{Z}$, $\Delta^r \equiv 0$) | `305,071` | `13,522,843` | `0 / 0 / 0 / 0` | `0` / `0` / **`0.00000%`** | `0` |
| `C2_SPARSE_EXC_W256` ($L_{\mathrm{lcm}} \le 16$, $e \le 4$) | `290,238` | — | — | `0` seeds, `0` $e \le 4$ (**`0.00000%`**) | `0` |

**Residual Open Edge Stratification (`A_W256_B64` on held-out):** `[1,2)` B/edge: `3,488` win / `543,896` E (`0` surv); `[2,4)` B/edge: `49,774` win / `4,380,787` E (`0` surv); `[4,8)` B/edge: `101,987` win / `6,014,485` E (`0` surv); `[8,inf)` B/edge: `149,822` win / `2,583,675` E (`0` surv). Periodicity census across all `305,071` held-out `W256` windows: `14,833` `AlreadyAbsorbedOpen` ($\le 2$ Open edges), `0` `PeriodicShort`, `0` `EventuallyPeriodicShort`, `0` `MultiPeriodSuperposition`, `290,238` `GenuinelyNonperiodic`.

---

## 4. Untruncated Linear-Complexity Profile: Exact Match to Rueppel's Random Distribution

Across `n = 72,559` sampled nonperiodic held-out `W256` windows (length `256` for $\mathbb{F}_2$, length `128` for $\mathbb{F}_{2^8}$), compared against `wikidata_train`, `guard_text`, `guard_runs`, and `guard_random` (theoretical Rueppel expectation for i.i.d. uniform binary bits of length `256`: $\mathbb{E}[L]/128 = 1 + \frac{2/9}{128} = 1.001736$):

| Corpus (`n` sampled) | $\mathbb{F}_2$ mean $L_k / 128$ (`b0..b7`) | $\mathbb{F}_2$ `max_plane_L / 128` (`min / p50 / max`) | `max_plane_L < 128` | Single-plane nonper $L_k \le 64$ | $\mathbb{F}_{2^8}$ $L/64$ (`mean / min / p50`) |
|---|---|---|---:|---|---|
| **`wikidata_heldout`** (`72,559`) | `1.0018, 1.0017, 1.0018, 1.0019, 1.0018, 1.0027, 1.0014, 0.0000` | `1.0000 (128) / 1.0078 / 1.9922` | **`0 / 72,559`** | `[0,0,1,1,0,3,2,0]` (`0.0014%`) | `1.0001 / 1.0000 (64) / 1.0000` |
| `wikidata_train` (`69,972`) | `1.0018, 1.0016, 1.0018, 1.0018, 1.0015, 1.0024, 1.0013, 0.0000` | `1.0000 (128) / 1.0078 / 1.7969` | `0 / 69,972` | `[0,0,0,0,0,1,0,0]` (`0.0002%`) | `1.0001 / 0.9844 (63) / 1.0000` |
| `guard_text` (`1,216`) | `1.0017, 1.0017, 1.0018, 1.0020, 0.7227, 0.7209, 0.7162, 0.0000` | `1.0000 (128) / 1.0078 / 1.2969` | `0 / 1,216` | `[0,0,0,0,0,0,0,0]` | `1.0001 / 1.0000 (64) / 1.0000` |
| `guard_runs` (`6,073`) | `1.0016, 1.0015, 1.0014, 1.0016, 1.0017, 0.0078, 0.0078, 0.0000` | `0.9922 (127) / 1.0078 / 1.0625` | `1 / 6,073` | `[0,0,0,0,0,0,0,0]` | `1.0001 / 1.0000 (64) / 1.0000` |
| `guard_random` (`3,120`) | `1.0019, 1.0019, 1.0019, 1.0019, 1.0016, 1.0016, 1.0016, 1.0018` | `1.0000 (128) / 1.0156 / 1.0547` | `0 / 3,120` | `[0,0,0,0,0,0,0,0]` | `1.0000 / 1.0000 (64) / 1.0000` |

**Causal takeaway:** Real Wikidata BWT residual output is 7-bit ASCII (`b7 = 0`), yet across ALL 7 active bit-planes (`b0..b6`) and in $\mathbb{F}_{2^8}$, its empirical linear complexity is **indistinguishable from i.i.d. uniform random bits** (`1.0014..1.0027` vs Rueppel `1.001736`; `100.000%` of sampled held-out windows have `max_plane_L >= 128` and `L_{GF256} >= 64`). Even synthetic fixed-record `guard_text` only depresses upper ASCII class bits (`b4..b6 ~ 0.72`), leaving digit/data bits (`b0..b3`) at `1.0018`; real Wikidata's variable-length labels and claims eliminate even that upper-bit regularity. Meanwhile, every long low-period repeat in Wikidata is already collapsed by `OpenCells` (`14,833` `AlreadyAbsorbedOpen` windows on held-out). Therefore, fixed-budget linear sequential generators over $\mathbb{F}_2$, $\mathbb{F}_{2^8}$, and $\mathbb{Z}/256\mathbb{Z}$ (including local `64 B` windows, reverse/LF order, post-RLE1 bytes, and sparse-exception $\le 4$ B variants) are **decisively ruled out** as a fast path for real Wikidata BWT residual output.
