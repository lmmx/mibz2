# Pre-Data Protocol: Two-Stage `Open(L)`-Contracted First-Return Construction for `top_3gram_flat_c32_1lane` (`v5a`–`v5e`)

- **Investigation:** `permutation-constructor-golf--open-contracted-top3gram`
- **Mechanism:** `open-strip-contracted-trigram-induction`
- **Base commit (`origin/master`):** `f9113c954811e66c2ed2142f51a298cb6a5c780b`
- **Draws on:**
  - `frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md` (`v4d_endpoint_direct7`, current online record)
  - `research/permutation-constructor-probes/top3gram-flat-c32/src/open_core.rs` (`ctrl_open_fwd_4lane`)
  - `frontier/atlas/products/2026-12-01-kgram-flat-frontier.md` (`top_3gram_flat_c32_1lane`)
- **Safety:** `#![forbid(unsafe_code)]`; standalone crate under `research/permutation-constructor-probes/open-contracted-top3gram/`; zero edits to `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, `research/permutation-compression/`, or `frontier/atlas/catalog.json`.

## 1. Exact Target Contract & Mathematical Basis

Target product: exact `top_3gram_flat_c32_1lane` (`FlatSpanMap`, `AnchorGeom`, `consume_flat_c32_1lane`, density guard `m * 200 >= n`, Open admission `open_cap`):
- Given maximal BWT $L$-run records (`records: &[u16]`, length $n$, marked row $p = \text{orig\_ptr} < n$), discover the canonical lexicographically-first longest 3-gram $F$-interval $[l_3, r_3)$ (tie-breaking on smallest $l_3$).
- Let $A = [l_3, r_3) \cup \{p\}$, indexed in `AnchorGeom` order ($0 \dots m_3 - 1$, where $m_3 = |A|$).
- Output `(edges, extra, spans, spelling)` encoding for every anchor $u \in [0, m_3)$ its exact forward (`FL`) first-return target anchor $v \in [0, m_3)$ and canonical deduplicated forward emitted byte word $W_A(u)$.

**Exact Nested First-Return Transitivity (Theorem):**
Let $V_1 \subseteq \{0, \dots, n-1\}$ be the retained row set of `Open(L)` obtained by retaining every thin maximal $L$-run (width $\le L$) **and** retaining every row of $A = [l_3, r_3) \cup \{p\}$ (splitting any thick strip overlapping $[l_3, r_3)$ or $p$ at the at most three boundary coordinates $\{l_3, r_3, p\}$ so $A \subseteq V_1$).
Let $(\pi_1, W_1)$ be `Open`'s exact forward (`FL`) labelled first-return map on $V_1$ (`m_1 = |V_1|`).
Then:
1. Because `Pass::take` assigns retained ranks in strictly increasing row order $0 \dots n-1$, the retained ranks of $[l_3, r_3)$ in $0 \dots m_1 - 1$ form a **single contiguous interval** $[a_{\text{lo}}, a_{\text{hi}})$ of length $r_3 - l_3$, and $p$ has a single retained rank $\text{mark}_1 \in [0, m_1)$.
2. The first-return map of $(\pi_1, W_1)$ on $A \subseteq V_1$ equals the first-return map of $(\text{FL}, F)$ on $A$ **anchor-for-anchor and byte-for-byte** on every permutation (single-cycle, multicycle, periodic, $p \in [l_3, r_3)$, $p \notin [l_3, r_3)$, empty $[l_3, r_3)$).
3. Because $\pi_1$ is a bijection on $V_1$, chasing from every $a \in A$ until returning to $A$ visits each vertex of $V_1$ **at most once**: total contracted chase steps across all anchors in a block are $\le m_1$ ($\approx 0.16\text{--}0.19\,n$, a $\sim 5.5\text{--}6.2\times$ reduction from $n$ without linked-list elimination of the $\sim 60\text{k}$ thin runs or a $24\text{ B} \times 65\text{k}$ L2-overflowing `NarrowNode` array).

## 2. Matched Comparators & Frozen Splits

All comparators are compiled into the **same binary** via verbatim source reuse (`#[path = "../../top3gram-flat-c32/src/..."]`):
- `ctrl_open_fwd_4lane`: production-mirror `Open` + 4-lane forward consumer (`open_core.rs`).
- `v0_fl_chase`: exact reference oracle for per-anchor parity.
- `v2_back_trie_mlp4`: PR #2132 online baseline (`constructors.rs`).
- `v4d_endpoint_direct7`: 2026-12-02 online record (`endpoint_v4b.rs`).

Frozen corpora & splits (identical to `#992`, `#2132`, `#2260`):
- **Canonical Wikidata:** `wikidata.bz2` (`SHA-256 = 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 233 Open-admitted):
  - **Train / Dev (`wikidata[0..117]`):** first 117 Open-admitted blocks (variant iteration & `L` selection only).
  - **Held-out Confirmation (`wikidata[117..233]`):** last 116 Open-admitted blocks (`104,398,845` B, `2,832,044` anchors, `422,682` words, `36,826,904` B exact persistent rep). Never used for tuning.
- **Exactness suite:** `3` malformed inputs (`n=0`, `p>=n`, record-sum mismatch), `5,039` exhaustive $n=1\dots 6$, `642` binary $n=1\dots 6$, `14` synthetic/multicycle/periodic, `24` guard blocks, and all `431/431` Wikidata blocks (`233` admitted + `198` forced non-admitted).
- **Guard suite:** `guard_runs` (`8 x 200k`), `guard_random` (`8 x 100k`, forced Open), `guard_text` (`8 x 40k`, synthetic JSON-like BWT).

## 3. Finite Variant Budget (Max 5 Variants on Dev Split)

1. **`v5a_open16_chase1`:** `discover_top_3gram_bnb` + `Open(L=16)` protecting $A$ (`OutQ16` + `Narrow` endpoint induction + `wire_forward_outq`) + single-lane contracted forward chase on `edges[0..m_1]` with 1-hop direct `open_code -> word_id` table.
2. **`v5b_open_mlp_memo`:** Multi-lane (`K = 4, 8`) contracted forward chase hiding L2/L3 latency + canonical 2-hop `(c1, c2) -> word_id` memo + zero-double-copy direct-into-`spelling` rollback deduplication + `L in {8, 12, 16, 24, 32}` sweep on dev split.
3. **`v5c_fused_pass1_outq`:** Fuse discovery counts/runs with `Open(L*)` Pass 1 (eliminating redundant passes over `records`), chunked fast `OutQ` push for protected runs (`w > 16` inside `[l3, r3)`), and fast inline-word append (`len <= 16` direct slice copy).
4. **`v5d_band_direct` (optional, if `v5c` phase ledger justifies):** Eliminate `OutQ16` + `wire` overhead or exploit band-run coalescing on `V_1` (e.g. direct interval/parallel-anchor chase or thin-only contraction).
5. **`v5e_open_soa_endpoint` (optional, if `induced` dominates `v5c`/`v5d`):** Unpacked SoA endpoint links inside Stage A `Open(L*)` (still 100% safe Rust, strictly standalone in this probe) to measure total paid `C` and `C+E` headroom.

Stop iterating early if a variant already decisively passes Rule A and marginal gain of the next variant is `< 5%`, or after 5 variants. Freeze one selected `v5*` winner (plus `v5a` ablation if informative) before running held-out confirmation.

## 4. Measurement Contract & Frozen Decision Rules

Because concurrent peer workloads may share the 2-vCPU VM, we record **both**:
1. **Deterministic Valgrind Callgrind (`Ir` + `--cache-sim=yes`):** exact instruction counts and simulated i9-10900K caches (`32 KiB 8-way L1d`, `256 KiB 4-way L2`, `2 MiB 16-way LL` 8-worker slice) on held-out `wikidata[117..233]` (`ctrl4`, `v2`, `v4d`, frozen `v5` winner). 100% immune to host CPU contention.
2. **Paired interleaved wall-clock timing (`n = 7` rotating repeats, `WARM` and `EVICT64` `64 MiB` flush, pinned `taskset -c 0`, both baseline x86-64 and `-C target-cpu=native` + JCC-32B aligned control):**
   - Cell validity gate: `ctrl_open_fwd_4lane` `C+E` `max/min <= 1.25` (at most 1 retry per `VOID` cell; all `VOID` files retained append-only).
   - Full cost accounting: `C = discover + open_stage + chase_dedup + pad`, `E = consume_flat_c32_1lane`, peak length-based scratch bytes, and exact persistent representation bytes.

**Frozen Decision Rules:**
- **Rule 0 (Exactness & Safety):** `0` failures across all malformed, exhaustive, binary, synthetic/multicycle, guard, and `431/431` Wikidata checks (per-anchor `(next_anchor, word_slice)` exact parity vs `v0_fl_chase` and byte-identical decode vs `mibz2::bwt::walk`). Any failure disqualifies the variant.
- **Rule A (New Online Constructor Record vs `v4d_endpoint_direct7`):**
  1. `C(v5) <= 0.80 x C(v4d)` with zero repeat overlap in all `VALID` held-out wall cells;
  2. Deterministic Callgrind `Ir(C_v5) <= 0.80 x Ir(C_v4d)` on held-out `wikidata[117..233]`;
  3. Average length-based peak scratch `< 0.60 x scratch(v4d)` (`< 1,464 KiB/blk` vs `v4d`'s `2,439.7 KiB/blk`).
- **Rule B (Paid Break-Even vs `ctrl_open_fwd_4lane`):** `C+E(v5) <= 0.95 x C+E(ctrl4)` with zero repeat overlap in all `VALID` held-out cells. Passing Rule A while failing Rule B is recorded honestly as a **new online constructor record below paid break-even** with full phase attribution of the residual gap.
- **Rule C (Guards):**
  - `guard_runs`: `8/8` declined, `0` Phase-2 work, `C+E <= 1.05 x ctrl4` (VALID cells).
  - `guard_random`: `8/8` declined, `0` Phase-2 work, `C+E <= 1.15 x ctrl4` (VALID cells).
  - `guard_text`: honest disclosure of `U_1/n` and `C+E` ratio without altering the target product contract.
