# Frozen Pre-Data Investigation Protocol: In-Place `START`-Guarded `LF^2`/`LF^k` Contraction Fused with `Segmented`

- **Investigation ID:** `decoder-composition--segmented-inplace-lfk`
- **Programme:** `decoder-composition` (`research/composition-probes/segmented-inplace-lfk/`)
- **Mechanism:** `segmented-inplace-lfk-contraction`
- **Base commit (`origin/master`):** `e571bd7a8569b5ad14a18cd455d46caa2c661ade`
- **Draws on (provenance):**
  - `frontier/atlas/products/2026-12-02-selective-partial-contraction.md@e571bd7a8569b5ad14a18cd455d46caa2c661ade` (Theorem 3: branchless unified-table `u32` tagged-`FL`/`LF` layout with zero extra per-row storage)
  - `frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md@e571bd7a8569b5ad14a18cd455d46caa2c661ade` (Theorem 7 predecessor-guarded bit-31 stitching, Theorem 8 Hot-42 8 KiB backward-gather duality, and the open L1-dTLB Pass-2 gather question)
  - `src/bwt.rs@e571bd7a8569b5ad14a18cd455d46caa2c661ade` (shipped `Segmented`: `build_lf`/`runs::fill` + 32-lane `room_segments` + `assemble_reversed`)
- **Effort budget:** Maximum `2.5` active work hours (hard stop before lease/custody deadline); strictly local VM diagnostic resources, zero workstation queue runs, zero edits to `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json`.
- **Safety invariant:** `#![forbid(unsafe_code)]` across the entire probe crate.

---

## 1. Research Question & Mathematical Contract

In shipped `mibz2` (`v0.5.23+`), `OpenCells` refuses 100% of dense non-Open blocks (`docs_md`, `src_rs`, `repo_json`, `text`, `records`, `random`) and 198 of 431 `wikidata` blocks, routing them to `Segmented` (`src/bwt.rs`). `Segmented` builds a `4n`-byte `tt: Vec<u32>` (`n <= 900,000 < 2^20`, ~3.6 MB/block) and runs 32-lane `room_segments` (`512` segments, bit 31 = `START`), performing `n` random L2/L3/DRAM loads (1 byte emitted per dependent load). At 8–10 cores on the i9-10900K, concurrent `Segmented` walks saturate L2/L3/ring bandwidth (`text` `+53%` W, `1.1464x` wall, blocking pinned-10T 8W Wikidata).

Prior work (`#2257` Q2) proved that a branchless unified-table `u32` tagged table (`4n` + `32–64 KiB` L1d/L2 dict) cuts prebuilt 4-lane walk CPU by `1.8–2.4x` on `docs_md`, `src_rs`, `repo_json`. Prior online constructor `v6b_lf2_runopt_8lane` (`transport-geometry`, `#226x`) beat online 4-lane `FL` (`0.79–0.86x` base, `0.87–0.96x` native) but stayed behind shipped `Segmented` due to: (1) a second `4n` (`3.6 MB`) scratch array (`lf1` + `base` = `7.2 MB`), (2) `42` active Pass-2 gather streams exceeding the L2 hardware stream prefetcher / L1-dTLB sweet spot (`~3.8 ns/B`), and (3) an 8-lane unprefetched consumer instead of 32-lane `room_segments`.

**Question:** Can **in-place `START`-guarded `LF^2`/`LF^k` contraction** inside the single `4n`-byte `tt` array (`+0 B` per row) — using asymmetric L1-dTLB-clean Hot-`K1 × K2` streams (`K1 in {16, 24, 28, 32}` with `K1 * K2 <= 1,792`) and optional zero-HashMap in-place `LF^2..LF^7` cascading into a `16 KiB` L1d unified `u64` LUT — fused into 32-lane `room_segments` and real `RLE1+CRC32` drop Pass-2 cost below `1.5 ns/B` and achieve paid end-to-end speedup over shipped `Segmented` on dense non-Open corpora at zero extra per-row memory?

### Theorem 1 (In-Place `START`-Guarded `LF^k` Contraction)
Let $\pi: \{0, \dots, n-1\} \to \{0, \dots, n-1\}$ be any bijection ($n < 2^{20}$), $L: \{0, \dots, n-1\} \to \{0..255\}$ its byte labels, $p \in \{0, \dots, n-1\}$ the marked primary index, and $A \subseteq \{0, \dots, n-1\}$ any marked segment-start set with $p \in A$.
Initialize $\mathrm{next}_0(x) = \pi(x)$, $w_0(x) = [L[x]]$, and $\mathrm{flag}(x) = \mathbf{1}[x \in A]$ (bit 31 of `tt[x]`).
Consider any sequence of in-place updates at arbitrary row $i$: letting $j = \mathrm{next}(i)$ and $j' = \mathrm{next}(j)$, if $j \notin A$ (`tt[j] & START == 0`), $j \ne i$, and $|w(i)| + |w(j)| \le W_{\max}$, replace $(\mathrm{next}(i), w(i)) \leftarrow (j', w(i) \mathbin{\Vert} w(j))$.

**Claim:** After any sequence of such updates (in any traversal order, including in-place forward $i = 0 \dots n-1$ or backward $i = n-1 \dots 0$ cascading), on every cycle intersecting $A$:
1. For every $x$ on that cycle, $\mathrm{next}(x) = \pi^{|w(x)|}(x)$, $w(x) = [L[x], L[\pi(x)], \dots, L[\pi^{|w(x)|-1}(x)]]$, and no strictly intermediate row $\{\pi(x), \dots, \pi^{|w(x)|-1}(x)\}$ lies in $A$.
2. Consequently, starting from any $s \in A$, emitting $w(s)$ and stepping $x \mapsto \mathrm{next}(x)$ until reading `tt[x] & START != 0` emits the exact byte sequence of the 1-step $\pi$-walk from $s$ to its first return $s' \in A$ and lands at the exact same $s'$.
3. Assembling segments from $p \in A$ up to $n$ bytes (repeating $p$'s cycle when period $P < n$) and reversing produces byte-identical output to `walk_back` on every valid, multi-cycle, periodic, or fixed-point bijection.

### Theorem 2 (Asymmetric Hot-`K1 × K2` Stream Packing)
In a `u32` entry `tt[x] = (flag << 31) | (id << 20) | next_x` (`n < 2^20`), bits `20..31` hold `2,048` IDs: `0..256` for 1-byte literals and `256..2048` (`1,792` IDs) for shortcuts.
Choosing `K1` hot first bytes (active gather streams) and `K2 = floor(1792 / K1)` hot second bytes yields exact zero-hash direct indexing `id = 256 + r1 * K2 + r2`:
- `(K1, K2) = (16, 112)` (16 streams, 1,792 IDs),
- `(24, 74)` (24 streams, 1,776 IDs),
- `(28, 64)` (28 streams, 1,792 IDs, shift-only `(r1 << 6) | r2`),
- `(32, 56)` (32 streams, 1,792 IDs),
- `(42, 42)` (42 streams, 1,764 IDs, symmetric baseline from `#226x`).

### Theorem 3 (Zero-HashMap In-Place `LF^2..LF^7` Cascade in `16 KiB` L1d)
Reserving `0..256` for 1-byte literals, `256..256 + K1*K2` (e.g. `K1=16, K2=64` -> `1,024` IDs, `256..1280`) for 2-byte pairs, and `1280..2048` (`768` IDs) for cascaded 3..7-byte words stored as packed `u64` (`bytes[0..7]` in low 56 bits, `len` in high 8 bits; `dict_u64: [u64; 2048]` = `16 KiB`) indexed via an `8 KiB` direct-mapped `(r1, id1) -> id` L1d cache allows in-place `i = 0..n` scanning to contract `j < i` hits into 3..7-byte words with `+0 B` extra `4n` allocation and branchless `u64` writes in 32-lane `room_segments`.

---

## 2. Controls, Variants & Inputs

### Controls
1. **`prod_segmented_real`:** Exact shipped `mibz2::bwt::Segmented` (`build_lf`/`runs::fill` + `unsafe` prefetched 32-lane `room_segments` + `assemble_reversed`) + real `mibz2::rle` + `mibz2::crc` (and full stream `mibz2::decode_with::<Segmented>`).
2. **`ctrl_safe_seg32`:** Matched `#![forbid(unsafe_code)]` 32-lane `build_lf` + `room_segments` + `assemble_reversed` + real `RLE1+CRC32` (isolates algorithmic contraction gain from `unsafe`/prefetch codegen).

### Challenger Variants (appended and retained honestly; zero variant deletion)
- **`v1_twoarr_asym` (`K1×K2` sweep):** Two-array (`lf1` + `base`) `LF^2` with asymmetric `(16×112, 24×74, 28×64, 32×56, 42×42)` + 8-byte run-chunk fast path + safe 32-lane unified-table `room_segments`. Directly measures the Pass-2 `ns/B` vs `K1` L1-dTLB stream curve.
- **`v2_inplace_lf2`:** Zero-extra-array (`+0 B` on `tt`) in-place `START`-guarded `LF^2` on `tt[0..n]` + safe 32-lane unified-table `room_segments`.
- **`v3_inplace_cascade`:** Zero-extra-array (`+0 B` on `tt`) in-place `START`-guarded `LF^2..LF^7` cascade (`dict_u64` `16 KiB` + direct-mapped cache `8 KiB`) + safe 32-lane branchless `u64` `room_segments`.
- **`v4_*` (conditional rescue slot):** If V1–V3 reveal a specific Pass-2 or walk bottleneck (e.g., tiled/chunked Pass-2, `runs::Runs` direct fused pass, `W_max` cap, lane count `L in {16, 32}`, or 2-step `u32` vs `u64` store), append distinct named rescues here before confirmation.

### Pinned Corpora & Exactness Suite
- **Dense non-Open real corpora (primary targets for `Segmented`):**
  - `docs_md-base.bz2` (`2fed5f18`, SHA-256 `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a`, `13` blocks `>= 1024 B`, `11.47 MB`),
  - `src_rs-base.bz2` (`2fed5f18`, SHA-256 `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b`, `10` blocks `>= 1024 B`, `8.17 MB`),
  - `repo_json-base.bz2` (`2fed5f18`, SHA-256 `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657`, `11` blocks `>= 1024 B`, `9.46 MB`).
- **Real Wikidata non-Open & full streams:**
  - `wikidata.bz2` (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `431` blocks total, `198` non-Open blocks routed to `Segmented` + `233` Open blocks).
- **Standard `ab gen` scale-1 corpora & guards:**
  - `text.bz2`, `records.bz2`, `random.bz2` (must bail out in `<= 5 us/blk`), `runs.bz2`, `pattern.bz2`, `onebyte.bz2`.
- **Stage 0 Exactness & Adversarial Suite (hard gate, 0 failures allowed):**
  - Exhaustive Theorem 1 verification over all `5,913` finite bijections (`n = 1..=7`), all `orig_ptr`, multiple `START` masks (singleton `{p}`, adjacent starts, multi-cycle, fixed points, full set) for both forward and backward in-place updates;
  - `2,000` seeded random multi-cycle/periodic bijections (`n in 8..=128`);
  - `100%` byte-exact parity against `mibz2::decode` across ALL 10 corpora (`docs_md`, `src_rs`, `repo_json`, `wikidata` 431 blocks, `text`, `records`, `random`, `runs`, `pattern`, `onebyte`);
  - Malformed/corrupt bzip2 stream error-kind parity (`bad magic`, truncated header/block, bad `orig_ptr`, bad CRC, randomised flag, empty stream, concatenated multi-stream) via `mibz2::decode_with`.

---

## 3. Measurement Controls & Frozen Decision Rules

- **Charged costs:** Every timed block/stream arm charges ALL stages actually required: hot-byte selection & guard check, `build_lf` / `runs::fill`, `START` marking, Pass-2 contraction + LUT construction, 32-lane walk, reverse assembly, real `RLE1` expansion + `CRC32` verification (plus Huffman + MTF/runs in full-stream `mibz2::decode_with` mode), peak scratch bytes, and process `VmHWM`.
- **Builds:** Baseline x86-64 (`opt-level=3`, `lto="fat"`, `codegen-units=1`), Native (`-C target-cpu=native`), and JCC-32B aligned (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`).
- **Cache & timing controls:** Pinned CPU 0 (`taskset -c 0`), BOTH `WARM` and `EVICT64` (`64 MiB` cache-eviction sweep before each decode), interleaved alternating rounds (`n = 7` dev screen, `n = 11` confirmation). Timing uses `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` via Python harness / `os.wait4` or repeated inner loops sized `>= 40 ms/cell` so the `4 ms` kernel tick never causes spurious `VOID`; both thread CPU ms and monotonic wall ms recorded; `VALID` requires control `max/min <= 1.25`.

### Frozen Decision Rules (strict C2; never relaxed post-data)
- **Rule 0 (Exactness):** `0` failures on exhaustive Theorem 1 checks, seeded multi-cycle stress, all 10 corpora (`100%` SHA-256 parity vs `mibz2::decode`), and all malformed stream error-kind checks.
- **Rule 1 (Pass-2 L1-dTLB Hypothesis):** At least one asymmetric `K1 <= 32` or in-place variant cuts Pass-2 construction time below **`1.50 ns/B`** on `docs_md`, `src_rs`, `repo_json` (down from `v6b`'s `~3.8 ns/B`) while preserving `>= 65%` pair/cascade step contraction.
- **Rule 2 (Paid BWT+RLE1+CRC Block-Level Break-Even):** On `docs_md`, `src_rs`, `repo_json` across `VALID` `{baseline, native, jcc32} × {WARM, EVICT64}` cells:
  - **PASS (matched safe):** Best zero-extra-`tt` challenger achieves `<= 0.90x` total `C+E+R` thread CPU vs `ctrl_safe_seg32` with zero repeat overlap on `>= 2/3` dense corpora;
  - **PASS (production parity/beat):** Best zero-extra-`tt` challenger achieves `<= 0.95x` total `C+E+R` thread CPU vs `unsafe`+prefetched `prod_segmented_real` with zero repeat overlap and `<= 1.02x` peak scratch (`+0 B` extra `tt`).
- **Rule 3 (Full-Stream `mibz2::decode_with` & Guards):** Full-stream `mibz2::decode_with::<Challenger>` beats `mibz2::decode_with::<Segmented>` (`<= 0.96x` on dense `docs_md`/`src_rs`/`repo_json`/`text`, no regression `<= 1.02x` on `random` guard, and `<= 1.02x` `VmHWM`).
- **Scoped Obstruction / Stop:** If Pass-2 gather + dict lookup cannot beat `ctrl_safe_seg32` (`>= 0.98x`) or `prod_segmented_real` (`>= 1.00x`) across distinct `K1×K2`, in-place cascade, and rescue variants, record the exact causal cost ledger and stop cleanly without relaxing any gate.
