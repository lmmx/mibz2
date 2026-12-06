# Nonperiodic Fixed-Budget Linear Sequential Laws on Real BWT Columns

- **Target / Lever IDs:** `fixed-budget-bitplane-lsm-residual`, `nonperiodic-gf256-and-modular-lsm-residual`
- **Programme / Investigation:** `permutation-product-discovery--nonperiodic-linear-sequential-laws`
- **Disposition:** **SCOPED STRUCTURAL OBSTRUCTION (STOP)** for fixed-budget linear sequential generators on real Wikidata residual Open output (`0 / 13,525,480 = 0.00000%` Open edges across all frozen $\mathbb{F}_2$, $\mathbb{F}_{2^8}$, $\mathbb{Z}/256\mathbb{Z}$, and sparse-exception models), paired with an **EXECUTABLE POSITIVE-CONTROL WITNESS** for the §5/§6 primitive LFSR observability-matrix kernel on its native linear domain (`10.97–12.00x` prebuilt vs `bwt::walk`, `1.93–2.10x` paid vs `ForcedOpenCells`, `0` edits to production `src/` or `catalog.json`).
- **Source & Implementation Pins:**
  - Base `origin/master`: `b151185a7494a935f59d5e22703fdc827b0db120`
  - Pre-data protocol freeze: `da9793abfb0be1fec0f3ec1f2c6c9b34bd00b876` (`research/permutation-product-probes/nonperiodic-linear-sequential-laws/PROTOCOL.md`, SHA-256 `7235294610cb5dd1938166f93c623dc2ace8becff8f5c25af1f08649bc5a49a3`)
  - Frozen Stage 2 implementation: `3670eae97e142b4dff72e1eaca4c1401eb134626` (`#![forbid(unsafe_code)]`, 7/7 release unit tests PASS, `clippy -- -D warnings` PASS)
  - Frozen binaries (`data/binaries.sha256`): baseline `cf99362eb3c343e8d85b456881778716d6d04fe23c8e2c2bd25550ae42010c59`, native `01d4f69bb6c39c36df23eb4806389ff68ff842fb1d7d7eb2d04e02216b229111`
- **Input Manifest:**
  - `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; `431` blocks: `117` train `wikidata[0..117]`, `116` held-out `wikidata[117..233]` = `104,398,845` B / `13,525,480` Open edges, `198` nonadmitted blocks)
  - Deterministic guards: `guard_runs` (`8 × 200 KB`), `guard_text` (`8 × 40 KB`), `guard_random` (`8 × 100 KB`)
  - Synthetic §5/§6 positive controls: primitive LFSR cyclic BWTs $d=12$ ($x^{12}+x^6+x^4+x+1$, $N=4{,}095$) and $d=16$ ($x^{16}+x^5+x^3+x^2+1$, $N=65{,}535$)
- **Evidence Path:** `research/permutation-product-probes/nonperiodic-linear-sequential-laws/` (`PROTOCOL.md`, `RESULTS.md`, `findings.tsv`, `data/MANIFEST.sha256`, `data/stage0_witness_baseline.txt`, `data/stage0_witness_native.txt`, `data/screen_all_and_guards.txt`)

## Exact Operation, Coordinates, Labels, and Exclusion Contract

This investigation executes the unfinished experimental programme from `standardisation-and-first-return-induction-synthesis.md` §5–§7.1 and its reviews (`first-return-induction-synthesis-reviews.md`, `reconstruction-laws-synthesis-reviews.md`) under the Open-edge credit contract of `compatible-cuts-and-equivariant-clocks-synthesis.md` §10/§12:

1. **Oracle Open-Edge Coordinates:** For each block $(L, n, p)$, trace exact `OpenCells` (`LIMIT = 16`) first returns on $V = \{x : \text{max\_L\_run\_width}(x) \le 16\} \cup \{p\}$, recording exact Open edges $(v_t, o_t, \ell_t)$ and verifying byte-for-byte identity against `mibz2::bwt::OpenCells::invert_runs` and stored CRC (`431/431` Wikidata + `24/24` guards exact).
2. **Zero-Split Window Partition:** Partition each block's Open walk into consecutive non-overlapping Open-edge-aligned windows (target $M \in \{64, 128, 192, 256, 512, 1024\}$ B) so every candidate replaces whole Open edges with zero uncharged mid-word splits.
3. **Strict Non-Periodicity & Repeat-Absorption Exclusion:** Zero credit for windows with $\le 2$ Open edges (`AlreadyAbsorbedOpen`), minimal exact period $p_{\min} \le B$ or $\le |W|/2$ (`PeriodicShort`), transient+periodic with $t_0 \le |W|/2, p \le \min(B, (|W|-t_0)/2)$ (`EventuallyPeriodicShort`), or every bit-plane individually periodic/eventually-periodic with $p_k \le B$ (`MultiPeriodSuperposition`).
4. **Frozen Linear Sequential Classes:**
   - **Class A ($\mathbb{F}_2$ 8-bitplane LSM):** Bit-packed Berlekamp–Massey on 8 byte bit-planes ($B \in \{16, 32, 64\}$ bits, fit prefix $P = 2B$, unseen exact verification suffix $V \ge 32..896$ B), requiring common annihilating polynomial degree $L_{\mathrm{lcm}} = \deg(\operatorname{lcm}_k m_k) \le B$, verified exact suffix, and Ho–Kalman block-Hankel minimal joint state dimension $d_{\min} \le B$; tested in forward order, reverse/LF order, and on post-RLE1 `unrle` JSON text.
   - **Class B ($\mathbb{F}_{2^8}$ byte-field LSM):** Berlekamp–Massey over $\mathbb{F}_2[z]/(z^8+z^4+z^3+z+1)$ with $L_{\mathrm{byte}} \le 8$ bytes ($64$ bits), $P = 16$ B, unseen exact verification suffix $V \ge 112..240$ B.
   - **Class C1 ($\mathbb{Z}/256\mathbb{Z}$ modular finite differences):** $\Delta^r y_t \equiv 0 \pmod{256}$ for $r \in \{1, 2, 3, 4\}$.
   - **Class C2 (Sparse-exception $\mathbb{F}_2$ LSM):** Pigeonhole 64B sub-block seeding ($B=16$, fit 32B, verify 32B) propagated bidirectionally across nonperiodic `W256` windows, counting exact byte exceptions $e \in \{0, \le 1, \le 2, \le 4\}$.

## Positive-Control Witness (§5/§6 LFSR Kernel — Prebuilt & Paid Timings)

Exhaustive Theorem 5 checks passed all 5 claims + Section 6 one-pass recogniser for $d=12, e=6, f=3$ and $d=16, e=8, f=4$. Detector positive controls passed `100%` (`64/64` binary LFSR with exact $L_{\mathrm{lcm}} = d_{\min} = 17$ due to constant-1 ASCII planes 4–5, `64/64` 8-bitplane LFSR with $L_{\mathrm{lcm}} = d_{\min} = 16$, `C2` 2-exception LFSR, $\mathbb{F}_{2^8}$ LFSR, $\mathbb{Z}/256\mathbb{Z}$ ramp).

Measured on 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2), `taskset -c 0`, `n = 7` interleaved rotating repeats, `1024 × 65,535 B = 67.11 MB` per repeat (all spreads `1.035..1.239` VALID):

- Prebuilt `bwt::walk` (`TVector` `262 KiB`): `395.06 ms` base (`170 MB/s`) / `383.85 ms` native (`175 MB/s`)
- Paid `ForcedOpenCells` (`build + emit`, `65,535` Open edges at `1.000 B/edge`): `505.10 ms` base (`133 MB/s`) / `496.44 ms` native (`135 MB/s`)
- **Prebuilt §6 `matrix-160B` (`160 B` coefficients, `1,638x` smaller than `TVector`):** `47.99 ms` base (`1,398 MB/s`, **`8.23x`** vs `walk`) / `51.97 ms` native (`1,291 MB/s`, **`7.39x`** vs `walk`)
- **Prebuilt §6 `nibble-640B` (`640 B` tables):** `36.00 ms` base (`1,864 MB/s`, **`10.97x`** vs `walk`, **`14.03x`** vs `Open`) / `31.99 ms` native (`2,098 MB/s`, **`12.00x`** vs `walk`, **`15.52x`** vs `Open`; `0.48–0.54 ns/B`, `30.5–34.3 ns / 64B batch`)
- **Paid §6 `recognise + compile + nibble-640B` (zero permutation table):** `261.45 ms` base (`257 MB/s`, **`1.93x`** vs paid `Open`) / `235.90 ms` native (`284 MB/s`, **`2.10x`** vs paid `Open`)

## Held-Out Real-Column Obstruction (`wikidata_heldout[117..233]`)

- **Coverage:** **`0 / 13,525,480` Open edges (`0.00000%`)** genuinely nonperiodic survivors across ALL 13 frozen class/scale configurations (`A_W64_B16` through `A_W1024_B64`, `A_W256_B64_REV`, `POST_RLE1_W256_B64`, `B_GF256_W128`, `B_GF256_W256`, `C1_MOD256_W64`, `C1_MOD256_W256`, `C2_SPARSE_EXC_W256`), replicated identically (`0.00000%`) on `wikidata_train[0..117]` (`13,042,101` E), `wikidata_nonadmitted` (`8,800` E), and all 3 guards (`guard_runs`, `guard_text`, `guard_random`).
- **Untruncated Linear Complexity Profile (`n = 72,559` sampled nonperiodic held-out `W256` windows):**
  - $\mathbb{F}_2$ per-bitplane mean $L_k / 128$: `b0=1.0018, b1=1.0017, b2=1.0018, b3=1.0019, b4=1.0018, b5=1.0027, b6=1.0014, b7=0.0000` — matching Rueppel's i.i.d. uniform binary expectation $1 + \frac{2/9}{128} = 1.001736$ across all 7 active ASCII bit-planes!
  - `max_plane_L / 128`: `min = 1.0000 (L = 128)`, `p50 = 1.0078`, `p90 = 1.0234` — **`72,559 / 72,559` (`100.000%`)** of sampled held-out windows have `max_plane_L >= 128`. Even checking each bit-plane independently yields only `7 / 507,913` (`0.0014%`) single-plane hits.
  - $\mathbb{F}_{2^8}$ byte-field $L / 64$ (len `128`): `mean = 1.0001`, **`min = 1.0000 (L = 64)`** (`72,559 / 72,559` at full complexity).
  - Contrast with synthetic fixed-width `guard_text`: fixed record lengths depress upper ASCII bits `b4..b6` to `0.72`, leaving digit bits `b0..b3` at `1.0018`; real Wikidata's variable-length labels/claims push `b4..b6` back to `1.0018`. Meanwhile `OpenCells` already absorbs `14,833` held-out `W256` windows into $\le 2$ edges.

## Scope, Assumptions Escapable, and Next Question

- **What is ruled out:** Any fast path on real Wikidata BWT residual output relying on fixed-budget ($\le 64$-bit state) $\mathbb{F}_2$ bit-plane, $\mathbb{F}_{2^8}$ byte-field, $\mathbb{Z}/256\mathbb{Z}$ finite-difference, or $\le 4$-exception local linear sequential recurrences with a 1-byte clock — whether pre-RLE1 or post-RLE1, forward or LF order.
- **What assumptions remain outside this obstruction:** Nonlinear state machines, variable-clock / token-level structural grammars (e.g. JSON schema / dictionary / derived-BWT context sections), or context-readable clocks paired with non-linear field emitters (being investigated separately by `context-clock-numeric-induction`).
- **Smallest distinct next question:** Since Wikidata's `13.53 M` residual Open edges have Rueppel-random linear complexity at byte/bitplane granularity (`0%` linear sequential coverage) and `62.7%` live in unique thin-run `U_1` bytes (`open-selective-contraction/RESULTS.md`), any algebraic shortcut over real residual edges must either operate in **non-byte/contextual coordinates** (e.g., variable-length token/grammar or derived-BWT context sections) or attack the **memory-latency / working-set cost per retained Open edge** directly rather than seeking compact byte-level linear recurrences.
