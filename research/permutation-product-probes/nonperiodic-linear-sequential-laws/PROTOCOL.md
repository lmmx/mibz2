# Investigation Protocol: Fixed-Budget Linear Sequential Generators on Nonperiodic Residual BWT Output

- **Investigation:** `permutation-product-discovery--nonperiodic-linear-sequential-laws`
- **Mechanisms:** `fixed-budget-bitplane-lsm-residual`, `nonperiodic-gf256-and-modular-lsm-residual`
- **Base `origin/master`:** `b151185a7494a935f59d5e22703fdc827b0db120`
- **Checkpoint branch:** `probe/nonperiodic-linear-sequential-laws`
- **Draws on (provenance only):**
  - `docs/journal/2026-12-05-algebra-of-computational-structures/standardisation-and-first-return-induction-synthesis.md@b151185a7494a935f59d5e22703fdc827b0db120` (§5, §6, §7.1, §7.3)
  - `docs/journal/2026-12-05-algebra-of-computational-structures/first-return-induction-synthesis-reviews.md@b151185a7494a935f59d5e22703fdc827b0db120` (non-periodicity filter, local-law & exception-bounded critiques)
  - `docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis.md@b151185a7494a935f59d5e22703fdc827b0db120` (§10 computational contract, §12 Open-edge credit & no-split accounting)
  - `frontier/atlas/products/2026-12-02-affine-repeat-absorption.md@b151185a7494a935f59d5e22703fdc827b0db120`
  - `research/composition-probes/open-selective-contraction/RESULTS.md@b151185a7494a935f59d5e22703fdc827b0db120` (frozen train/held-out Wikidata split and residual Open visit anatomy)
- **Safety & Scope Invariants:** `#![forbid(unsafe_code)]`; standalone probe under `research/permutation-product-probes/nonperiodic-linear-sequential-laws/`; zero edits to `src/`, root `Cargo.toml`, `frontier/atlas/catalog.json`, or `bench/workstation-queue.txt`; no workstation queue or spending changes.
- **Finite Effort Budget:** 1.5 active hours within the 2-hour lease (`2026-12-06T17:06:55Z`).

---

## 1. Frozen Research Question & Mathematical Contract

### Question
After strictly excluding short-period repeats, eventually periodic repeats, and arcs already absorbed by `OpenCells` (`LIMIT = 16`) or `affine-repeat-absorption`, do fixed-budget linear sequential generators:
- **Class A (§7.1 canonical $\mathbb{F}_2$ 8-bitplane LSM):** state budget $B \in \{16, 32, 64\}$ bits, 1-byte clock, requiring both per-plane linear complexity $L_k \le B$, common annihilating polynomial degree $L_{\mathrm{lcm}} = \deg(\operatorname{lcm}_{k=0..7} f_k) \le B$, and exact Ho–Kalman minimal joint state dimension $d_{\min} = \operatorname{rank}_{\mathbb{F}_2} H(Y) \le B$,
- **Class B ($\mathbb{F}_{2^8}$ byte-field LSM):** state budget $L_{\mathrm{byte}} \le 8$ bytes ($64$ bits) over $\mathbb{F}_{2^8} = \mathbb{F}_2[z]/(z^8 + z^4 + z^3 + z + 1)$,
- **Class C1 ($\mathbb{Z}/256\mathbb{Z}$ arithmetic finite-difference / affine-ramp laws):** order $r \in \{1, 2, 3, 4\}$ with $\Delta^r y_t \equiv 0 \pmod{256}$ on nonperiodic windows,
- **Class C2 (sparse-exception $\mathbb{F}_2$ bitplane LSM via Pigeonhole sub-block seeding):** degree $L_{\mathrm{lcm}} \le 16$ with $\le e \in \{1, 2, 4\}$ isolated byte exceptions per $256$-byte window,

cover enough genuinely nonperiodic residual Open edge work on held-out Wikidata (`wikidata[117..233]`) to yield an exact prebuilt witness that repays entry, membership/phase, emission, exit, and coordinate-adaptation costs — or do real BWT residual columns exhibit a sharp linear-complexity obstruction?

### Exact Semantics & Accounting Contract
1. **Oracle Open-Edge Decomposition:** On every block $(L, n, p)$, construct the exact production `OpenCells` retained set $V = \{x \in [0, n) : \text{max\_L\_run\_width}(x) \le 16\} \cup \{p\}$ and its exact first-return walk $e_0, \dots, e_{E-1}$, where edge $e_t$ maps $v_t \mapsto v_{t+1} \in V$ and emits word $w_t \in \Sigma^+$ of length $\ell_t \ge 1$ ($\sum \ell_t = n$). Verify byte-for-byte identity against `mibz2::bwt::OpenCells::invert_runs` and stored block CRC across all `431/431` Wikidata blocks.
2. **Open-Edge-Aligned Windows (No Uncharged Mid-Word Splits):** Partition each block's Open walk into consecutive non-overlapping windows aligned strictly to Open-edge boundaries: starting at edge $t_0$, accumulate whole edges until byte length $\ge M$ (truncating the final block-tail window only if $< M$). Every candidate window $W$ is an exact concatenation of whole Open edges $e_{t_0} \cdots e_{t_1 - 1}$, so replacing $W$ replaces exactly $E(W) = t_1 - t_0$ Open edges without mid-word split or splice costs.
3. **Window Regimes (Frozen Pre-Data):**
   - **Canonical §7.1 ($B = 64$ bits):**
     - `W192_B64`: target $M = 192$ B, fit prefix $P = 128$ B, out-of-sample exact verification suffix $V = |W| - P \ge 64$ B ($\ge 512$ unseen bits).
     - `W256_B64`: target $M = 256$ B, fit prefix $P = 128$ B, verify suffix $V \ge 128$ B.
     - `W512_B64`: target $M = 512$ B, fit prefix $P = 128$ B, verify suffix $V \ge 384$ B.
     - `W1024_B64`: target $M = 1024$ B, fit prefix $P = 128$ B, verify suffix $V \ge 896$ B.
   - **Local-law finer scales (testing Dot's local-law critique):**
     - `W64_B16`: $B = 16$ bits, target $M = 64$ B, fit prefix $P = 32$ B, verify suffix $V \ge 32$ B ($\ge 256$ unseen bits).
     - `W128_B32`: $B = 32$ bits, target $M = 128$ B, fit prefix $P = 64$ B, verify suffix $V \ge 64$ B ($\ge 512$ unseen bits).
   - **Reverse-order (LF-order) sanity check** on `W256_B64` (to ensure non-invertible transients in forward order do not hide reverse-order recurrences).
   - **Residual-sector stratification:** Report both all windows and stratified by Open edge density:
     - *Expensive residual*: mean $\le 4.0$ B/Open-edge ($E(W) \ge |W|/4$), further split into `[1, 2)` and `[2, 4)` B/edge;
     - *Moderate*: `[4, 8)` B/edge;
     - *Absorbed/thick*: $\ge 8$ B/edge.
4. **Strict Non-Periodicity & Repeat-Absorption Exclusion (Zero False Credit):**
   Every window $W$ of length $L_W$ passing an algebraic fit + exact suffix verification is classified deterministically into mutually exclusive buckets:
   - `ALREADY_ABSORBED_OPEN`: $E(W) \le 2$ (Open already emits $W$ in 1–2 edges). **0 credit.**
   - `PERIODIC_SHORT`: minimal exact byte period $p_{\min}(W) \le B$ (or $p_{\min}(W) \le L_W / 2$). **0 credit.**
   - `EVENTUALLY_PERIODIC_SHORT`: exists transient $t_0 \in [0, L_W/2]$ and period $p \in [1, \min(B, (L_W - t_0)/2)]$ such that $W[t] = W[t - p]$ for all $t \in [t_0 + p, L_W)$. **0 credit.**
   - `MULTI_PERIOD_SUPERPOSITION`: fails the two byte-period tests above, yet **every** individual bit-plane $k \in \{0..7\}$ is periodic or eventually periodic with period $p_k \le B$ (so only the byte-level LCM period exceeds $B$). **Reported separately; 0 credit as nonperiodic generator.**
   - `GENUINELY_NONPERIODIC_SURVIVOR`: fails all periodicity and Open-absorption exclusions above AND verifies identically on all $V$ unseen suffix bytes under the frozen model. **Full Open-edge credit $E(W)$ (counted both raw and net of entry/exit boundary cost).**
5. **Full Linear-Complexity Profile:** On every window of `W256_B64` (and `W128_B32`), also compute the **untruncated** Berlekamp–Massey linear complexity $L_k$ for all 8 bit-planes (over $\mathbb{F}_2$) and $L_{\mathbb{F}_{2^8}}$ (over $\mathbb{F}_{2^8}$), reporting the empirical mean and quantiles of normalized linear complexity $L / (|W|/2)$ against the Rueppel random-bit benchmark ($\approx 1.000$) and the §5 LFSR positive witness ($\ll 1$).

---

## 2. Frozen Corpora, Positive Control Witness, and Splits

1. **Positive Control Witness (§5 Theorem Primitive LFSR Cyclic BWT):**
   - Primitive polynomials over $\mathbb{F}_2$: $d = 12$ ($x^{12} + x^6 + x^4 + x + 1$, $N = 4{,}095$, nested divisors $e = 6, f = 3$) and $d = 16$ ($x^{16} + x^5 + x^3 + x^2 + 1$, $N = 65{,}535$, nested divisors $e = 8, f = 4$).
   - Verify all 5 claims of the §5 Theorem exhaustively on both $d=12$ and $d=16$.
   - Build both the 1-bit binary LFSR BWT column (`L[i] = b(i+1)`) and an 8-bitplane LFSR byte stream (`d = 16`, 8 distinct linear functionals of the same 16-bit register), plus a GF($2^8$) primitive LFSR (`L_byte = 4`, 32-bit state) and a mod-256 nonperiodic ramp.
   - Verify `100%` recovery as `GENUINELY_NONPERIODIC_SURVIVOR` by our exact detector suite.
   - Compile the §6 fixed-batch observability-matrix emitter (`w = 64`, `J = A^64`, `O_64`: 160 bytes of coefficients) and benchmark prebuilt consumption vs `mibz2::bwt::OpenCells` (and `bwt::walk`) on the $d = 16$ LFSR BWT (`N = 65,535`) to establish both an executable positive witness and the exact per-excursion overhead floor (entry/guard/register-load/exit).
2. **Real Corpus (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`):**
   - `431` total blocks; `233` admitted Open blocks (`rec_len * 64 >= n && rec_len * 100 < n * 21 && n <= 900_000`).
   - **Train split:** `wikidata[0..117]` (`117` Open blocks) — used for initial sanity verification and model audit.
   - **Held-out confirmation split:** `wikidata[117..233]` (`116` Open blocks, `104,398,845` B, `13.53 M` Open edges) — evaluated ONLY on the frozen binary after protocol freeze.
   - **All-431 secondary check:** also report non-admitted blocks separately for completeness without mixing into the held-out Open split.
3. **Deterministic Guard Corpora (same generators as `open-selective-contraction`):**
   - `guard_runs` (`8 × 200,000` B), `guard_text` (`8 × 40,000` B), `guard_random` (`8 × 100,000` B).

---

## 3. Frozen Pass / Promotion / Scoped Obstruction Rules (Pre-Data)

- **Rule 0 (Exactness & Detector Calibration):**
  - `0` byte/CRC mismatches across all `431/431` Wikidata blocks and `24/24` guard blocks against `mibz2::bwt::OpenCells::invert_runs`.
  - `100%` pass on all §5 Theorem checks ($d=12, 16$) and synthetic unit tests (periodic, transient+periodic, multi-period superposition, LFSR, $\mathbb{F}_{2^8}$ LFSR, $\mathbb{Z}/256\mathbb{Z}$ ramps, sparse-exception LFSR, random).
  - `100%` exact recovery of the §5 LFSR positive control witness as `GENUINELY_NONPERIODIC_SURVIVOR` and byte-identical emission by the §6 observability-matrix kernel.
- **Rule 1 (Promotion to Held-Out Prebuilt Hybrid Consumer Benchmark — §7.3 Stage 1):**
  - If ANY frozen class (A, B, C1, or C2) achieves **$\ge 1.0\%$ of total held-out Open edge work** ($\ge 135{,}000$ Open edges) in verified `GENUINELY_NONPERIODIC_SURVIVOR` windows with mean $\ge 4.0$ replaced Open edges per excursion (net of entry/exit boundary cost), implement and benchmark a prebuilt oracle-supplied hybrid `OpenCells + LSM` consumer on held-out `wikidata[117..233]` against matched `OpenCells` (`taskset -c 0`, `n = 7` interleaved rotating repeats, thread CPU + wall time, warm + 64 MiB cold flush, baseline + native + JCC-32B, `VALID` iff control spread `max/min <= 1.25`).
- **Rule 2 (Scoped Structural Obstruction — Rejection Criterion):**
  - If EVERY frozen class covers **$< 1.0\%$ of held-out Open edge work** in `GENUINELY_NONPERIODIC_SURVIVOR` windows (or fails to repay even oracle-free entry/membership/phase/emission/exit costs measured from the §6 kernel microbenchmark), **reject fixed-budget linear sequential generators (Classes A, B, C1, C2) for real Wikidata residual Open output**, and record an immutable scoped structural obstruction receipt in `frontier/atlas/products/2026-12-06-nonperiodic-linear-sequential-laws.md` reporting:
    1. Exact held-out coverage by class, window scale, residual density bucket, and periodicity category (quantifying periodic false positives separately from genuine nonperiodic survivors);
    2. Full normalized linear-complexity distributions ($L_k / (|W|/2)$ and $L_{\mathbb{F}_{2^8}} / (|W|/2)$) across held-out Wikidata, guards, and the §5 LFSR witness;
    3. Executed §5/§6 positive-control witness timings and exact entry/exit/emission cost floor proving the separation between linear-register BWT columns and real Wikidata columns.
