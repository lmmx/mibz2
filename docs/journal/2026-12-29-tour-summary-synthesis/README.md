# Consecutive Tour-Summary Synthesis Laboratory (CEGAR + AutoLifter + Morita Inversion)

- **Date:** 29 December 2026
- **Programme source:** `docs/journal/2026-12-29-performance-interfaces/README.md` (§4, `118c52c7b`) and `docs/journal/2026-12-29-performance-theory-gaps/` (`44072e6c3`)
- **Research branch:** `research/tour-summary-synthesis-lab` (base `origin/master` `44072e6c3`)
- **Code & raw evidence:** `research/synthesis/tour-summary-lab/` (`oracle.py`, `grammar.py`, `cegar.py`, `autolifter.py`, `morita.py`, `pricing.py`, `adversarial_audit.py`, `run_all.py`, and `results/iter{1..4}_*/`)
- **Scope boundary:** Research branch only. Zero edits to `src/`, `Cargo.toml`, `frontier/atlas/catalog.json`, CI workflows, or workstation queues; no physical dispatch; does not duplicate ongoing BWT throughput or fused Huffman work.
- **Reproduce end-to-end (~10 s, Python 3 stdlib only):** `python3 research/synthesis/tour-summary-lab/run_all.py`

---

## 1. Problem Formulation and Lean-Faithful Semantic Domain

Let $G = (m, \Psi, \mathrm{word})$ be a retained first-return system matching `LeanBwt.Observability.WiringChase.WiredGraph` (`research/lean-bwt/LeanBwt/Observability/WiringChase.lean`) and `LeanBwt.Inversion` (`Inversion.lean`), where:

- $\Psi \in \mathrm{Sym}(\{0,\dots,m-1\})$ is the forward first-return permutation (`S.flip.eval`),
- $\mathrm{word} : \{0,\dots,m-1\} \to \Sigma^*$ assigns a return word to each retained row (non-empty for every BWT first-return graph; empty words permitted only in the generalized `weighted-orbit-slicing` regime),
- a **consecutive tour segment** is a morphism $\sigma = (G, u, k)$ ($k \ge 1$) in the path category of $G$ with entry row $\mathrm{entry}(\sigma) = u$, exit row $\mathrm{exit}(\sigma) = \Psi^k(u)$, step count $k$, and emitted pre-RLE1 word
  $$W(\sigma) = \mathrm{word}(\Psi(u)) \mathbin{+\!\!+} \mathrm{word}(\Psi^2(u)) \mathbin{+\!\!+} \cdots \mathbin{+\!\!+} \mathrm{word}(\Psi^k(u)),$$
- two consecutive segments compose legally ($\sigma_1 \bowtie \sigma_2$) iff $G_1 = G_2$ and $\mathrm{exit}(\sigma_1) = \mathrm{entry}(\sigma_2)$, yielding $\sigma_1 \diamond \sigma_2 = (G, u_1, k_1 + k_2)$; closed orbit segments ($\mathrm{entry}(\sigma) = \mathrm{exit}(\sigma)$) admit periodic powers $\sigma^q = (G, u, qk)$ for any $q \ge 1$.

Exact readout (`oracle.py`) mirrors `Inversion.lean` line 44 and `ChaseSpelling.lean` `unrleList` (`src/rle.rs` `unrle_scalar`):

$$\mathrm{tourReadout}(G, p_0, r_0, n) = \bigl(\mathrm{drop}(|\mathrm{word}(p_0)| - r_0,\ \mathrm{word}(p_0)) \mathbin{+\!\!+} \mathrm{tourWords}(G, p_0, \dots)\bigr)[0..n),$$

followed by streaming bzip2 RLE1 over the 1,025 states $\{\mathrm{IDLE}\} \sqcup (\{0,\dots,255\}\times\{1,2,3,4\})$, returning `None` (`RunUnfinished`) on terminal state $(c, 4)$.

The benchmark universe (`oracle.py`, 16 graphs, 247 segments) verifies exact `tourReadout_bwt` recovery on 7 real BWT first-return blocks — including primitive blocks with $r_0 > 0$ (`banana`), periodic multi-cycle blocks requiring wraparound (`abab`, `a^6`, `aabaab`), RLE1 count bytes `0x00`/`0xff`, and the `ChaseSpelling.lean` `RunUnfinished` collision pair (`[0,1,1,1,1]` vs `[0,2,2,2,2]`) — plus 9 targeted synthetic graphs (seam quartets, monochrome vs non-monochrome separators, 5-phase $0^m$ non-sync, `QF4` `next_after_head_byte` separator, start-inside-word twins, multi-cycle isomorphism, and generalized empty-word orbits).

### Five Atlas Consumers Evaluated

| ID | Consumer | Exact Observation Contract |
|---|---|---|
| `C1_TourSpell` | Pre-RLE1 tour spelling | Exact bytes under `r0` start-inside-word, `take n` truncation, periodic wraparound, and legal left/right join endpoints `(entry, exit)`. |
| `C2_ByteSlice` | Byte-boundary locator | Exact `(s, Ψ^s(entry), t)` boundary query for arbitrary offset `q`, generalizing `weighted-orbit-slicing` across empty/variable words and wraparound. |
| `C3_QuartetFree` | Composable RLE1-free span certificate | Exact predicate `has_quartet(pre ++ s ++ suf)` across arbitrary left/right/two-sided continuations and periodic powers `s^q` (the missing compositional primitive behind `R1 interior certificates`). |
| `C4_RLE1Action` | Composable RLE1 state+length action | Exact `(exit_state, emitted_len)` over all 1,025 incoming RLE1 states under arbitrary concatenation and periodic powering. |
| `C5_ClippedTourRLE1` | Full clipped block decode (`r0` + `take n` -> RLE1) | Exact `unrle_complete` output and `RunUnfinished` verdict under start-inside-word `r0`, wraparound, and arbitrary `take n` prefix cuts inside a segment. |

---

## 2. Bounded Representation Grammar and Preserved Failed Grammars (Iteration 1: CEGAR)

`grammar.py` defines 30 typed atoms across four categories: navigation (`byte_len`, `exit_row`, `entry_row`, `step_count`, `closes_cycle`, `entry_word_len`, `entry_word_bytes`, `first_word_len`, `last_word_len`), spelling recipes (`recipe_hash`, `recipe_row_span`, `recipe_token_seq`, `recipe_concat_dag`, `recipe_flat_bytes`), quartet-freeness (`has_quartet`, `head_byte`, `head_run_cap3/4`, `tail_byte`, `tail_run_cap3/4`, `is_mono_short`, `all_same`, `rle_qf3`), and RLE1 actions (`next_after_head_byte`, `idle_rle_exit`, `idle_rle_len`, `rle_qf4`, `rle_twotrack`, `rle_fivecase`, `rle_hybrid_qf4_2t`).

`cegar.py` implements observational-equivalence and congruence refutation (`LeanBwt.Observability.Basic.not_coarser_of_witness`) backed by a persistent witness cache (`results/iter1_cegar/witnesses.json`) and an append-only failed-grammar log (`results/iter1_cegar/failed_grammars.json`). Starting literally from `README.md` §4's `(byte_len, exit_row, recipe)` baseline across 40 candidate schemas:

- **40 schemas tested:** 4 refuted structurally (missing/non-invertible recipe), **6 refuted directly by cached witnesses with zero oracle calls**, 15 refuted by new minimal oracle witnesses (`W001`–`W015`), and 15 survived.

### Selected Minimal CEGAR Witnesses (`results/iter1_cegar/witnesses.json`)

| Witness | Consumer | Refuted Baseline Schema | Separating Continuation | Diverging Outputs | Graph Scope Note (Audit 3) |
|---|---|---|---|---|---|
| `W001` | `C1_TourSpell` | `(byte_len, exit_row, recipe_concat_dag)` | Left join expecting `entry=0` (`bwt_a6_per@0+1` vs `syn_mono_sep@4+1`) | `entry=0` vs `4` | Cross-graph; see §2.1 |
| `W002` | `C1_TourSpell` | `(... + entry_row)` | `start_inside_word(p0=0, r0=1, take_n=2)` | `b'ba'` vs OOB | Cross-graph + empty-word |
| `W003` | `C1_TourSpell` | `(... + entry_row, entry_word_len)` | `start_inside_word(p0=3, r0=1, take_n=2)` (`b'bb'` vs `b'aa'`) | `b'ba'` vs `b'aa'` | Cross-graph; forces `entry_word_bytes` |
| `W005` | `C2_ByteSlice` | `(byte_len, exit_row, entry_row)` | `endpoint_query(q=1, visit_horizon_count)` | `steps=1` vs `2` | Cross-graph + empty-word |
| `W009` | `C3_QuartetFree` | `(has_quartet, head_{b,r3}, tail_{b,r3})` | Two-sided `context(pre=b'a', suf=b'aa')` (`b'a'` vs `b'a..a'`) | `True` vs `False` | Intra-word monochrome obstruction |
| `W011` | `C4_RLE1Action` | `(idle_rle_exit, idle_rle_len, tail_{b,r4})` | Pending state `(0, 4)` (`b'pq'` vs `b'zq'`) | `len=113` vs `123` | First byte acts as count |
| `W012`/`W014` | `C4_RLE1Action` / `QF` | `(byte_len, rle_qf3)` | Seam state `(97, 2)` (`b'aaba'` vs `b'aaca'`) | `len=101` vs `102` | **Intra-graph** (`syn_qf_nextbyte`); forces `next_after_head_byte` |
| `W015` | `C5_ClippedTourRLE1` | `(byte_len, exit_row, entry_row, recipe_concat_dag)` | `start_inside_word_rle1(p0=0, r0=1)` | `b'ba'` vs OOB | Plus structural refutation of `rle_twotrack`/`rle_fivecase` without sliceable recipe |

### 2.1 Critical Scope Qualification: Intra-Graph BWT vs Graph-Oblivious Combinators

Independent Audit 3 verified all 15 witnesses (0 spurious) and established an essential mathematical boundary:

- Inside **one fixed non-empty BWT first-return graph** $G$ (true for 100% of real BWT blocks):
  1. `entry_row` uniquely determines `entry_word_bytes` by indexing `G.words[entry_row]`.
  2. Because $\Psi$ is a bijection and every word has $|\mathrm{word}(v)| \ge 1$, `(exit_row, byte_len)` mathematically determines `(entry_row, step_count)` by walking backwards along $\Psi^{-1}$ while summing word lengths.
- **Why `entry_row`, `step_count`, and `entry_word_bytes` remain necessary for composable summaries:** recovering `entry_row` from `(exit_row, byte_len)` requires $O(\text{steps})$ backward hops through $G$. Any **graph-oblivious $O(1)$ binary combinator** $\mathrm{comb}(S_1, S_2)$ — or any summary supporting generalized empty-word orbits (`weighted-orbit-slicing`) — cannot recover them without carrying them explicitly.

---

## 3. AutoLifter CEGIS Decomposition (Iteration 2a)

`autolifter.py` implements Ji et al.'s (TOPLAS 2024, arXiv:2202.12193) two decomposition rules inside a full adversarial **CEGIS loop**:

1. **Component Elimination:** recursively closes the current lifted tuple `known` by picking the first non-closed component $g \in \mathrm{known}$ and lifting $g(s_1 \diamond s_2)$.
2. **Variable Elimination (Observational Covering + Weighted Minimum Test Cover):** extracts relational conflict pairs $((s_1, s_2), (t_1, t_2))$ where `known` collides yet $g(s_1 \diamond s_2) \ne g(t_1 \diamond t_2)$, prunes dominated atoms via observational covering (AutoLifter §4.3), and solves exact branch-and-bound minimum-bit test cover (`README.md` §2). If $\bigcup_{a \in L_{\text{aux}}} \mathrm{Cover}(a)$ misses a conflict, AutoLifter emits a **Finite-Grammar Impossibility Certificate**.
3. **Adversarial CEGIS Verifier + Minimality Check (Theorem 5.8):** every lift synthesized on the seed corpus is challenged against an exhaustive adversarial pool (all words of length 1..3 over $\{0,1,2\}$, RLE1 interior-quartet twins, multi-empty-word graphs, and the 1-row empty fixed point). Any counterexample is injected back into the working set until verified or proved impossible.

### Summary of All 8 Lifting Tasks (`results/iter2_synthesis/autolifter_results.json`)

| Task | Grammar Scope | Outcome | Synthesized Lift (or Uncovered Impossibility Witness) | Bits / B | CEGIS Iters (Overfits Caught) | Thm 5.8 Minimal |
|---|---|---|---|---:|---:|:---:|
| `L1a` | `has_quartet` w/o mono flag | **IMPOSSIBLE** | `("b","b") -> h=2` vs `("bab","b") -> h=1` | — | 1 (0) | — |
| `L1b` | `has_quartet` full boundary | **SYNTHESIZED** | `(has_quartet, all_same, head_{b,r3}, tail_{b,r3})` (`QF3`) | 22 b / 3 B | 1 (0) | True |
| `L2a` | `QF4` RLE1 w/o `next_after_head` | **IMPOSSIBLE** | `("aa","aaba") -> 103` vs `("aa","aaca") -> 104` | — | 1 (0) | — |
| `L2b` | `QF4` RLE1 on QF inputs | **SYNTHESIZED** | `(byte_len, head_{b,r3}, next_after_head_byte, tail_{b,r3})` | **60 b / 8 B** | 4 (**3**) | True |
| `L3a` | General RLE1 boundary-only | **IMPOSSIBLE** | `0^3 + [0,1,0,0,0,0,0,2]` (`10`) vs `0^3 + [0,1,1,1,1,0,0,2]` (`11`) | — | 4 (**3**) | — |
| `L3b` | General RLE1 w/ monoids | **SYNTHESIZED** | Selects `rle_hybrid_qf4_2t`, pruning `rle_twotrack`/`rle_fivecase` | 80 b* | 1 (0) | True |
| `L4a` | `ByteSlice` w/o `step_count` | **IMPOSSIBLE** | 1-row empty fixed point `(0+1, 0+1)` vs `(0+1, 0+2)` | — | 4 (**3**) | — |
| `L4b` | `ByteSlice` full nav | **SYNTHESIZED** | `(exit_row, byte_len, step_count)` | 96 b / 12 B | 2 (**1**) | True |

*\*Modeling caveat (Audit 3): `L3b` prefers `rle_hybrid_qf4_2t` over `rle_twotrack` solely on fast-path `summary_bits` (32 vs 176) without charging `byte_len` or cold-pool bytes inside the atom weight; and keeps the seed targets `idle_rle_exit`/`idle_rle_len` in the tuple.*

### Two Genuine Findings from AutoLifter

1. **Why an Adversarial CEGIS Verifier Is Non-Negotiable:** Across 8 tasks, inductive synthesis on the seed corpus produced **10 spurious overfits** (e.g., `first_word_len` separating empty-word tours on a 1-graph seed; boundary-only atoms accidentally separating 12-word RLE1 seeds). Every single overfit was caught and refuted by the adversarial verifier — turning 2 false passes (`L3a`, `L4a`) into exact finite-grammar impossibility certificates.
2. **28-Bit `QF4` Micro-Discovery (`L2b`):** AutoLifter dropped `is_mono_short` / `all_same` from the quartet-free RLE1 lift because, for every non-empty quartet-free segment ($1 \le h \le 3$),
   $$\mathrm{is\_mono}(s) \iff L = h = \mathrm{head\_run\_cap3}(s).$$
   Thus the **entire exact RLE1 action over all 1,025 incoming states** for any non-empty quartet-free segment packs into **28 bits** beyond `byte_len: u32`:
   $$\underbrace{\text{head\_byte}}_{8\text{ b}} \;\|\; \underbrace{\text{next\_after\_head\_byte}}_{8\text{ b}} \;\|\; \underbrace{\text{tail\_byte}}_{8\text{ b}} \;\|\; \underbrace{h}_{2\text{ b}} \;\|\; \underbrace{t}_{2\text{ b}} = 28\text{ bits},$$
   leaving **4 spare tag bits** in a single `u32` (1 bit distinguishes inline `QF4` from a 31-bit index into the cold `TwoTrackNF` pool!). **Mandatory empty-segment guard (Audit 1):** on `b""`, $L = h = 0$ would falsely satisfy $L = h$; implementations must guard $L = 0$ (or encode empty via $h = 0$).

---

## 4. The `QF4` Submonoid, Lossless Promotion, and Morita Automatic Inversion (Iteration 2b)

### Theorem (Exact 28-bit Quartet-Free RLE1 Submonoid & $O(1)$ Lossless Promotion)

Let $s \in \Sigma^+$ be any non-empty quartet-free byte string (no $c^4$ substring), with length $L = |s|$, initial run $a^h$ ($1 \le h \le 3$), $d = s[h]$ if $L > h$ (else $0$), and final run $b^t$ ($1 \le t \le 3$).

1. **Exactness over all 1,025 RLE1 states:** Every entering state $q \in \{\mathrm{IDLE}\} \sqcup (\Sigma \times \{1..4\})$ has exact `(exit_state, emitted_len)` given in $O(1)$ by `(L, a, d, b, h, t)` (`grammar.qf4_eval`), using **zero extra unbounded counters beyond $L$** (compared to `cut-cocycle-decoder`'s general lower bound $r = 2$ counters $(N, D)$).
2. **$O(1)$ Closure & Lossless Promotion:** For quartet-free $s_1, s_2$:
   - If $b_1 \ne a_2$ or $t_1 + h_2 < 4$, then $s_1 \mathbin{+\!\!+} s_2$ is quartet-free and its `QF4` record is computed in $O(1)$ arithmetic (`qf4_compose_closed`).
   - Otherwise ($b_1 = a_2$ and $t_1 + h_2 \ge 4$, a seam quartet), each side promotes **losslessly in $O(1)$ with zero byte scans** into `cut-cocycle`'s two-track normal form (`qf4_promote_to_twotrack`):
     - if $L = h$: `("run", a, h)`;
     - if $L > h$: `("brk", a, h, (b, t), IDLE if rem == 0 else (b, min(t, rem)), L, d - 1)` where $\mathrm{rem} = L - h - 1$.
     Composing the promoted forms yields the exact `TwoTrackNF` of $s_1 \mathbin{+\!\!+} s_2$.

### Morita Automatic Weak Right Inversion (`morita.py`)

By Morita et al. (PLDI '07, Theorem 3.3), if $h$ admits both leftwards and rightwards single-step definitions and a weak right inverse $h^\circ$ ($h(h^\circ(q)) = q$), then $q_1 \odot q_2 = h(h^\circ(q_1) \mathbin{+\!\!+} h^\circ(q_2))$ automatically derives the associative binary combinator. Our laboratory establishes a sharp dichotomy:

- **Regime M1 (`QF3` — Literal Byte-String Morita Succeeds):** Every reachable `QF3` state has a literal byte-string weak right inverse of length $\le 7$ bytes (worst case $a^3 \mathbin{+\!\!+} \mathrm{sep} \mathbin{+\!\!+} a^3$). Verified on 1,092 left/right folds, 1,092 WRI roundtrips, 14,400 pair homomorphisms, 1,728 associativity triples, and 200 periodic powers (0 failures).
- **Regime M2 (`QF4` — Literal Obstruction & Symbolic Weighted-Token Lift):** Over a finite byte alphabet $\Sigma$, **naive literal byte-string Morita inversion fails** for any summary carrying an unbounded length counter $L$ (`QF4`, `TwoTrackNF`, `ByteSlice`), because any literal string realizing length $L$ has length $\Omega(L)$, destroying $O(1)$ combination. Lifting $h^\circ$ to **symbolic weighted tokens** (`Lit(b)`, `Spacer(count, first_b, last_b)`) yields an $O(1)$ weak right inverse of **$\le 8$ tokens for any $L$ (verified at $L = 10^{12}$!)**, automatically deriving both `QF4` closure and lossless seam promotion to `TwoTrackNF`. Verified on 1,011 WRI roundtrips, 14,400 pair homomorphisms (918 automatic seam promotions), 67,779 direct oracle state checks, 816 periodic power checks, $L = 10^{12}$ seam promotion (`6 + 5` tokens), and periodic wraparounds `("aa")^(10^9) -> ("run", 97, 2e9)` vs `("aaba")^(10^9) -> ("qf4", 4e9, ...)`.
- **Regime M3 (Range Preconditions, Morita §4.3.4):** Explicit reachability assertions reject out-of-range `QF4` tuples ($h + t > L$, $d = a$, or $d = b$ with $L = h + t + 1$). Single-edge symbolic WRI derives `ByteSlice` composition directly.

---

## 5. Honest Constructor, Storage, Composition, and Application Pricing (Iteration 3 + Audit 4)

All counts are loaded directly from `research/cost-map/results/block-costs.tsv` (233 Open Wikidata blocks: $n = 209{,}697{,}662\text{ B}$, $m = 26{,}567{,}581$ rows, $\mathrm{bands} = 827{,}858$, $\mathrm{init\_nodes} = 1{,}802{,}974$, $\mathrm{puts} = 1{,}647{,}746$, $\mathrm{put\_bytes} = 32{,}908{,}218\text{ B}$, $\mathrm{long\_spells} = 1{,}707{,}792$, $\mathrm{rle1\_runs} = 12{,}026$) and anchored to `research/cost-map/results/i9-prices.json` (`10t_direct` RLE1 stage = `14.523 ms ×4` = **`3.631 ms ×1` active core-ms**; fused L1 settle = `0.095 ns/B`). Analytical combine times (`qf3 = 1.5 ns`, `qf4 = 2.0 ns`, `2T = 6.0 ns`, `5C = 15.0 ns`, `leaf_init = 0.6 ns`, `fsm = 0.45 ns/B`) are **explicitly unmeasured paper estimates**.

### 5.1 Fair `u32`-Aligned RLE1 Monoid Comparison (`results/iter3_pricing/pricing_report.json`)

On bzip2 blocks ($\le 900\text{ KiB}$, max RLE1 output $< 45\text{ MB} < 2^{32}$), `u32`-aligned layouts are: `FiveCase = 32 B` (`31 B` logical), `TwoTrackNF = 16 B` (`14 B` logical; `24 B` aligned for `u64`), and `Hybrid(QF4 | 2T)`:
- **Standalone (`8 B` inline + `16 B` cold on $1 - p_{\mathrm{QF}}$):** charges its own `byte_len: u32`. Beats `TwoTrackNF (16 B)` iff **$p_{\mathrm{QF}} > 50\%$** (up to **$2.0\times$** smaller).
- **Incremental (`4 B` inline + `16 B` cold on $1 - p_{\mathrm{QF}}$):** co-stored with a tour summary already carrying `byte_len: u32`. Beats `TwoTrackNF (16 B)` iff **$p_{\mathrm{QF}} > 25\%$** (up to **$3.7\text{--}4.0\times$** smaller; or **$5.1\text{--}5.5\times$** vs `u64` `22/24 B` `cut-cocycle`).

At `band_puts_828K`, **all three** monoids are fairly priced using bottom-up `puts + init_nodes` construction. At `chunk_1KiB` and `lane_16perblk`, $p_{\mathrm{QF}}$ uses the **per-block Jensen-corrected Poisson mean** (correcting for heavy inter-block skew: `rle1_runs` ranges from `1` to `1,234`, median `29`, mean `51.6`, stdev `92.2`).

| Granularity (233 Open blks) | $p_{\mathrm{QF}}$ | `5C` 32B (KiB/blk) | `2T` 16B (KiB/blk) | `Hyb` std 8B (KiB/blk) | `Hyb` inc 4B (KiB/blk) | Build est (ms ×1): `5C` / `2T` / `Hyb` | Compose est (ms ×1): `5C` / `2T` / `Hyb` |
|---|---:|---:|---:|---:|---:|---|---|
| `edge_m_26.6M` (7.9 B) | 99.95% | 3,563.25 | 1,781.62 | 891.62 (`0.50×`) | 446.21 (`0.25×`) | 471.8 / 188.7 / 94.4 | 398.5 / 159.4 / 53.2 |
| `band_puts_828K` (39.8 B dict) | 98.55% | 111.03 | 55.52 | **28.56 (`0.51×`)** | **14.69 (`0.27×`)** | 25.80 / 10.97 / **4.47** | 24.72 / 9.89 / **3.39** |
| `chunk_1KiB_205K` (1 KiB) | 94.69% | 27.47 | 13.73 | **7.60 (`0.55×`)** | **4.16 (`0.30×`)** | 471.8 / 188.7 / 99.4 | 3.07 / 1.23 / **0.46** |
| `lane_16perblk_3.7K` (56 KiB) | 23.22% | 0.50 | **0.25** | 0.32 (`1.28×` LOSS) | 0.25 (`1.00×`) | 471.8 / 188.7 / 166.8 | 0.06 / 0.02 / 0.02 |

### 5.2 Tour-Spelling Recipes (`C1_TourSpell`) & `QF3` (`C3_QuartetFree`) Pricing Summary

- **`C1_TourSpell` recipes:** Every surviving recipe pays its true backing cost: `RowSpan` (`~597 KiB/blk` `(psi, words)`) defers all $m$ dependent hops to apply; `TokenSeq` (`TourTape`, `~369 KiB/blk`) pays $m$ hops at build; `ConcatDAG` (`NestedRef`, `~248 KiB/blk`) conserves $m$ leaf dereferences on non-periodic tours (`NestedRef.lean`) and wins exponentially ($O(\log q)$) **only** on periodic wraparounds; `FlatBytes` (`879 KiB/blk`) exposes the `README.md` §4 transcript-hiding trap.
- **`C3_QuartetFree` (`QF3`, 3 B / 4 B aligned):** At per-edge (`m = 26.6M`), build + combine is `~87 ms ×1` against a **`3.631 ms ×1`** RLE1 stage ceiling — explaining quantitatively from first principles why `R1 interior certificates` (`frontier/atlas/products/2026-12-20-carried-facts.md`) failed. Bottom-up at `band_puts` (`init_nodes + puts`) drops to an estimated `3.553 ms ×1` (`1.082 + 2.472 ms`, `~10.4 KiB/blk`) — barely below the `3.631 ms` ceiling with almost zero net margin, confirming **DO NOT PROMOTE** for the default 10T block-parallel decoder.
- **Uncharged overheads (Audit 4):** Hybrid cold-pool allocation/indirection, tag-branch misprediction, 28-bit unpack/repack shift-masking, cold cache misses, and within-block spatial clustering of RLE1 runs (unmeasured in `block-costs.tsv`) are all uncharged in the paper estimates above.

### 5.3 Decision Gate Verdict (`README.md` §4)

1. **Default 10T block-parallel Open decoder:** **DO NOT PROMOTE.** RLE1 is only `14.523 core-ms ×4` (`~1.45 ms` wall) and already fused into L1 settle (`0.095 ns/B` with CRC); no per-edge summary clears its budget, and no `C1` recipe removes the $m$ dependent chase hops.
2. **Algorithmic / reusable-library advance (intra-block parallel / grammar / DAG consumers):** **`Hybrid(QF4 | TwoTrackNF)` strictly dominates both `FiveCase` and `TwoTrackNF`** on every regime with $p_{\mathrm{QF}} > 50\%$ standalone ($> 25\%$ incremental), fitting all 3,553 bands/block inside a single 32 KiB L1d (`14.7–28.6 KiB/blk` vs `55.5 KiB/blk` `TwoTrackNF` and `111.0 KiB/blk` `FiveCase`), while honestly ceding coarse 56 KiB lanes (`p_QF = 23.2%`) back to plain `TwoTrackNF`.

---

## 6. Independent Adversarial Audit and Append-Only Corrections (Iteration 4)

A fresh independent reviewer executed `adversarial_audit.py` against all existing lab modules and cross-checked directly against the already-landed `research/synthesis/cut-cocycle-decoder/cutglue.py`. The pre-fix report is preserved append-only at `results/iter4_audit/audit_report_pre_fix.json`; post-fix results are at `results/iter4_audit/audit_report.json`.

- **Confirmed zero-failure core:** **372,075 / 372,075** `QF4` state evaluations across all 1,025 states; **363 / 363** `qf4_promote_to_twotrack == cutglue.nf_direct` structural identities and 28-bit packing roundtrips; **15,000** full-alphabet fuzz pairs (`1,432` seam promotions) + **10,000** associativity triples + **1,000** 5–10 segment chains; **29,964 / 29,964** Morita vs direct combine checks; **15 / 15** CEGAR witnesses, **4 / 4** AutoLifter impossibility certificates, **12 / 12** minimality witnesses, **10 / 10** overfit counterexamples; **12 / 12** TSV totals and **12 / 12** i9 anchors.
- **Concrete bugs found by audit and repaired:**
  1. Standalone `morita.qf4_sym_right_step` had 26 counterexamples when stepping a `"spacer"` token onto a *monochrome* `QF4` state with `first_b == a` (unreachable inside `qf4_morita_combine`, real on general token streams) — fixed (`0 / 384` post-fix).
  2. `qf4_sym_weak_right_inverse` lacked full Morita §4.3.4 range-precondition checks (`next_b == a`, `next_b == tail_b` with `L = h + t + 1`) — tightened and verified.
  3. `morita_verification.json` under-reported worst-case WRI lengths (`6` instead of true `7` bytes for `QF3` and `8` tokens for `QF4`) — worst-case witnesses added.
  4. `pricing.py` had a prose/table mismatch (`4.1` vs `4.944 ms`), double-counted bottom-up `puts`, compared incremental `u32` `QF4` against standalone `u64` `TwoTrackNF`, and omitted per-block Jensen Poisson correction — all corrected in `pricing.py` (0 discrepancies post-fix).

---

## 7. What This Laboratory Established That Prior Atlas Searches Did Not

1. **Unified mechanized CEGAR + AutoLifter + Morita pipeline for tour summaries:** Prior Atlas probes (`catalog.json`, `weighted-orbit-slicing`, `rle1-five-case-summary`, `cut-cocycle-decoder`, `crc-excursion-monoid`, `carried-facts` §R1, `2026-12-19-atlas-paper-priced-candidates`) each hand-crafted one representation. This lab mechanically refutes failed grammars with cached witnesses, proves finite-grammar impossibility certificates, catches inductive overfits via CEGIS, and derives combinators automatically via weak right inversion.
2. **Exact 28-bit `QF4` Quartet-Free RLE1 Submonoid + $O(1)$ Lossless Promotion to `TwoTrackNF`:** Sharpens `cut-cocycle-decoder`'s $r = 2$ general lower bound by proving $r = 0$ extra counters beyond `byte_len` (28 bits) suffice on the 98.5–99.95% quartet-free submonoid, with $O(1)$ zero-scan promotion at seam quartets — strictly dominating `FiveCase` and `TwoTrackNF` below the closed-form storage crossover ($p_{\mathrm{QF}} > 50\%$ standalone / $> 25\%$ incremental on `u32`).
3. **Exact Morita Inversion Boundary on Finite Alphabets + Symbolic Weighted-Token Fix:** Demonstrates concretely why literal byte-string Morita inversion fails ($\Omega(L)$) on length-carrying tour summaries while succeeding directly on `QF3` ($\le 7$ B), and shows how lifting weak right inverses to $\le 8$ symbolic weighted tokens restores $O(1)$ automatic combinator derivation (verified at $L = 10^{12}$).
4. **First-Principles Resolution of `R1` (`carried-facts`) and `C5` Truncation Obstructions:** Synthesizes the minimal 22-bit (`3 B`) composable `QF3` certificate that `R1` lacked, proves quantitatively why even `3 B` fails at per-edge granularity against `3.631 ms ×1`, and proves via CEGAR witnesses that `take n` truncation + `r0 > 0` strictly prevents dropping sliceable spelling recipes.

---

## 8. Checkpoint Ledger (`research/tour-summary-synthesis-lab`)

| Iteration | Commit | Contents |
|---|---|---|
| Base | `44072e6c3` | `origin/master` (includes `118c52c7b` performance-interfaces README) |
| Iter 1 | `48b6345a4` | `oracle.py`, `grammar.py`, `cegar.py`, `results/iter1_cegar/` |
| Iter 2 | `8d780e213` | `autolifter.py`, `morita.py`, `results/iter2_synthesis/` |
| Iter 3 | `600c4fa88` | `pricing.py`, `results/iter3_pricing/` |
| Iter 4 | `e724eb67a` | Independent `adversarial_audit.py`, pre/post-fix reports, `morita.py` & `pricing.py` fixes, `run_all.py` |
| Iter 5 | *(this commit)* | Technical journal (`README.md`) and separate explanation (`for-louis.md`) |
