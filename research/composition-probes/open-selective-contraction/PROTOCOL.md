# Investigation Protocol: Open-Run-Skipping Selective Partial Contraction (`decoder-composition--open-selective-contraction`)

- **Claim / Investigation:** `decoder-composition--open-selective-contraction`
- **Mechanism:** `open-run-skipping-selective-contraction`
- **Base `origin/master`:** `8e6670c337c4bd88c63456f34ef9d6624dea399a`
- **Draws on (provenance):**
  - `frontier/atlas/products/2026-12-02-selective-partial-contraction.md@8e6670c337c4bd88c63456f34ef9d6624dea399a`
  - `frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md@8e6670c337c4bd88c63456f34ef9d6624dea399a`
  - `frontier/DECODER.md@8e6670c337c4bd88c63456f34ef9d6624dea399a`
- **Safety invariant:** `#![forbid(unsafe_code)]`, zero edits to `src/`, root `Cargo.toml`, `frontier/atlas/catalog.json`, or `bench/workstation-queue.txt`.
- **Finite effort budget:** 1.5 active hours within the current 2-hour swarm custody window (deadline `2026-12-02T16:52Z`).

## 1. Frozen Research Question & Mathematical Contract

### Question
In `#2257` (`selective-partial-contraction`), Theorem 2 proved that pruning width-1 singletons ($\tau \ge 2$) in `top_3gram` cuts backward-trie propagation steps by `80.5%–96.7%` and eliminates one-use dictionary bytes (`U_1: 16.97% -> 0%`) while retaining `83.03%` byte coverage (`\tau = 2`) on held-out Wikidata. However, Q1 was obstructed (`2.18x–2.22x` slower than `ctrl_open_4lane`) because the `16.97%` skipped singleton bytes fell back to 1-byte-per-step `MoveD2Fl`/`DenseFl` (`17.72M` fallback steps -> `20.21M` total visits vs `ctrl_open_4lane`'s `13.53M`).

This investigation tests two exact, composable questions:
1. **Q1 (Prebuilt Open-Run-Skipping Rescue):** Replacing 1-byte fallback with `OpenCells` (`LIMIT = 16`) run-skipping fallback via **Theorem 1 (Exact Hybrid Closure on $V = \text{Ret}_A = \{x : \text{run\_width}(x) \le 16\} \cup A \cup \{p\}$)** and **Theorem 1B (Exact 4-Lane Anchor Partitioning on $A \subseteq V$)** — does selective `top_3gram` ($\tau \ge 2$, `U_1 = 0%`) rescue `#2257` Q1 and decisively beat `ctrl_open_4lane` on prebuilt consumer time?
2. **Q2 (Paid Cross-Stage Decoder Composition):** Using a **run-native affine-interval $\tau$-pruned backward trie** (zero `4n` `LF` array, operating directly on `Runs`) fused with `OpenCells` (`V = Ret_A`) and real downstream `RLE1 + CRC32` (and comparing against selective-width `OpenCells` endpoint induction $L_{\text{elim}} \in \{2, 4, 8, 16\}$), can paid combined block decoding (`C + E + R`) beat production `OpenCells + RLE1 + CRC32` on held-out Wikidata (`wikidata[117..233]`) and pass all guard corpora and memory bounds?

### Exact Semantics (Theorem 1 & Theorem 1B)
- Let $\text{FL}: [0, n) \to [0, n)$ be the inverse BWT permutation with row labels $\lambda(x) = F[x]$.
- Let $A = [a_{\text{lo}}, a_{\text{hi}}) \subseteq [0, n)$ be the top-3-gram $F$-interval, and let $V = \text{Ret}_A = \{x \in [0, n) : \text{max\_L\_run\_width}(x) \le L\} \cup A \cup \{p\}$ where $p = \text{orig\_ptr}$.
- `OpenCells` on $V$ yields exact first-return edges $(\pi_0(v), w_0(v))$ for all $v \in V$, where $\pi_0(v) \in V$ and $w_0(v)$ is the exact sequence of bytes emitted from $v$ until $\pi_0(v)$ (skipping all thick strips of width $> L$ outside $A$).
- For every $v \in S_\tau \subseteq A \subseteq V$, Theorem 2 yields an exact first-return shortcut $(\pi_S(v), w_S(v))$ with $\pi_S(v) \in A \subseteq V$ and $|w_S(v)| \ge 2$.
- **Hybrid map $\pi_H: V \to V$:** $\pi_H(v) = (\pi_S(v), w_S(v))$ if $v \in S_\tau$, else $(\pi_0(v), w_0(v))$.
- **Exactness:**
  - Single-lane walk from $p \in V$ concatenating $w_H$ and truncating at exact length $n$ reproduces $\text{bwt::walk}(L, p)$ identically for every finite bijection (including multi-cycle and periodic orbits).
  - Multi-lane 4-lane walk tags $S = 16$ distinct anchors in $A$ (plus $a_0$ = first hit in $A$ from $p$ if $p \notin A$), walks 4 lanes concurrently into bounded `4 * 4 KiB` slabs, stitches segments in cycle order, prepends the $p \to a_0$ prefix, truncates to $n$, and automatically falls back to exact 1-lane emit if any cycle/step/byte bound triggers (e.g., multi-cycle or short-period blocks).
  - Downstream `unrle` + `crc32` checks match `mibz2` identically, including identical error rejection on malformed/corrupt inputs (`BadOrigPtr`, truncated block, bad block CRC).

## 2. Frozen Evaluation & Decision Rules (Pre-Data C2)

### Corpora & Splits (Identical to `#2109`/`#2132`/`#2257`/`#2264`)
- **Primary corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `431` total blocks, `233` full Open blocks):
  - **Train / development split:** `wikidata[0..117]` (`117` Open blocks) — ALL variant exploration, $\tau$-selection, and constructor tuning occur strictly here.
  - **Held-out confirmation split:** `wikidata[117..233]` (`116` Open blocks, `104,398,845` B) — evaluated ONLY on frozen Stage 3 binaries.
- **Guard corpora (deterministic synthetic, exact same generators as `#2132`/`#2264`):**
  - `guard_runs`: `8 × 200,000` B high-run blocks
  - `guard_random`: `8 × 100,000` B PRNG blocks (forced Open)
  - `guard_text`: `8 × 40,000` B synthetic JSON/text-like BWT blocks (the `U_1 = 80.99%` stress guard that failed complete `top_3gram`!)
- **Adversarial / error fixtures:** `BadOrigPtr`, bad CRC, truncated stream, short-period / multi-cycle bijections (`n = 1..=7` exhaustive + `1,000` seeded random $n \in [8, 128]$ + exhaustive binary/ternary BWTs).

### Timing & Validity Controls
- Pinned single thread (`taskset -c 0`), recording **both** nanosecond thread CPU time (`/proc/thread-self/schedstat` field 0) and monotonic wall time side-by-side.
- Builds tested in Stage 3: **baseline x86-64**, **`-C target-cpu=native`**, and **JCC-32B aligned** (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`).
- Cache regimes: `WARM` and `EVICT64` (`64 MiB` LLC flush between blocks/rounds).
- Interleaved rotating repeats (`n = 7` for Stage 3). A cell is `VALID` iff control thread-CPU spread `max/min <= 1.25` (at most one retry if `VOID`; raw VOID runs retained append-only).

### Frozen Pass / Fail / Scoped Obstruction Criteria
- **Rule 0 (Exactness & Error Parity):** `0` byte/CRC mismatches on all exhaustive finite checks, all `431/431` Wikidata blocks, all `24/24` guard blocks, and `100%` error-kind parity on adversarial malformed inputs.
- **Rule 1 (Q1 Prebuilt Consumer Rescue):** On held-out `wikidata[117..233]`, at least one selective hybrid arm with $\tau \ge 2$ and `U_1 == 0%` achieves `E <= 0.70x ctrl_open_4lane` with zero repeat overlap in `>= 3/4` valid `{base, native} x {WARM, EVICT64}` cells.
- **Rule 2 (Q2 Paid End-to-End Break-Even `C+E+R`):** On held-out `wikidata[117..233]`, the frozen paid candidate achieves:
  - `C+E+R <= 0.95x prod_open_4lane_rle_crc` with zero repeat overlap in valid `{base, native} x {WARM, EVICT64}` cells and `<= 0.95x` in JCC-32B control;
  - peak memory (persistent + construction scratch) `<= 1.10x` control;
  - guard `C+E+R <= 1.05x` control on `guard_runs`, `guard_random`, and `guard_text` (no `guard_text` blowup).
- **Scoped Obstruction Rule:** If Rule 1 passes but Rule 2 fails after bounded distinct constructor rescues (within the 1.5 h budget), record Rule 1 PASS and Rule 2 SCOPED OBSTRUCTION honestly with the complete phase ledger (`disc`, `trie`, `open_build`, `wire`, `emit`, `rle_crc`, scratch/persistent bytes) and exact break-even gap.
