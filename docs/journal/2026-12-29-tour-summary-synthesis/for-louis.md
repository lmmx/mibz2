# What the Tour-Summary Synthesis Lab Does (and Doesn't Yet Do)

*A plain-language companion to the [technical journal](README.md), written for Louis on 29 December 2026.*

---

## 1. What the method actually does

In mibz2's first-return decoder, a block is decoded by walking a permutation $\Psi$ on retained rows and concatenating each row's return word, then running RLE1 and CRC-32. Every time you want to make part of that walk **compositional** — so you can merge consecutive tour segments, jump across periodic wraparounds, slice at byte boundaries, or decode chunks in parallel — you face the exact same mathematical question:

> *What is the smallest summary of a consecutive tour segment that loses nothing the next stage needs, and still lets you glue two summaries together in $O(1)$ without re-reading the raw bytes?*

Previously, we answered that question by hand, one clever trick at a time (`weighted-orbit-slicing`, `rle1-five-case-summary`, `cut-cocycle-decoder`, `R1 interior certificates`). This laboratory automates the discovery loop by bolting three classic PL / formal-methods ideas together into one 10-second Python tool (`research/synthesis/tour-summary-lab/run_all.py`):

1. **CEGAR (Clarke et al.) — Cheap refutation with reusable counterexamples:**
   You start from a deliberately tiny summary — literally `README.md` §4's `(byte_len, exit_row, spelling_recipe)` — and ask a Lean-faithful semantic oracle to find two segments that look identical to the summary yet behave differently in a legal continuation (including periodic wraparound, starting mid-word at $r_0 > 0$, truncating mid-word at `take n`, or entering RLE1 in an arbitrary state). Whenever it finds a pair that breaks the summary, it **caches that pair forever**. Every future candidate summary is screened against the cached counterexamples first in microseconds: if it still can't tell two cached witnesses apart, no combinator on earth can save it.

2. **AutoLifter (Ji et al.) — Automatic lifting of missing auxiliary fields:**
   When a target quantity (like "is this span free of RLE1 quartets?" or "what is the RLE1 exit state and length?") cannot be combined from two sub-summaries alone, AutoLifter decomposes the synthesis problem into two tiny steps:
   - *Variable elimination:* forget about the combinator formula for a moment; just find the cheapest (fewest-bit) set of extra fields from a bounded grammar that separates every conflicting pair of segment joins (a weighted minimum test cover).
   - *Component elimination:* check whether those newly added fields can themselves be combined from sub-summaries. If not, add the next cheapest missing field, and repeat until the whole tuple closes — or prove **no subset of the grammar can close it** (a finite-grammar impossibility certificate).
   We wrap AutoLifter in an adversarial **CEGIS verifier**: whenever the synthesizer finds a shortcut that only works on the small seed corpus, the verifier breaks it with a real counterexample and forces another round.

3. **Morita's Automatic Weak Right Inversion (Morita et al., PLDI '07) — Free combinators from canonical representatives:**
   Once AutoLifter finds a closed summary $h$ (computable both left-to-right and right-to-left one step at a time), Morita's Theorem 3.3 says: if you can construct a *weak right inverse* $h^\circ(q)$ — a tiny canonical synthetic segment whose summary is $q$ — then you don't have to invent the binary combinator by hand at all! You just run the sequential summary on the two canonical representatives glued together:
   $$q_1 \odot q_2 = h\bigl(h^\circ(q_1) \mathbin{+\!\!+} h^\circ(q_2)\bigr).$$

Finally, every surviving summary goes straight into an **honest pricing model** anchored to our 233 Open Wikidata blocks (`block-costs.tsv`) and `i9-prices.json`, charging every retained backing table (never hiding a decoded transcript behind a pointer!) and comparing directly against existing Atlas designs.

---

## 2. Why this saves work (and agent tokens)

1. **It moves combinatorial trial-and-error out of LLM turns and into deterministic code.**
   Testing 40 schemas, catching 10 subtle inductive overfits, proving 4 finite-grammar impossibility certificates, and verifying 372,000+ RLE1 state transitions takes **~10 seconds of local Python** and zero workstation runs.
2. **Failed ideas become permanent reusable assets instead of forgotten chat logs.**
   Every cached witness (`W001`–`W015`) immediately eliminates entire families of future candidate representations before anyone writes a combinator, a Lean proof, or a Rust benchmark. In Iteration 1 alone, cached witnesses killed 6 candidate schemas with zero oracle calls.
3. **It separates mathematical impossibility from economic unprofitability before any Rust is written.**
   For example, the lab both *invented* the missing composable quartet-free certificate (`QF3`, 3 bytes) that `R1 interior certificates` didn't have, **and** immediately showed from `block-costs.tsv` that per-edge RLE1 summaries (`26.6M` edges) blow past the entire `3.631 ms ×1` RLE1 stage budget by more than $20\times$. That prevents building a whole class of doomed per-edge RLE1 kernels.
4. **The adversarial verifier stops wishful thinking early.**
   Without an independent verifier, inductive synthesis happily proposed `first_word_len` for byte-slicing and boundary-only fields for general RLE1 — shortcuts that passed the small seed corpus and would have wasted hours downstream. The CEGIS loop caught all 10 overfits automatically and converted the broken grammars into exact impossibility witnesses.

---

## 3. What was concretely demonstrated

All numbers below were independently audited by a fresh adversarial reviewer (`adversarial_audit.py`) cross-checking directly against the landed `cut-cocycle-decoder/cutglue.py` and the raw 233-block `block-costs.tsv` / `i9-prices.json` files (zero bugs remaining after fixing 4 issues caught by the audit):

1. **A genuinely new, strictly smaller exact RLE1 submonoid (`QF4` + `O(1)` lossless promotion to `TwoTrackNF`):**
   - `cut-cocycle-decoder` previously proved that *arbitrary* RLE1 pieces require **2 unbounded counters** (`16 B` aligned for `u32`, `24 B` aligned for `u64`) and 2 scans to build.
   - AutoLifter discovered that on **quartet-free** segments (which make up **98.5%–99.95%** of Wikidata bands and edges, since there are only 12,026 RLE1 runs in 209.7 MB!), **zero extra unbounded counters beyond `byte_len`** are needed. Just **28 bits** (`head_byte`, `next_after_head_byte`, `tail_byte`, `head_run ∈ 1..3`, `tail_run ∈ 1..3`) — with AutoLifter spotting automatically that `is_mono` is redundant because `is_mono == (byte_len == head_run)` for non-empty quartet-free segments! — determine the **exact RLE1 exit state and output length across all 1,025 incoming states** (372,075 / 372,075 exact matches against `cutglue.py`).
   - Two `QF4` summaries compose in $O(1)$ while seams stay quartet-free, and whenever a seam quartet forms (`tail1 == head2` and `t1 + h2 >= 4`), `QF4` **promotes losslessly in $O(1)$ with zero byte scans** into `cut-cocycle`'s `TwoTrackNF`.
   - On fair `u32`-aligned layouts (fitting bzip2's $\le 900\text{ KiB}$ blocks), `Hybrid(QF4 | 2T)` beats `TwoTrackNF (16 B)` whenever $p_{\mathrm{QF}} > 50\%$ standalone (`8 B` vs `16 B`, up to $2.0\times$ smaller) or $p_{\mathrm{QF}} > 25\%$ incrementally when `byte_len` is already stored (`4 B` vs `16 B`, up to $3.7\text{--}4.0\times$ smaller; $14.7\text{--}28.6\text{ KiB/blk}$ at band granularity, fitting inside a single 32 KiB L1d!). Conversely, at coarse 56 KiB lanes (`23.2%` Jensen-corrected $p_{\mathrm{QF}}$), standalone Hybrid honestly **loses** (`1.28×` larger than plain `TwoTrackNF`).

2. **Exact boundary of Morita's automatic inversion — and how to lift past it:**
   - On `QF3` (3-byte composable quartet-freeness, no length counter), Morita's original literal byte-string inversion works out of the box ($\le 7$ literal bytes per representative, 14,400/14,400 pair checks).
   - On `QF4` and `ByteSlice` (which carry an unbounded length $L$), **literal byte-string Morita fails fundamentally** ($\Omega(L)$ representative length). Replacing literal bytes with **$\le 8$ symbolic weighted tokens** (`Lit` + `Spacer(count)`) restores $O(1)$ automatic combinator derivation — automatically deriving both `QF4` closure and seam promotion, verified across 29,964 pairs and even at length $L = 10^{12}$ and periodic power $10^9$.

3. **Exact finite-grammar impossibility certificates and the `take n` truncation obstruction:**
   - Mechanically proved that no bounded boundary-only grammar can lift general RLE1 (`00 01 00 00 00 00 00 02` vs `00 01 01 01 01 00 00 02`), that `QF3` is impossible without a monochrome flag, that `QF4` is impossible without `next_after_head_byte`, and that `C5_ClippedTourRLE1` (`r0 > 0` + `take n`) strictly requires keeping a sliceable spelling recipe alongside any RLE1 action monoid.

4. **Honest negative production decision for 10T block-parallel Open:**
   - Nothing synthesized here should be promoted to the default 10T block-parallel decoder. RLE1 is already only `14.5 ms ×4` (`~1.45 ms` wall) fused into L1 settle, and no `C1` tour-spelling recipe eliminates the $m$ dependent chase hops without paying $O(m)$ chase or $O(n)$ copy during construction. The real win of `Hybrid(QF4 | 2T)` is algorithmic — for intra-block parallel RLE1/lane seeding, elimination-DAG word summaries, and reusable automata/transducer libraries.

---

## 4. What remains conjectural (and what would settle it next)

1. **Real hardware speed of `QF4` vs `TwoTrackNF`:**
   Our storage bounds (`28 bits`, `8 B` standalone / `4 B` incremental vs `16 B` `u32` `TwoTrackNF`) and mathematical exactness are **proved/verified**, but the combine nanosecond estimates (`2.0 ns` vs `6.0 ns`) are **unmeasured paper estimates**. Bitfield unpack/repack, the tag branch, cold-pool bump allocation, and cold cache misses on the rare promotion path could narrow or erase the predicted `~2.9×` compose speedup in actual Rust/x86 machine code. (Only a small isolated microbenchmark could settle that — not warranted unless an intra-block parallel or grammar consumer actually needs RLE1 composition at $\le 4\text{ KiB}$ granularity.)
2. **Within-block spatial clustering of RLE1 runs on Wikidata:**
   `block-costs.tsv` gives per-block `rle1_runs` (allowing us to correct for inter-block skew via Jensen's inequality), but does not record the exact positions of runs within each block. If RLE1 runs cluster tightly inside a few kilobytes of a block, the true quartet-free fraction at 1 KiB–56 KiB strides will be **higher** than our Poisson estimate (helping `QF4` even at coarser strides). Checking actual per-chunk `QF` rates on `corpora/wikidata.bz2` would replace the Poisson model with exact counts.
3. **Generalizing the synthesis lab to the *actual* 10 GB/s bottleneck (chase / run-space contraction):**
   Here we tested the method on consecutive tour summaries (spelling, byte-slicing, quartet-freeness, RLE1). That validated the CEGAR + AutoLifter + Morita machinery and produced a genuine improvement over `cut-cocycle-decoder`, **but** the remaining gap to 10 GB/s lives upstream in *reducing the $m = 26.6\text{M}$ dependent chase hops directly from run-space before `edges` exists* (`2026-12-19-atlas-paper-priced-candidates.md`). Applying this same witness-cached synthesis loop to **run-space contraction summaries** (or to `upigz`'s symbolic DEFLATE window-rank summaries, where the algebra is directly on the critical path!) is the natural next test of whether mechanized representation discovery can move wall time, not just algebraic size.
4. **Formal Lean 4 proof export:**
   Right now `QF4` and its promotion law are exhaustively checked in Python (372,075 state checks + 29,964 pair checks + 10,000 associativity triples), not yet proved in `research/lean-bwt/`. Because `qf4_eval` and `qf4_promote_to_twotrack` are tiny finite case splits over $1 \le h, t \le 3$, exporting a zero-`sorry` Lean theorem connecting `QF4` to `ChaseSpelling.unrleList` would be short (~150 lines) and completely straightforward if we ever adopt it into a reusable library.

---

## 5. Part II (Iterations 6–8): What Real x86-64 Hardware Actually Showed

In Iterations 6–8, we moved off paper estimates onto **v0.5.40** (`origin/master@2791a628`) and asked the hard engineering question: *does `Hybrid(QF4 | TwoTrackNF)` + $O(1)$ promotion actually unlock a materially faster intra-block parallel decoder organization?* We priced seven candidate organizations before writing a line of Rust, built a 100% safe-Rust (`#![forbid(unsafe_code)]`) persistent-team prototype for the three designs that cleared the pre-implementation `15%` E2E gate (`Org2`, `Org3A/3B`, `Org5`), screened them on both `default` and `jcc32` builds on this VM (2 physical Xeon cores × 2 SMT threads), dissected every sub-stage to the microsecond, and audited every number independently.

### Four Surprises Real Hardware Taught Us

1. **The paper combine speeds were upside-down — branchless `FiveCase` is the fastest composer on x86-64, and `Hybrid` hits a Sequential Promotion Trap:**
   - In Iteration 3, we guessed `QF4 = 2 ns`, `TwoTrack = 6 ns`, `FiveCase = 15 ns`. On real Xeon hardware, **branchless `FiveCase` (32 B) runs at `2.9–3.1 ns` in tree reductions and `9.5–10.5 ns` sequentially across *every* quartet rate** — `2.2–6.0×` faster than `Hybrid(QF4|2T)`! Five branchless table lookups + five adds love an out-of-order CPU; tag checks and modulo-5 branches don't.
   - Worse, when you fold 1,188 words sequentially left-to-right at Wikidata's word-level quartet-free rate (`98.55%`), the accumulator hits a quartet after ~70 words, promotes, and then pays promotion + `TwoTrackNF` compose on the remaining ~1,118 words: **`Hybrid` (`20.1–20.7 ns`) actually loses to plain `TwoTrackNF` (`16.8–17.0 ns`)**! `Hybrid` only beats `TwoTrackNF` in speed on short-span tree reductions (`6.8–7.0 ns` vs `13.1–13.9 ns`) or `>= 99.96%` quartet-free streams.

2. **Folding summaries during the chase (`Org2`) costs 12× more than the copy it saves:**
   - `Org2_DirectFold` was the one organization genuinely designed around `Hybrid`'s `14.7 KiB` L1d word table: fold word summaries during parallel chasing to learn exact byte offsets and skip the 900 KiB staging buffer. On real hardware, folding 164,000 rows costs `~2.5 ms` of serial CPU work to avoid a `~195 us` parallel `memcpy`, making `Org2` `1.12–2.28×` slower E2E than shipped 0.5.40 `out_tail_tour`.

3. **In Non-Open (`Org5`), v0.5.40's AVX2 RLE1 + PCLMULQDQ CRC-32 already killed the bottleneck:**
   - Back in November 2026, serial RLE1+CRC was `16.1%` of `text` E2E. In v0.5.40, it is only **`4.9–5.1%` on `text`**, `3.4–3.5%` on `pattern`, and **`0.7–0.8%` on `records`/`random`**. On `runs` (`29–32%` E2E), `QF4` hits `0%`, `81%` of seams need repair, and moving 5 MB of staging swamps the `655 us` serial stage. Every `Org5` arm fails the `15%` E2E gate.

4. **Intra-block parallel Open (`Org3A`/`Org3B`) *does* work for single/few-block latency — but plain `TwoTrackNF` is all you need, NOT `Hybrid(QF4|2T)`:**
   - Once we made our GF(2) CRC-32 shift-combine loop branchless (`glue_us` dropped $7.5\times$ from `216–263 us` to **`31–36 us`** across 2 blocks), even our **100% safe-Rust** `Org3B` (`K=4`) beat shipped unsafe 0.5.40 `out_tail_tour` by **`-22.6%` (`default`) / `-34.2%` (`jcc32`) on back-half** (`-7.7%` / `-11.5%` E2E on `open_wikidata_like`, `-11.0%` E2E on `open_rle_moderate` default) — despite our safe bounds-checked speller alone taking `938–1,333 us` (more than the entire shipped unsafe `out_tail_tour`!).
   - Porting `out_tail_tour`'s unsafe 12-lane chase + unsafe speller under B5 review projects **`-17%..-26%` E2E at `K=4` physical cores** (clearing the `15%` gate) whenever a caller decodes fewer Open blocks than available cores ($B < P$).
   - **The clean ablation punchline:** Because `Org3` only summarizes `96` coarse segments (`1.5 KiB` total for plain `TwoTrackNF`, zero compositions, ~20 ns/segment via `from_bytes_given_idle`), **`Hybrid(QF4|2T)` tied plain `TwoTrackNF` within `1 us` at `QF4 = 59%` and lost by `21–55 us` at `QF4 = 15%`**!

### Bottom Line for Decision-Making

- **`Hybrid(QF4 | TwoTrackNF)` + $O(1)$ promotion as an intra-block parallel decoder enabler:** **Falsified — do not promote.** Its real value stays purely algorithmic (compact storage when $p_{\mathrm{QF}} > 50\%$ standalone / $> 25\%$ incremental, and short-span tree reduction), not as a speed win in mibz2's decoder.
- **Scoped handoff worth considering *only* if single/few-block Open latency ($B < P$ cores) becomes a priority:** `Org3A`/`Org3B` using **plain 16 B `TwoTrackNF`** (`from_bytes_given_idle`) + **branchless GF(2) CRC-32 combine** + ported `out_tail_tour` unsafe chase/spell (under full B5 review and coordinated with the separate cross-stage storage-plan work, then verified on a registered physical i9 latency run). For 10T multi-block throughput (`par_fused`), do nothing here — block-level parallelism already saturates all cores (`0.44%` ceiling).

