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
| Iter 5 | `cfba8ab6a` | Technical journal (`README.md`) and separate explanation (`for-louis.md`) |
| Sync | `f454f7bb2` | Clean merge of `origin/master@2791a628` (v0.5.40) into `research/tour-summary-synthesis-lab` |
| Iter 6 | `f3fa20793` | Pre-implementation upper bounds & frozen 15% E2E gate (`intra_block_bounds.py`, `results/iter6_bounds/`) |
| Iter 7 | `599d6fc7b` | Zero-unsafe Rust prototype (`proto/`), Open fixtures, `default`+`jcc32` VM screens, Org3 K=1 dissection, adversarial C5 tests |
| Iter 8 | *(this commit)* | Independent adversarial audit (`audit_intra_block.py`, `results/iter8_audit/`), journal §§9–13, `for-louis.md` Part II, reviewed handoff |

---

## 9. Continuation on v0.5.40: Intra-Block Parallel Decoder Organizations (Iteration 6)

Starting from `research/tour-summary-synthesis-lab@cfba8ab6` merged cleanly onto **v0.5.40** (`origin/master@2791a628`, merge `f454f7bb2`), Iterations 6–8 test whether `Hybrid(QF4 | TwoTrackNF)`, its exact compositional summaries, and $O(1)$ promotion actually enable a materially different **intra-block parallel decoder organization** — rather than merely substituting the summary into the existing fused serial RLE1 path (whose ceiling is `14.523 core-ms ×4` = `3.631 ms ×1`, `0.36%` of `par_fused`).

- **Strict scope separation:** Zero edits to any cross-stage storage-plan file (`src/open/out_tail_tour.rs`, `src/open/out_tail_tour/*`, `src/placed/*`, `src/open/interval_rle.rs`), verified by `git diff origin/master` (0 lines). Only an off-by-default read-only extraction hook (`feature = "tour-lab-snapshot"`) was added to `Cargo.toml`, `src/lib.rs`, and `src/open.rs`. No production merge and no unregistered physical i9 run.
- **Frozen pre-implementation gate (`intra_block_bounds.py`, `results/iter6_bounds/bounds_report.json`):** Prototype and VM-screen *only* candidate organizations with a realistic end-to-end wall reduction of **$\ge 15\%$** on an actual critical path against the strongest v0.5.40 baseline (`OpenCells`/`out_tail_tour` for Open, `Segmented`/`Cooperative<K>` for non-Open, `par_fused` `99.1 ms` / `decode_parallel` `127.8 ms` for 10T multi-block), charging construction, live storage, movement, and synchronization together while retaining full `C5_ClippedTourRLE1` exactness (`r0 > 0`, `repeat_cycle`, `take n`, `RunUnfinished`).

### Pre-Implementation Organization Ledger (All Rejected Approaches Preserved)

| ID | Organization & Partitioning Scheme | Target Regime / Baseline | Charged Costs (Const / Storage / Move / Sync) | Realistic E2E Upper Bound | Pre-Impl Verdict |
|---|---|---|---|---:|---|
| `Org0` | Drop-in `Hybrid` substitution into serial fused RLE1 | 10T / 1T Open (`out_tail_tour`) | `19.2 + 14.5 us/blk` vs `15.6 us/blk` ceiling | `0.36%` (net regression) | **`REJECTED_PRE_IMPL`** |
| `Org1` | Multi-block 10T intra-block cut-glue (tail-drain + steady team split) | 10T Wikidata ×4 (`par_fused 99.1 ms`, `decode_parallel 127.8 ms`) | Steady-state 10×1 already fits `15.5 < 20 MiB` L3 (`tail_factor = 0.998`); sharpens `in-block-cut-glue-species` `0.71 → 0.43 ms` | `0.44%` (`0.34%` vs `decode_parallel`) | **`REJECTED_PRE_IMPL`** |
| `Org2` | Open parallel **DirectFold**: fold L1d `14.7 KiB` `Hybrid` word-dict during parallel chase (`N=96` anchors), resolve exact byte offsets, spell directly to contiguous output (zero 900 KiB staging) | Single/few-block Open (`B < P`, `out_tail_tour`) | Word-dict build + `164K` row folds (`~162 KiB` scratch), 0 staging copy, 2 barriers | `18–26%` paper bound (before real x86 fold cost) | `PASS_TO_PROTOTYPE` |
| `Org3A` | Open parallel **FusedSpec Contiguous**: parallel 8-lane chase + L1d-hot spell + speculative idle settle + `N=96` summaries + GF(2) CRC combine + head-only repair + parallel contiguous copy | Single/few-block Open (`B < P`, `out_tail_tour`) | `~906–980 KiB` staging, 2 barriers, `~195 us` parallel copy | `18–26%` (K=4) | `PASS_TO_PROTOTYPE` |
| `Org3B` | Open parallel **FusedSpec Vectored**: same as `Org3A` with zero-copy vectored slice delivery (`IoSlice` / chunk callback) | Single/few-block Open (`B < P`, `out_tail_tour`) | `~906–980 KiB` staging, 1 barrier, `0` copy | `20–30%` (K=4) | `PASS_TO_PROTOTYPE` |
| `Org4` | Band-level composition **without** chasing (`edges`-free shortcut) | Open blocks | Mathematically obstructed by `labelled-band-composition` power fragmentation ($B_k \to m$ within $\sim 32$ steps) + cycle-position blindness before chase | Obstructed | **`REJECTED_PRE_IMPL`** |
| `Org5` | Non-Open `Cooperative<K>` **Cut-Cocycle**: parallel LF build from `mtf::CHECKPOINT = 16384` + parallel 32-segment walk + fused reverse + speculative settle + GF(2) CRC combine | Non-Open single-block (`Segmented 1T` / `Cooperative<2/4>`) | `~4.4–5.4 MiB` scratch, parallel walk + settle + copy | Up to `16–29%` on Nov-2026 baseline (before 0.5.40 AVX2 re-check) | `PASS_TO_PROTOTYPE` |
| `Org6` | Fine-grained `N=450` anchor pipeline (`2 KiB` segments) | Single-block Open | `4.7×` higher glue/barrier/anchor overhead than `N=96` with negligible extra `QF4` gain | Strictly dominated by `N=96` | **`REJECTED_PRE_IMPL`** |

---

## 10. Zero-Unsafe Rust Prototype & Dual-Build VM Screen (Iteration 7)

The prototype crate `research/synthesis/tour-summary-lab/proto/` (`#![forbid(unsafe_code)]`, verified zero `unsafe` blocks) implements exact `TwoTrackNF` (16 B `u32`-aligned), 28-bit `QF4` + `HybridSummary` (8 B / 4 B incremental + cold pool), `FiveCase` (32 B `u32`-aligned), branchless precomputed GF(2) CRC-32 shift-combine (`crc_shift_zeros`, `crc_repeat_raw`), fused AVX2+PCLMULQDQ speculative settle (`crc::try_update_clean_rle1_with` + `rle::unrle` + `crc::update_with`), $O(\sigma)$ head-only seam repair without tail CRC rescan, a persistent zero-unsafe `SpinBarrier` worker team (`0.11–0.13 us` at `K=2`, `0.31–1.01 us` at `K=4`), and a zero-unsafe `AtomicContigWriter` (`Vec<AtomicU64>`).

**VM hardware disclosure (`lscpu`):** Intel Xeon @ 2.00 GHz (Skylake/Cascade Lake, AVX2 + AVX-512 + PCLMULQDQ), 4 vCPUs = **2 physical cores × 2 SMT threads** (`2 × 64 KiB` L1d, `2 × 2 MiB` L2). Every benchmark was executed on **both** `default` release and `jcc32` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`) builds, with 100% byte-for-byte + CRC-32 parity asserted on every timed run (`results/iter7_screen/vm_screen_{default,jcc32}.json`, `org3_dissection_{default,jcc32}.json`).

### 10.1 Real x86-64 Monoid Microbenchmark: Refuting Paper Estimates & The Sequential Promotion Trap

Measuring `W = 3,553` band-dictionary words across `114,024` operations refutes the unmeasured Iteration 3 paper estimates (`qf4 = 2.0 ns, 2T = 6.0 ns, 5C = 15.0 ns`) and reveals two decisive real-hardware effects:

| $p_{\mathrm{QF}}$ (Wikidata meaning) | `Hyb` Table (KiB) | `SEQ(1188)` `default` (`Hyb` / `2T` / `5C` ns) | `SEQ(1188)` `jcc32` (`Hyb` / `2T` / `5C` ns) | `TREE4` `default` (`Hyb` / `2T` / `5C` ns) | `TREE4` `jcc32` (`Hyb` / `2T` / `5C` ns) |
|---|---:|---|---|---|---|
| `100.00%` (quartet-free) | `13.88` | `10.26 / 16.23 / 10.02` | `9.09 / 16.89 / 9.64` | `6.15 / 11.91 / 2.95` | `6.48 / 13.30 / 2.86` |
| `99.96%` (per-row rate) | `13.91` | `13.49 / 17.29 / 10.49` | `12.66 / 17.39 / 9.59` | `6.27 / 13.50 / 3.08` | `6.18 / 13.56 / 2.92` |
| **`98.55%` (per-word rate)** | `14.69` | **`20.13 / 16.79 / 10.10`** | **`20.67 / 17.03 / 9.77`** | `7.02 / 13.94 / 3.11` | `6.84 / 13.13 / 2.88` |
| `94.69%` (1 KiB chunks) | `16.83` | `23.08 / 17.98 / 10.28` | `21.24 / 17.63 / 9.50` | `9.05 / 13.67 / 3.88` | `8.23 / 13.71 / 2.95` |
| `67.40%` (crossover) | `31.97` | `24.08 / 21.83 / 10.42` | `22.17 / 21.05 / 9.65` | `17.73 / 16.46 / 3.23` | `15.97 / 16.32 / 2.98` |
| `0.00%` (all promoted) | `69.39` | `18.15 / 17.06 / 9.76` | `19.70 / 18.01 / 9.72` | `15.18 / 12.61 / 2.89` | `16.47 / 13.52 / 3.04` |

1. **Branchless `FiveCase` Dominance:** `FiveCase` (32 B, 111 KiB) executes 5 branchless byte-table lookups + 5 integer adds with zero tag/modulo mispredictions, achieving **`2.86–3.88 ns`** on `TREE4` and **`9.34–10.49 ns`** on `SEQ(1188)` across *every* $p_{\mathrm{QF}} \in [0,1]$ — **`2.2–6.0×` faster than `Hybrid(QF4|2T)`** on `TREE4`.
2. **Sequential Promotion Trap:** In left-to-right folding across 1,188-word segments at Wikidata's word-level rate $p_{\mathrm{QF}} = 98.55\%$, $(0.9855)^{1188} \approx 2.9 \times 10^{-8}$, so the running accumulator promotes after $\sim 70$ words and then pays tag dispatch + `qf4_promote_to_twotrack` + `TwoTrackNF::compose` on the remaining $\sim 1{,}118$ words: **`Hybrid` (`20.1–20.7 ns`) LOSES to plain `TwoTrackNF` (`16.8–17.0 ns`, `0.82–0.83×`)**. Only short-span/bottom-up `TREE4` reduction (`6.8–7.0 ns` vs `13.1–13.9 ns`, `1.92–1.99×`) or $p_{\mathrm{QF}} \ge 99.96\%$ lets `Hybrid` beat `TwoTrackNF` in compute speed.

### 10.2 Open-Route VM Screen (`open_wikidata_like`, `open_rle_moderate` — 2 Full 900 KiB Open Blocks Each)

Deterministic Open fixtures (`generate_fixtures.py`, `fixtures/manifest.json`): `open_wikidata_like.bz2` ($n = 1{,}789{,}553$, $m = 163{,}840$, `QF4 = 114/192 = 59%` on `N=96` anchors) and `open_rle_moderate.bz2` ($n = 1{,}786{,}743$, $m = 164{,}351$, `QF4 = 28/192 = 15%`). Baseline is exact shipped v0.5.40 `out_tail_tour` (1T): `1,223.5 us` back / `3,587.0 us` E2E (`default`) and `1,229.8 us` back / `3,663.7 us` E2E (`jcc32`) on `open_wikidata_like`; `1,326.6 / 2,939.6 us` (`default`) and `1,267.5 / 2,846.4 us` (`jcc32`) on `open_rle_moderate`.

| Arm (all `#![forbid(unsafe_code)]`) | $K$ | `open_wikidata_like` `default` back (E2E) | `open_wikidata_like` `jcc32` back (E2E) | `open_rle_moderate` `default` back (E2E) | `open_rle_moderate` `jcc32` back (E2E) | Scratch (KiB) |
|---|---:|---|---|---|---|---:|
| **0.5.40 `out_tail_tour` (unsafe 1T)** | `1` | `1,223.5 us` (`1.000×`) | `1,229.8 us` (`1.000×`) | `1,326.6 us` (`1.000×`) | `1,267.5 us` (`1.000×`) | — |
| `Org2_DirectFold_Hybrid` | `1 / 2 / 4` | `4,481 / 3,395 / 2,113` (`+24.8%` E2E) | `3,993 / 2,372 / 2,111` (`+24.1%` E2E) | `5,080 / 3,052 / 1,712` (`+13.1%` E2E) | `4,844 / 2,845 / 1,944` (`+23.8%` E2E) | `162–163` |
| `Org2_Ablation_TwoTrack` | `1 / 2 / 4` | `5,111 / 3,581 / 2,194` (`+27.1%` E2E) | `4,611 / 2,541 / 2,004` (`+21.1%` E2E) | `4,853 / 2,855 / 1,681` (`+12.0%` E2E) | `4,810 / 3,480 / 2,451` (`+41.6%` E2E) | `167–168` |
| `Org3A_FusedSpec_Contig_Hybrid` | `1 / 2 / 4` | `2,340 / 2,418 / 1,239` (`+0.4%` E2E) | `1,969 / 2,187 / 1,650` (`+11.5%` E2E) | `2,354 / 1,394 / 1,023` (`-10.3%` E2E) | `2,084 / 1,333 / 1,504` (`+8.3%` E2E) | `906–980` |
| `Org3A_Ablation_TwoTrack` | `1 / 2 / 4` | `2,336 / 1,625 / 1,083` (`-3.9%` E2E) | `1,955 / 1,449 / 1,622` (`+10.7%` E2E) | `2,395 / 1,479 / 1,213` (`-3.9%` E2E) | `2,053 / 1,320 / 1,585` (`+11.1%` E2E) | `907–980` |
| **`Org3B_FusedSpec_Vectored_Hybrid`** | `1 / 2 / 4` | `1,975 / 1,217 /` **`947.2`** (**`-7.7%` E2E**) | `1,845 / 1,118 /` **`809.1`** (**`-11.5%` E2E**) | `2,165 / 1,400 /` **`1,001.7`** (**`-11.0%` E2E**) | `1,723 / 2,037 /` **`1,220.5`** (`-1.7%` E2E) | `906–980` |

- **`Org2_DirectFold` — `REJECTED_VM_SCREEN`:** Every `Org2` arm is `+12.0%..+127.7%` slower E2E than 0.5.40 `out_tail_tour` across both builds (**Compute-vs-Copy Inversion**: 164K per-row monoid folds cost `~2.5 ms` of serial CPU work to avoid a `~195 us` parallel copy!).
- **`Org3A/3B` K=1 Sub-Stage Dissection (`org3_dissection_{default,jcc32}.json`):**

| Corpus / Build (`0.5.40 out_tail_tour` 1T) | Variant | `prep` | `chase` | `spell` (safe) | `settle` | `glue` (branchless GF(2)) | `copy` | `vectored` / `contig` total |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `open_wikidata_like` `default` (`1,090.6 us`) | `Hybrid(QF4\|2T)` | `59.3` | `282.4` | `1,333.1` | **`394.4`** | `34.8` | `197.0` | `2,104.0` / `2,301.0 us` |
| `open_wikidata_like` `default` (`1,090.6 us`) | **`TwoTrackNF`** | `60.8` | `270.9` | `1,439.1` | **`395.5`** | `35.8` | `193.1` | `2,202.1` / `2,395.3 us` |
| `open_wikidata_like` `jcc32` (`1,024.6 us`) | `Hybrid(QF4\|2T)` | `58.4` | `271.1` | `937.7` | **`366.4`** | `30.8` | `196.0` | `1,664.4` / `1,860.4 us` |
| `open_wikidata_like` `jcc32` (`1,024.6 us`) | **`TwoTrackNF`** | `53.8` | `263.5` | `1,053.7` | **`365.7`** | `33.1` | `192.8` | `1,769.7` / `1,962.4 us` |
| `open_rle_moderate` `default` (`1,109.0 us`) | `Hybrid(QF4\|2T)` | `58.3` | `274.0` | `1,275.6` | `464.1` | `36.6` | `190.2` | `2,108.5` / `2,298.8 us` |
| `open_rle_moderate` `default` (`1,109.0 us`) | **`TwoTrackNF`** | `58.1` | `274.6` | `1,267.2` | **`443.2`** | `36.1` | `189.5` | `2,079.2` / `2,268.6 us` |
| `open_rle_moderate` `jcc32` (`1,094.6 us`) | `Hybrid(QF4\|2T)` | `60.9` | `277.4` | `1,073.0` | `488.3` | `37.0` | `209.5` | `1,936.7` / `2,146.2 us` |
| `open_rle_moderate` `jcc32` (`1,094.6 us`) | **`TwoTrackNF`** | `57.2` | `275.3` | `952.5` | **`433.8`** | `34.0` | `191.9` | `1,752.7` / `1,944.7 us` |

**Two decisive mechanisms exposed by the dissection:**
1. **Why `Hybrid(QF4|TwoTrackNF)` adds ZERO net gain in `Org3`:** `Org3` summarizes only `N = 96` coarse segments (`96 × 16 B = 1.5 KiB` for plain `TwoTrackNF`, negligible vs `906–980 KiB` staging) and performs **zero** monoid compositions. Building `TwoTrackNF` via `from_bytes_given_idle` after 0.5.40's AVX2 `rle::unrle` + PCLMULQDQ `crc::update_with` inspects only the first $\sigma \le 15$ bytes (~20 ns/segment). Consequently, `Hybrid` and `TwoTrackNF` **tie within `1.1 us` (`0.3%`)** at `QF4 = 59%`, and **`TwoTrackNF` beats `Hybrid` by `21–55 us`** at `QF4 = 15%` (avoiding aborted `try_update_clean_rle1_with` scans on quartet-bearing segments).
2. **Why `Org3B` already beats 0.5.40 `out_tail_tour` by `-22.6..-34.2%` back-half even in 100% safe Rust — and its exact `out_tail_tour`-grade ceiling:** Making `gf2_mat_vec` branchless cut serial `glue_us` $7.5\times$ (`216–263 us → 30.8–36.1 us`, only `15–18 us/block`). Safe bounds-checked `spell_u16_codes_fast` alone accounts for `938–1,333 us` (`91–122%` of the *entire* shipped unsafe `out_tail_tour` back-half!).

### 10.3 Non-Open VM Screen (`Org5_CoopNonOpen_CutCocycle` — 5 Real Corpora × 2 Builds = 60 Arms)

| Corpus | 0.5.40 `Seg1T` / `Coop2` / `Coop4` back (`default`) | Serial `RLE1+CRC` E2E Share (`default` / `jcc32`) | `QF4` Segs | Repaired Seams | Best `Org5` E2E Ratio vs Best 0.5.40 Baseline |
|---|---|---:|---:|---:|---:|
| `text` (2 blks) | `7,473 / 6,181 / 5,805 us` | **`4.89% / 5.05%`** | `2/64 (3%)` | `10` | `1.151×` (+15.1%) / `1.306×` (+30.6%) |
| `runs` (1 blk, 5 MB out) | `1,605 / 1,582 / 1,550 us` | `29.23% / 31.93%` | **`0/32 (0%)`** | **`26/32 (81%)`** | `1.301×` (+30.1%) / `1.416×` (+41.6%) |
| `pattern` (2 blks) | `4,106 / 3,736 / 4,137 us` | **`3.53% / 3.38%`** | `64/64 (100%)` | `0` | `1.178×` (+17.8%) / `0.953×` (-4.7%) |
| `records` (2 blks) | `7,609 / 15,005 / 9,053 us` | **`0.82% / 0.69%`** | `62/64 (97%)` | `0` | `1.144×` (+14.4%) / `1.035×` (+3.5%) |
| `random` (2 blks) | `7,908 / 7,440 / 8,650 us` | **`0.72% / 0.74%`** | `63/64 (98%)` | `0` | `1.106×` (+10.6%) / `1.031×` (+3.1%) |

**`Org5` — `REJECTED_VM_SCREEN`:** In v0.5.40, AVX2 RLE1 + PCLMULQDQ CRC-32 has already compressed the serial RLE1+CRC stage to `0.7–5.1%` of E2E on `text`, `pattern`, `records`, and `random` (down from `16.1%` in the Nov 2026 pre-AVX2 dissection), leaving no critical path to shorten. On `runs` (`29–32%` E2E), `QF4` hits `0%`, `81%` of seams require head repair, and `5.3 MiB` of staging movement swamps the `655–684 us` serial stage.

---

## 11. Independent Adversarial Audit (Iteration 8)

`research/synthesis/tour-summary-lab/audit_intra_block.py` (`results/iter8_audit/audit_report.json`) independently verified all 7 audit invariants with zero failures:
1. `scope_separation`: `git diff origin/master` across `src/open/out_tail_tour.rs`, `src/open/out_tail_tour/`, `src/placed/`, and `src/open/interval_rle.rs` has **0 changed lines**.
2. `proto_zero_unsafe`: all 4 files in `proto/src/` declare `#![forbid(unsafe_code)]` with 0 `unsafe` hits.
3. `arithmetic_default` & `arithmetic_jcc32`: 0 E2E/ratio/ordering discrepancies across all Open and non-Open arms.
4. `monoid_microbench_audit`: confirms the Sequential Promotion Trap at `p_QF = 98.55%` and `FiveCase` dominance across all `TREE4` points on both builds.
5. `org3_dissection_and_projections`: confirms `Hybrid` vs `TwoTrackNF` `settle_us` parity (`-1.12 us` / `+0.78 us` on `open_wikidata_like`, `+20.88 us` / `+54.58 us` loss for `Hybrid` on `open_rle_moderate`) and derives hardware-grounded projections below.
6. `rejection_audit`: confirms `Org2` (`>= 1.12×` E2E everywhere) and `Org5` (never clears `15%` E2E gate anywhere across 60 arms).
7. **Reproducibility & correctness suites:** `cargo test --lib` (`364 passed; 0 failed`), `cargo check --lib --features tour-lab-snapshot`, `cargo test --manifest-path research/synthesis/tour-summary-lab/proto/Cargo.toml --release` (`5 passed; 0 failed`, including adversarial `C5` `r0 > 0`, mid-quartet `take n`, `repeat_cycle` + `crc_repeat_raw`, and `RunUnfinished` parity vs `mibz2::rle::unrle`), and `python3 research/synthesis/tour-summary-lab/run_all.py` (`6/6` passed).

---

## 12. Reviewed Qualification Handoff & Final Decision Verdict

### Primary Question Verdict: **`FALSIFIED` for `Hybrid(QF4 | TwoTrackNF)` + $O(1)$ Promotion**

- **`Hybrid(QF4 | TwoTrackNF)` and its $O(1)$ promotion do NOT enable a materially better intra-block parallel decoder organization in v0.5.40:**
  - The only organization exercising its fine-grained L1d table (`14.7 KiB`) and $O(1)$ promotion (`Org2_DirectFold`) is defeated on real x86-64 hardware by the **Sequential Promotion Trap** and **Compute-vs-Copy Inversion** (`1.12–2.28×` E2E).
  - The one organization that *does* shorten a real critical path (`Org3A`/`Org3B` on single/few-block Open latency) operates at coarse `N = 96` segment granularity with zero compositions, where plain 16 B **`TwoTrackNF`** (`1.5 KiB` total, built via `from_bytes_given_idle` in ~20 ns/segment) ties `Hybrid` within `1 us` at `QF4 = 59%` and **beats `Hybrid` by `21–55 us`** at `QF4 = 15%`.
  - **Production verdict on `Hybrid(QF4|TwoTrackNF)`:** **DO NOT PROMOTE.**

### Scoped Qualification Handoff Candidate: **`Org3A`/`Org3B` with Plain `TwoTrackNF` + Branchless GF(2) CRC-32 Combine (Single/Few-Block Open Latency ONLY, $B < P$ Cores)**

Using the measured serial fixed overhead (`prep + glue = 87–97 us` across 2 blocks = `43–48 us/blk`) and `out_tail_tour`-grade parallelizable work (`baseline_0540_back - prep`, plus `copy` for `Org3A`), porting `out_tail_tour`'s unsafe 12-lane `const BITS` chase + unsafe `spell_codes_fast` into `Org3` with **plain 16 B `TwoTrackNF`** projects:

| Corpus (2 full Open blks) | Build | `K=2` (`90%` eff) `Org3B` / `Org3A` E2E red | **`K=4` (`85%` eff) `Org3B` / `Org3A` E2E red** | `K=8` (`78%` eff) `Org3B` / `Org3A` E2E red |
|---|---|---:|---:|---:|
| `open_wikidata_like` (`front = 2.4 ms`, `back = 1.0–1.1 ms`) | `default` / `jcc32` | `12.2% / 9.1%` · `11.5% / 8.4%` | **`20.0% / 18.4%` · `18.9% / 17.2%`** | `24.0% / 23.1%` · `22.6% / 21.7%` |
| `open_rle_moderate` (`front = 1.6 ms`, `back = 1.1 ms`) | `default` / `jcc32` | `15.8% / 12.0%` · `16.0% / 12.0%` | **`25.9% / 23.9%` · `26.1% / 24.0%`** | `31.1% / 30.0%` · `31.3% / 30.2%` |

Both `Org3B` (vectored) and `Org3A` (contiguous) clear the **`>= 15%` E2E gate at $K \ge 4$ physical cores** when decoding fewer Open blocks than available cores ($B < P$), while requiring **zero** `Hybrid(QF4|2T)` machinery.

**Mandatory prerequisites before any future production qualification (not started here):**
1. **Strict scope guard:** Engage *only* when $B < P$ (single-block / few-block latency; never on saturated multi-block 10T throughput where `par_fused` already achieves `tail_factor = 0.998`).
2. **B5 memory-safety review:** Porting `out_tail_tour`'s unsafe 12-lane `const BITS` chase and unsafe `spell_codes_fast` (plus direct slice writes replacing `AtomicContigWriter` in `Org3A`) requires full B5 proofs and `miri` coverage.
3. **Storage-plan coordination:** Coordinate cleanly with the separate cross-stage storage-plan work on `out_tail_tour` before touching `src/open/out_tail_tour*` or `src/placed/*`.
4. **C5 edge-case & fallback parity:** Preserve exact fallback to serial `out_tail_tour` / `OpenCells` whenever `m < ANCHORS`, `trace_cycle_from_root` detects a disconnected/short cycle, `r0 > 0` requires interior start clipping, or terminal `cur_st.is_pending()` reports `Error::RunUnfinished`.
5. **Physical i9 registration:** Register and run a dedicated single-block / 2-block Open latency benchmark on the i9-10900K (comparing `default` and `jcc32` against shipped v0.5.40 `out_tail_tour` 1T and `par_fused` on 1–2 blocks).

