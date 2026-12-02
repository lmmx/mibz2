# Investigation: `decoder-composition--iterated-open-contraction`

- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Investigation ID:** `decoder-composition--iterated-open-contraction`
- **Mechanism:** `iterated-open-strip-contraction`
- **Base commit (`origin/master`):** `2f59b48b0020f68502809790d4c103fb0528069e`
- **Draws on (provenance):**
  - `src/open.rs@2f59b48b0020f68502809790d4c103fb0528069e`
  - `frontier/atlas/products/2026-12-01-labelled-band-composition.md@2f59b48b0020f68502809790d4c103fb0528069e`
  - `docs/notebook/2026-12-02-explore-open-limit-landscape/README.md@2f59b48b0020f68502809790d4c103fb0528069e`
  - `docs/notebook/2026-12-02-explore-open-work-anatomy/README.md@2f59b48b0020f68502809790d4c103fb0528069e`
- **Safety:** `#![forbid(unsafe_code)]` across the entire probe crate; zero edits to root `src/`, `Cargo.*`, or `bench/workstation-queue.txt`.
- **Budget:** At most 2 active work hours; local 2-vCPU Xeon VM compute only (no workstation queue entries, no new spending, no production changes).

> **Diagnostic scope notice:** All timings in this investigation are local VM diagnostic measurements (2-vCPU Intel Xeon @ 2.30 GHz, AVX2/BMI2, Linux x86_64), collected via steal-free `CLOCK_THREAD_CPUTIME_ID` in both **default** and **JCC-32B** (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`) builds and both **WARM** and **COLD64M** (64 MiB cache eviction) regimes. They do not substitute for target i9-10900K C6 adoption runs.

---

## 1. Frozen Pre-Data Contract (Recorded Before Implementation & Data)

### 1.1 Question & Mathematical Mechanism

Shipped `OpenCells` (`src/open.rs`, `LIMIT = 16`) eliminates maximal same-byte thick strips (`width > 16`) from the `n <= 900,000`-row BWT permutation `FL`, producing a contracted labelled permutation $\pi_1 : [0, m_1) \to [0, m_1)$ on the $m_1$ retained thin rows (on canonical Wikidata Open blocks, $m_1 \approx 58{,}000 \approx n / 15.5$), where each row $u \in [0, m_1)$ emits a multi-byte word $w_1(u)$ and jumps to $\pi_1(u)$.

Recent primary anatomy (`2026-12-02-explore-open-limit-landscape`) established that on 233 canonical Wikidata Open blocks:
1. `lanes::walk` over $\pi_1$ accounts for `931.6M Ir` (`33.2%`) and **92% of all L2 cache misses** because `edges[0..m_1]` + word tables (`~0.5–1.2 MiB`) exceed the 256 KiB L2 cache;
2. `endpoint::induced` drops `-38.9%` (`-282.7M Ir`) when `L1` is raised from `16` to `32`, at the cost of a slightly larger $m_1$;
3. Safe-Rust micro-refactors of `Walk::run::<4>` at fixed $m$ cannot reduce walk work (`2026-12-02-explore-open-work-anatomy`): reducing walk work requires reducing $m$ (or L2 working set) directly.

**Core hypothesis (`Open^2`, Iterated Exact Translation-Strip Contraction):**
Because Level-1 elimination removes thick strips of *other* bytes sitting between thin runs of byte $a$, formerly separated thin runs of byte $a$ become **adjacent in retained-rank space $[0, m_1)$** (`OutQ16` emits consecutive retained ranks $r, r+1, \dots$). When these coalesced ranks fall inside a single Level-1 `Band` $[d, d+\text{span})$ carrying constant word code $c$, they form a **Level-2 translation strip** of $\pi_1$:
$$[l, l+w) \subseteq [0, m_1), \quad \pi_1(l+t) = \mathrm{to} + t, \quad c_1(l+t) = c \quad (\forall t \in [0, w)),$$
whose width $w$ can even *exceed* $L_1$, and which lives inside the already $15\times$-smaller permutation $\pi_1$.

Moreover, two distinct strip orientations exist on any labelled bijection $\pi_1$:
- **Forward-domain strips (`FWD`):** maximal $[l, l+w)$ with $\pi_1(l+t) = \mathrm{to}+t$ and constant label $c_1(l+t) = c$ (eliminated by forward composition $w'(x) = w(x) \cdot c$ when an incoming edge lands in $[l, l+w)$).
- **Target/arrival-labelled strips (`ARR` / inverse view):** maximal $[\mathrm{to}, \mathrm{to}+w)$ with $\pi_1^{-1}(\mathrm{to}+t) = l+t$ and constant next-label $c_1(\mathrm{to}+t) = c$ (equivalently merging a strip's word into its predecessor's label).
- **Direct `Bands × OutQ16` fusion:** Level-2 `FWD` strips are directly visible during `wire_fwd_edges` as maximal contiguous unit-stride runs emitted by `OutQ16` inside each `Band` $[d, d+\text{span})$, potentially eliminating materialisation of Level-1 `edges[0..m_1]` altogether.

We ask:
1. **Structural question (Stage 1 Census):** Across canonical Wikidata Open blocks (train split `wikidata[0..117]`) and `text`, how much of $\pi_1$ is covered by Level-2 (and Level-3) exact translation strips across $(L_1, L_2)$ pairs (`L1 in {16, 24, 32, 48, 64}`, `L2 in {1, 2, 3, 4, 6, 8, 12, 16}`), how much does $m_1 \to m_2$ shrink, how many Level-2 elimination steps/words/bytes are incurred, and do strips coalesce across eliminated Level-1 thick strips (`w > L1`)?
2. **Paid performance question (Stage 2–3):** Can paid two-level `Open^2(L1, L2)` (including direct `Bands × OutQ16` strip extraction, adaptive gating, and optional non-recursive 1-hop / composed post-walk variants if full Level-2 elimination is too costly) beat **both** shipped `OpenCells(LIMIT=16)` and single-level `Open(LIMIT=32)` on combined `C + E` (and full `C + E + RLE1 + CRC32`) without violating the `<= +1.0 MiB` per-worker scratch or guard bounds?

### 1.2 Exact Semantics & Verification Contract (Mandatory Stage 0 Gate)

- **Input:** Any valid BWT column `(records: &[u16], n: usize, orig_ptr: u32)` with `0 < n <= 900_000` and `orig_ptr < n`, plus arbitrary finite labelled bijections $\pi : [0, m) \to [0, m)$ (including multi-cycle, periodic, fixed-point, and mark-inside-strip cases), plus raw `.bz2` streams (valid and malformed) for end-to-end decoder/error-kind parity.
- **Output:** Byte-identical $n$-byte inverse BWT output (and post-RLE1+CRC32 decoded stream + `ErrorKind` parity on malformed `.bz2` streams) matching shipped `mibz2::bwt::OpenCells` / `mibz2::decode`.
- **Mandatory Stage 0 exactness checks (0 failures allowed):**
  1. Exhaustive arbitrary permutations on $n = 1..=6$ (`1 + 2 + 6 + 24 + 120 + 720 = 873` permutations with non-trivial multi-byte labels across all marks and $L_2 \in \{1, 2, 3\}$);
  2. Exhaustive binary BWT columns $n = 1..=6$ (`642` columns × all marks × multiple `(L1, L2)` pairs);
  3. Adversarial spiral / self-overlapping / periodic / multi-cycle / mark-splitting Level-2 strips (including `rotation_1024`, period-2/3/7 cycles, all-thick-except-mark);
  4. All `431/431` canonical Wikidata blocks (`233` Open + `198` non-Open, verified against `bench/wikidata.json` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), plus deterministic `text`, `random`, `runs`, `records`, `onebyte`, and malformed `.bz2` error-kind parity.

### 1.3 Frozen Corpora & Train / Held-Out Split

- **Primary corpus:** Canonical `wikidata.bz2` built from pinned `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, `bench/wikidata.json` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 233 Open-admitted blocks):
  - **Train / development split:** first `117` Open blocks (`wikidata[0..117]`) — used for Stage 1 census and Stage 2 variant iteration/tuning.
  - **Held-out confirmation split:** last `116` Open blocks (`wikidata[117..233]`, ~104.4 MB decoded) — untouched until Stage 3 frozen confirmation.
- **Guard corpora (deterministic, SHA-256 logged):**
  - `text` (pinned repository Rust/Markdown source blocks compressed with `bzip2 -9`, ~8 MiB)
  - `runs` (long repetitive runs, ~8 MiB)
  - `records` (high-entropy structured records, ~6 MiB)
  - `random` (incompressible PRNG bytes, ~6 MiB)
  - `onebyte` (single repeated byte, ~4 MiB)

### 1.4 Pre-Data Decision Rules (Frozen)

- **Rule 0 (Exactness):** `0` failures across all Stage 0 exhaustive, adversarial, `431/431` Wikidata, guard, and malformed-input checks.
- **Rule 1 (Stage 1 Structural Viability Screen on `wikidata[0..117]`):**
  - Measure exact $m_2 / m_1$, coalesced strip counts (`w > L1`), `steps_2`, `words_2`, and `spelling_2` bytes across `(L1, L2)`.
  - If no `(L1, L2)` achieves `m_2 / m_1 <= 0.70` (at least 30% visit reduction) OR `steps_2` exceeds `3.0 * (m_1 - m_2)`, record that structural law explicitly before deciding whether a distinct rescue (e.g., non-recursive 1-hop strip contraction, wider `L1` + light `L2`, or target-labelled orientation) escapes it.
- **Rule 2 (Stage 3 Held-Out Paid `C+E` Confirmation on `wikidata[117..233]`):**
  - Compare against matched controls `C0_shipped_open` (`LIMIT = 16`, shipped `mibz2::bwt::OpenCells` + 4-lane walk) and `C1_open_l32` (`LIMIT = 32` single-level Open + fast `push_wide`) over `n = 11` interleaved alternating repeats using steal-free `CLOCK_THREAD_CPUTIME_ID` on pinned CPU, in **both `default` and `JCC-32B`** builds and **both `WARM` and `COLD64M`** regimes.
  - **PASS:** winning `Open^2` variant achieves median `C+E <= 0.950x C0_shipped_open` with 95% CI upper `< 1.000` AND `< 0.980x C1_open_l32` in all 4 held-out cells (`default/JCC-32B × WARM/COLD64M`), with guard corpus overhead `<= 1.050x` and peak per-worker scratch delta `<= +1.0 MiB`.
  - **PARTIAL / SCOPED OBSTRUCTION:** any other outcome is reported verbatim with exact phase-by-phase attribution (`Pass1`, `Induce1`, `Strip2/Wire1`, `Induce2`, `Wire2`, `Walk`, `RLE+CRC`) and peak scratch/RSS.

---

## 2. Append-Only Execution Log

*(Appended strictly after each stage completes.)*
