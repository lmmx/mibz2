# Pre-Data Registration: Selective Partial Contraction with Open-Run-Skipping Fallback

- **Programme / Investigation:** `decoder-composition--selective-open-fallback`
- **Hold session:** `18a2b434a6d8`
- **Mechanism:** `selective-open-fallback-contraction`
- **Base commit (`origin/master`):** `8e6670c337c4bd88c63456f34ef9d6624dea399a`
- **Draws on (provenance):**
  - `frontier/atlas/products/2026-12-02-selective-partial-contraction.md@8e6670c337c4bd88c63456f34ef9d6624dea399a`
  - `frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md@8e6670c337c4bd88c63456f34ef9d6624dea399a`
  - `frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md@8e6670c337c4bd88c63456f34ef9d6624dea399a`
- **Scope & Safety:** Standalone `#![forbid(unsafe_code)]` Rust crate under `research/composition-probes/selective-open-fallback/`. Zero edits to `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`. Local 2-vCPU Haswell VM diagnostic only (not i9-10900K evidence, not a production adoption claim).
- **Finite effort budget:** `75 minutes` cumulative active work (bounded strictly before `16:52Z` custody deadline and `17:05Z` lease).

---

## 1. Motivation & Open Question

1. **`#2257` (`selective-partial-contraction`) Q1 obstruction & explicit rescue lead:** Pruning width-1 singletons ($\tau = 2$) in `top_3gram` cuts backward-trie propagation steps by **$-80.5\%$** (`15.37 M -> 2.997 M`; $-89.0\%$ at $\tau=4$, $-93.2\%$ at $\tau=8$, $-96.7\%$ at $\tau=16$), eliminates one-use dictionary bytes ($U_1 = 0\%$), cuts shortcut storage $-55.5\%$ (`36.83 -> 16.38 MB`), and retains **$83.03\%$** byte coverage. Yet Q1 lost `2.18x` to shipped `OpenCells` (`461 ms` vs `206–212 ms`) **solely because the $16.97\%$ skipped bytes fell back to 1-byte-per-step `MoveD2Fl`/`DenseFl` (`17.72 M` single-byte visits)**. Both `#2257` (Next Question #2) and `decoder-composition.toml` explicitly leave open whether pairing selective partial contraction with an **Open-run-skipping (`OpenCells`) fallback** escapes that obstruction.
2. **Cross-stage paid decoder composition toward 10 GB/s:** On `v0.5.23` Wikidata (`4.80 GB/s`, `174.9 ms` pinned 10T/8W), worker service `W/8 = 146.9 ms` binds the shipped decoder (`DECODER.md`), and the `OpenCells` 4-lane emission walk (`13.53 M` random retained-row loads across `116` held-out blocks, `~206 ms` VM) is its largest single worker stage. Unlike `rauzy-output` (which lowered `LIMIT` indiscriminately and exploded `A6b` singletons by `3.6x`), **reuse-gated selective contraction** embedded directly into `OpenCells`'s retained-row graph $\pi_{\text{open}}$ (zero extra selector bitmap, zero extra branch in the 4-lane walk!) or paired with `OpenCells` run-skipping fallback attacks `OpenCells`'s `13.53 M` visits directly while keeping $U_1 = 0$ and bounded L3 working set.

**Central Question:**
- **Q1 (Prebuilt Oracle / `#2257` Q1 Rescue):** Does replacing 1-byte fallback with an `OpenCells` run-skipping fallback (both via BWT-level pruned `top_3gram` + `OpenCells` fallback and via unified zero-branch `UnifiedOpenEdges` embedded into `OpenCells`'s `edges[0..m]`) beat shipped `OpenCells` 4-lane emission with $U_1 = 0$ and $\ge 45\%$ fewer visits?
- **Q2 (Paid End-to-End Online Composition):** Can a paid online selective contractor fused with `OpenCells` (`Runs -> construct + selective contract -> 4-lane emit -> Rle1 + CRC32`) beat shipped `mibz2::bwt::OpenCells` + `unrle_crc` on total paid CPU time and bounded memory across `116` held-out Wikidata blocks without regressing guards?

---

## 2. Exact Mathematical Contract: Barrier-Safe Open-Embedded Hybrid Product ($\mathcal{H}_{\text{open}}$)

Let a bzip2 block have BWT column $L \in \Sigma^n$ ($0 < n \le 900{,}000$) and primary index $p \in [0, n)$.
`OpenCells` (`LIMIT = 16`, exact production semantics of `src/open.rs`) eliminates thick $L$-runs (length $> 16$, split around $p$) and produces an exact bijection $\pi_{\text{open}}: \{0, \dots, m-1\} \to \{0, \dots, m-1\}$ on the $m$ retained rows $R = \{x_0 < \dots < x_{m-1}\}$ (with marked retained index $u_{\text{mark}}$ where $x_{u_{\text{mark}}} = p$) and word map $w_{\text{open}}: \{0, \dots, m-1\} \to \Sigma^+$.

A **Barrier-Safe Open-Embedded Hybrid Product** $\mathcal{H}_{\text{open}} = (\pi_{\text{open}}, w_{\text{open}}, B_{\text{bar}}, S, \kappa, \tau_{\text{next}}, \omega)$ consists of:
1. A finite barrier set $B_{\text{bar}} \subseteq \{0, \dots, m-1\}$ containing $u_{\text{mark}}$ and all $A$ sampled 4-lane anchor rows ($A = 16$).
2. A shortcut domain $S \subseteq \{0, \dots, m-1\}$ (may contain elements of $B_{\text{bar}}$ as shortcut *starts*).
3. For each $u \in S$: step count $\kappa(u) \ge 2$, **barrier-avoidance** $\pi_{\text{open}}^j(u) \notin B_{\text{bar}}$ for all $1 \le j < \kappa(u)$, target $\tau_{\text{next}}(u) = \pi_{\text{open}}^{\kappa(u)}(u)$, and word $\omega(u) = w_{\text{open}}(u) \cdot w_{\text{open}}(\pi_{\text{open}}(u)) \cdots w_{\text{open}}(\pi_{\text{open}}^{\kappa(u)-1}(u))$.

**Theorem (Barrier-Safe Multi-Lane Exactness & Unified Zero-Branch Embedding):**
1. Patching `edges[u]` in place for $u \in S$ with `(shortcut_code << bits) | tau_next(u)` leaves `edges[u]` unchanged for $u \notin S$ (exact `OpenCells` run-skipping fallback), requiring **zero selector bitmap**, **zero separate fallback table**, and **zero branch** between shortcut and fallback steps in the 4-lane walk.
2. For any finite labelled bijection $(\pi_{\text{open}}, w_{\text{open}})$ (arbitrary multi-cycle or short periodic marked cycle) and any barrier-safe $(S, \kappa, \tau_{\text{next}}, \omega)$:
   - Single-cursor emission from $u_{\text{mark}}$ for $n$ bytes (with exact periodic wrap / truncation) is byte-identical to $\pi_{\text{open}}$.
   - With all $A$ anchors in $B_{\text{bar}}$, every on-cycle anchor is landed on (never skipped over); the $M$-lane walk terminates each segment at its exact next on-cycle anchor and reassembles byte-identically to $\pi_{\text{open}}$ (falling back identically to single-cursor emission if any anchor lies off-cycle or step/byte budgets overflow).
3. **Visit conservation:** Contracting fraction $\phi_R$ of retained-row steps at mean contraction $\bar{k} \ge 2$ reduces walk visits from $m$ to $m(1 - \phi_R + \phi_R / \bar{k})$.

---

## 3. Experimental Design, Controls, Corpora, and Variants

### Pinned Corpora (all SHA-256 verified before measurement)
- **Primary (`wikidata.bz2`):** rebuilt from `origin/bench-data` (`a0692452`), exact SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. `233` Open blocks (`OpenCells::cap == Some(Cap::NONE)` or `Cap::dense`, matching `#2109`/`#2257`'s exact `233`-block split): **strict train/held-out split** `blocks[0..117]` train (for parameter/threshold exploration) vs `blocks[117..233]` held-out (`104,398,845` B) for all frozen confirmation verdicts.
- **Guards & Malformed Streams:** deterministic `guard_text` (dense non-Open markdown/source), `guard_runs` (long-run Open), `guard_random` (incompressible non-Open), `guard_records` (structured records), plus `>= 10` malformed/corrupt bzip2 streams (bad magic, truncated block, bad block CRC, bad stream CRC, oversubscribed Huffman, randomised block, trailing garbage) verified for exact `ErrorKind` parity against `mibz2::decode`.

### Controls (Exact Matched Output Consumer)
- **`ctrl_prod_open`:** Exact shipped `mibz2::bwt::OpenCells` (`InverseBwt::invert_runs`) + `mibz2::rle::unrle_crc`, zero modifications to `src/`.
- **`ctrl_mirror_open`:** Exact `#![forbid(unsafe_code)]` local mirror of `OpenCells` (`LIMIT = 16`, 4-lane bounded-slab walk + `unrle_crc`) enabling phase-level timing breakdown (`construct`, `emit_4lane`, `rle_crc`) and verifying `~1.00x` parity with `ctrl_prod_open`.
- **`ref_complete_top3_flat_c32` (Q1 reference only):** Prebuilt complete `top_3gram` flat-c32 consumer (from `#2109`/`#2257`) for upper-bound comparison.

### Planned Variants (iterated append-only in `LOG.md`)
- **Stage 0 (Proofs + Structural Census):** Exhaustive finite bijection verification (`5,913` bijections $n=1..7$, `1,000` seeded random $n \in [8,128]$, `5/5` invalid-contract rejections) + structural census of `wikidata` train & held-out:
  - (a) Selective `top_3gram` ($\tau \in \{2, 4, 8, 16\}$) + `OpenCells` fallback visits, coverage, and bytes;
  - (b) $\pi_{\text{open}}$ retained-row graph affine-run width distribution, same-`code` $F$-interval widths, and multi-step reuse distribution.
- **Stage 1 (Q1 Prebuilt Oracle):**
  - `q1_sel_top3_open_t{2,4,8}`: Selective `top_3gram` shortcuts ($\tau \in \{2,4,8\}$, $U_1 = 0$) embedded onto `OpenCells` retained rows (`UnifiedOpenEdges`, 4-lane zero-branch) AND/OR BWT-level hybrid with `OpenCells` run-skipping fallback.
  - `q1_open_graph_opt`: Prebuilt oracle of high-reuse multi-step shortcuts directly on $\pi_{\text{open}}$ (`UnifiedOpenEdges`, 4-lane zero-branch).
- **Stage 2 (Q2 Paid Online Cross-Stage Variants, charging 100% of `construct + contract + emit + rle_crc`):**
  - `v1_open_affine_elim`: Online affine-run selective elimination on $\pi_{\text{open}}$ (contracting width-$\ge \tau$ affine runs of `edges[0..m]` in amortised $O(m/w)$ work, patching `edges` in place for 4-lane walk).
  - `v2_open_fcode_contract`: Online selective contraction over wide same-`code` $F$-intervals in `edges[0..m]` (exploiting strictly increasing `next[u]` order preservation and sequential prefetching / reuse-gated 2-step & $k$-step contraction).
  - `v3_pruned_top3_open_online`: Online $\tau$-pruned selective `top_3gram` (sharing `Runs` discovery with `OpenCells`, pruning width $< \tau$ per Theorem 2) embedded into `OpenCells` fallback.
  - `v4_*` (rescue slot, defined strictly from `v1..v3` phase-ledger evidence before timing `v4`): e.g. fusing 4-lane emission directly into `RleCrc` or wide-inline slab copy with the best online contractor.

---

## 4. Measurement Protocol & Frozen C2 Decision Rules

- **Builds:** (1) `baseline` (`--release`, default x86-64); (2) `jcc` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`, removing Haswell JCC-32B lottery per `DECODER.md`); (3) `native` (`RUSTFLAGS="-C target-cpu=native"`).
- **Placement & Cache Regimes:** Single pinned core (`taskset -c 0`), `n = 11` interleaved alternating rounds (with 1 unrecorded warm-up round), measured in BOTH `WARM` and `COLD_64M` (`64 MiB` cache-eviction sweep between blocks/arms).
- **Clocks & Validity:** Record **both** per-thread CPU time (`/proc/thread-self/schedstat` field 0, `#![forbid(unsafe_code)]`, resilient to concurrent-peer devbox CPU steal) and monotonic wall time side-by-side in every raw TSV. A cell is **`VALID`** iff `cpu_spread = max/min <= 1.25` for both candidate and control; `DISJOINT_FASTER` requires `max_cand < min_ctrl`.
- **Hard Exactness Gate (Stage 0, Q1, Q2):** `0` mismatches across all synthetic/exhaustive tests, `233/233` Wikidata blocks, all guard corpora, and `>= 10` malformed/corrupt bzip2 streams (`ErrorKind`-identical to `mibz2::decode`).
- **Frozen Q1 Rule (Prebuilt Open-Fallback Rescue of `#2257` Q1):**
  - **Q1 PASS:** At least one $U_1 = 0$ ($\tau \ge 2$) Open-fallback selective hybrid cuts visits $\ge 45\%$ vs `ctrl_mirror_open` and achieves median thread-CPU ratio `<= 0.70` vs `ctrl_mirror_open` with `DISJOINT_FASTER` in `4/4` valid `{baseline, native} × {WARM, COLD_64M}` cells.
  - **Q1 OBSTRUCTION:** No tested $U_1 = 0$ Open-fallback hybrid achieves `<= 0.85` vs `ctrl_mirror_open` on prebuilt emission.
- **Frozen Q2 Rule (Paid End-to-End Online Composition vs `ctrl_prod_open`):**
  - **Q2 PASS:** At least one paid online variant achieves:
    1. Full paid (`C + E + Rle1 + CRC`) median thread-CPU ratio **`<= 0.95` vs `ctrl_prod_open`** with `DISJOINT_FASTER` across all valid `{baseline, jcc, native} × {WARM, COLD_64M}` cells on `116` held-out Wikidata blocks;
    2. Peak per-block working-set bytes `<= 1.10x` `ctrl_prod_open` (`<= +64 KiB/block` excess over `ctrl_prod_open`);
    3. Guard non-regression: `<= 1.05x` on `guard_runs`, `guard_random`, `guard_text`, `guard_records` (and `0` exactness/error failures).
  - **Q2 SCOPED OBSTRUCTION:** Every tested paid variant fails the `<= 0.95` paid gate (or exceeds the memory/guard bound), with full raw phase-ledger evidence establishing the exact construction-vs-emission gap and remaining lever (or lower bound).
