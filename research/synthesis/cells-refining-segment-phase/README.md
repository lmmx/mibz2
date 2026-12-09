# Static-Width Refining-Segment One-Turn Winner-Phase Prototype

- **Investigation:** `grothendieckian-synthesis--cells-refining-segment-phase`
- **Mechanism:** `cells-static-prefix-refining-segment-phase`
- **Base:** `origin/master` `c6f5959e15ce992616cf74730815c1dd76f6c6d8` (9 December 2026)
- **Form of result sought:** (b) Constructive bridge & executable Rust prototype (with (c) precise cost/fragmentation obstruction if end-to-end total cost loses to scalar `Cells`).
- **Status:** **COMPLETE — VERDICT: EXACT OPERATION + END-TO-END COST OBSTRUCTION (do not enqueue on i9).**

## Question

Can a one-turn winner-phase prototype in W16 `Cells` eliminate dynamic subtree-sum trees and tree-node lazy-tag pushdown altogether by exploiting the **Static-Width Refining-Segment Invariant**:

1. **Boundary location without dynamic trees:** Every band that has never won a strict cut, never tied, and never self-closed retains its exact initial width. Representing both orders as linked lists of contiguous initial-index segments `[lo, hi)` (plus modified singletons) keeps multi-band segment widths exact via immutable static prefix sums `pref[hi] - pref[lo]`, enabling $O(\log k)$ galloping/binary boundary lookup inside multi-band segments and $O(1)$ opposite-order segment lookup via a monotone 2-level split-point bitset (bits only set, never cleared; zero parent-pointer climbs).
2. **Shared-update representation & expansion:** Storing one shared winner word per spliced segment via two-sided segment tags (`left_tag` on bottom segments, `right_tag` on top segments; free-monoid associativity) with lazy tag composition and deferred band-word resolution (a band's word is resolved only when it wins, ties, participates in a marked cut, or self-closes—never when it loses), expanded by an exact sharing-aware single-reverse-scan writer (`write_owned_shared`) with W16 inline fast path.
3. **Fragmentation ablation:** When earlier cuts split a suffix into many small segments, how many segment hops per phase occur on real Wikidata blocks, and does a lightweight 2-level segment-block summary (grouping fragmented segments into summary blocks of width sums) eliminate multi-segment scanning at lower cost than full per-band balanced trees?

**Central empirical test:** Do *both* per-loser reads and per-loser writes actually go away in the hot loop—and end-to-end—on the 233 real Wikidata blocks, once locator maintenance (prefix sums, splits, bitset predecessor lookups, galloping probes, segment hops), deferred word resolutions, and sharing-aware writer expansion are all charged against scalar `Cells` (`induce_cells` + `write_owned` and `induce_lazy` + `write_owned`)?

## Material Drawn On (Exact Pins at `c6f5959e15ce992616cf74730815c1dd76f6c6d8`)

- `docs/journal/monodromy/2026-11-16-loops.md@c6f5959e` (38.8% of steps in one-turn streaks, 0.647 S Zorich path, 45% of streak steps in streaks > 64; full rotations absent on Wikidata: 91/27.4M steps)
- `docs/journal/monodromy/2026-11-10-rauzy-veech.md@c6f5959e` (§6.4 "Words as lazy tags": 1.257 r nodes vs 1.812 r cells, unwritten 4-ary writer)
- `docs/journal/2026-12-08-exchange/0212-chatgpt.md@c6f5959e` (equal-word cohorts, sharing-aware one-scan writer command-count theorem)
- `docs/journal/2026-12-08-exchange/0212-claude.md@c6f5959e` (same-winner phases Q1/Q2: phase-native grammar + finding phase length without reading every loser width)
- `src/cells.rs@c6f5959e`, `src/cells_lazy.rs@c6f5959e`, `src/cells_owned.rs@c6f5959e` (shipped scalar comparators and one-scan writer)

## Prior Art & Distinction From Live Sibling Work

- **Closest prior attempt:** §6.4 of `2026-11-10-rauzy-veech.md` ("Words as lazy tags") kept per-letter tag chains (1.257 r nodes) while still stepping through every loser and leaving its writer unwritten.
- **Distinctness from concurrent live investigations:** Concurrent holds explore balanced-tree lazy-tag pushdown (`cells-one-turn-phase-lazy-tag`), right-finger dynamic tree climbs (`cells-right-finger-phase-locator`), 3-ary tag-chain writers (`cells-phase-tag-chain-writer`), flat chunked B-tree I-Koppl power jumps (`cells-chunked-btree-phase-jump`), splay RLSLP power jumps (`cells-splay-rlslp-phase-jump`), I-Koppl quotient/remainder boundaries (`cells-phase-jump-boundaries`), and in-place scalar-rule chain splicing (`cells-phase-chain-splice`). This investigation tests the **tree-free Static-Width Refining-Segment** architecture (immutable prefix-sum galloping + monotone bitset split-point index + O(1) segment splicing + shared segment tags + fragmented-suffix 2-level summary).

## Frozen Checks & Decision Rule

1. **Exactness (mandatory gate, 0 failures allowed):**
   - Exact step-level geometry parity (top/bottom band order, widths, marked band identity, ties, self-closures) against scalar `Cells` replay after every phase on:
     - All binary columns $n \in 1..=10$, every primary row $p \in 0..n$ (18,434 cases)
     - All ternary columns $n \in 1..=7$, every primary row $p \in 0..n$ (21,324 cases)
     - Adversarial suite: marked band on both sides, ties terminating phases, self-closure terminating phases, multi-cycle short-period blocks, long streaks ($k \in \{64, 512, 4096\}$), nested re-eaten spliced segments, 64-symbol fragmented-chunk stress (66 cases).
   - Byte-exact decoded output (with output buffer poisoned `0xA5`/`0x5A` before writing) against `mibz2::bwt::ForcedCells` / `Plain` on all exhaustive, adversarial, and all **233 real Wikidata blocks** (`corpora/windows/w00.bin..w11.bin` from `origin/bench-data`, 12/12 windows SHA-256 verified against `bench/wikidata.json`).
2. **Separated Cost Accounting (233 Wikidata blocks):**
   - Constructor operations: phases vs scalar cuts; multi-band vs singleton segment hops; galloping search probes; segment splits; bitset predecessor lookups; loser width reads vs scalar; word resolutions vs scalar; rules/arena bytes written vs scalar; peak memory.
   - Writer operations: rules scanned, arena writes, deferred copy commands, bytes copied vs shipped `write_owned`.
   - End-to-end Rust `--release` paired interleaved timings (`n = 5` interleaved rounds, **100% uninstrumented** shipped `ForcedCells` and `ForcedLazyCells`, `STATS = false`) separating setup/locator build, induction loop, and writer expansion.
3. **Decision rule:**
   - **PASS (candidate for i9 queue):** 0 parity failures AND end-to-end constructor + writer time beats or matches shipped `Cells` (`<= 1.05x` on VM as a warrant for i9 queue; strictly `< 1.00x` for a clear local win) with bounded memory.
   - **PARTIAL / OBSTRUCTION:** 0 parity failures, exact accounting pinpoints whether per-loser reads/writes genuinely vanish in the hot loop and quantifies the exact locator/fragmentation/resolution/writer cost that prevents beating scalar `Cells` (do not enqueue on i9).

## Finite Effort Budget

- Single bounded investigation session (~1–2 hours wall time, 0 i9 runs unless the frozen PASS gate is met). All code lives under `research/synthesis/cells-refining-segment-phase/` (`#![forbid(unsafe_code)]`; zero production `src/` edits).

---

## Theorem & Exact Construction

### Theorem 1 (Static-Width Refining-Segment Invariant) — **PROVED, CHECKED**

In marked right-end Rauzy–Veech induction (`Cells`), let initial top bands be indexed `0..r` with initial widths $\lambda_0[t] \ge 1$ and unique width-1 marked band $z$, and initial bottom bands be indexed `0..r` via the stable byte sort (`t_to_b`, `b_to_t`). Maintain each order as a doubly-linked list of segments covering disjoint sub-intervals `[lo, hi)` of `0..r`, starting with the marked band isolated as a singleton in both orders. Whenever a band participates as a winner, tie, marked cut, or self-closure, isolate it as a singleton first.

1. **Static width:** A band's width changes *only* when it wins a strict cut (isolated first), ties (isolated first), or self-closes (removed); losing a strict cut never changes a band's width, and the unique marked band starts at width 1 and therefore can never strictly win ($1 > r_B \ge 1$ is impossible). Hence every multi-band segment `[lo, hi)` ($hi - lo \ge 2$) contains only untouched, unmarked bands whose exact total width is immutable: $W([lo, hi)) = \mathrm{pref}[hi] - \mathrm{pref}[lo]$.
2. **Monotone split-point lookup:** Segments in `[0..r)` only ever split, never merge. Marking every segment start `lo` (and every popped tail boundary `hi - 1`) in a monotone 2-level bitset (`bits: [u64; ceil(r/64)]`, `lvl1: [u64; ceil(r/4096)]`) without ever clearing bits guarantees that for every *live* index $x$ in segment `[lo, hi)`, the largest set bit $\le x$ is exactly `lo` (no bit in `(lo, hi)` can have been set without already splitting `[lo, hi)`).
3. **Exact two-sided word invariant:** Each bottom segment stores a `left_tag` (prepended on top-wins phases) and each top segment stores a `right_tag` (appended on bottom-wins phases). By free-monoid associativity, every live band $x$ with top index $t$, bottom index $b = \mathrm{t\_to\_b}[t]$, top segment $S_T$, and bottom segment $S_B$ spells
   $$w(x) = \mathrm{eval}(S_B.\mathrm{tag}) \cdot \mathrm{eval}(\mathrm{base\_word}[t]) \cdot \mathrm{eval}(S_T.\mathrm{tag}).$$
   A loser's word is *never* resolved during strict phases—only when a band later wins (once per phase), ties, participates in a marked cut, or closes with `MARK`.
4. **Full-rotation boundary safety:** Splicing the absorbed tail chain `[first..=last]` immediately after winner anchor `anchor` reduces to a linked-list no-op when `first.prev == anchor` (a complete rotation around `anchor`), preserving exactness even on periodic/Euclid columns `(ab)^k a` without special-case power rules.
5. **Exact sharing-aware single-reverse-scan writer (`write_owned_shared`):** Because `start = (j_off + 1) % p` places the unique marked byte at `p - 1`, no unmarked arena or rule child ever wraps across `p`, and every marked rule has a unique parent. In a single reverse scan from `root_idx` down to `0`, the first visited parent claims `pos[child] = dest` and every subsequent parent enqueues `(child, dest)`. Executing queued commands in reverse enqueue order (increasing parent rule index) guarantees every source `pos[child]` is completely populated before any command copies from it; short cycles (`p < n`) finish by doubling copy.

## Variants Implemented (`harness/src/`, `#![forbid(unsafe_code)]`)

- **Arm B1 (`refining.rs`, `RefiningEngine`):** Pure tree-free Static-Width Refining-Segment engine: immutable `pref` backward galloping search (`gallop_split`), monotone 2-level `SplitIndex`, O(1) segment splicing, two-sided segment tags with 1-entry within-phase composition cache, and `write_owned_shared` (cross-checked against independent `write_two_pass`).
- **Arm B2 (`refining_fast.rs`, `RefiningFastEngine`):** Same algorithm with four targeted systems refinements addressing Arm B1's measured bottlenecks:
  1. *Zero-alloc tail ties:* read `tail.tag` directly and pop dying tail bands without isolating them first.
  2. *Opposite-order singleton cache:* pack `other: u32` into `Seg`'s 4 free padding bytes (`size_of::<Seg>() == 32` unchanged), eliminating `SplitIndex::find` + `t_to_b`/`b_to_t` whenever a singleton's partner is already isolated.
  3. *Dead `SegId` free-list recycling (`free_head`):* keeps `segs` pool compact instead of streaming cold linear allocations.
  4. *Single-pass `init`:* writes `top.pref` directly and avoids zero-filling unreferenced `seg_at` entries.
- **Arm C16 / C32 (`summary.rs`, `SummaryEngine<16>` and `SummaryEngine<32>`):** 2-level Segment-Block Summary grouping up to `CAP` consecutive segments into flat chunks carrying `(width, band_count, tag)` with O(1) whole-chunk skipping, chunk-level shared tags, and tag-equal boundary coalescing (`l1 + l2 <= CAP/2`), directly testing whether fragmented singleton runs can be skipped cheaply without a balanced tree.

## Results

### 1. Exactness Verification (0 Failures Across 40,057 Cases)

Evidence: `data/verify-small.txt` (SHA-256 `30fab5aa…`) and `data/wikidata-summary.txt` (SHA-256 `0986270d…`).

| Population | Cases | Checks run | Failures |
|---|--:|---|--:|
| Exhaustive binary (`n = 1..=10`, all `p`) | 18,434 | Step-by-step geometry + spelling parity vs `ScalarSim` (B1, B2, C16) + byte-exact `write_owned_shared` & `write_two_pass` vs `Plain` & `ForcedCells` (B1, B2, C16, C32; poisoned buffers) | **0** |
| Exhaustive ternary (`n = 1..=7`, all `p`) | 21,324 | Same full step-by-step geometry + both writers | **0** |
| Adversarial suite (`k = 64, 512, 4096` streaks, Euclid `(ab)^k a`, short cycles, 64-sym fragmented-chunk stress, single-byte, 256-byte) | 66 | Step-by-step geometry (`k <= 512`) + poisoned-buffer byte parity across B1, B2, C16, C32 & `ForcedCells` | **0** |
| Real Wikidata full blocks (`n >= 65536`, 12/12 `bench/wikidata.json` windows SHA-256 exact, 209,697,662 rows, 27,439,756 cuts) | 233 | Exact total cuts (`27,439,756 == ForcedCells`) + poisoned-buffer byte-exact output across B1, B2, C16, C32 + `write_two_pass` cross-check | **0** |

### 2. Separated Operation Accounting on 233 Real Wikidata Blocks

Corpus totals: `n = 209,697,662` rows, `r = 15,141,618` initial letters, scalar cuts `S = 27,439,756` (`1.8122 r`), unmarked closures = `0`, marked cuts = `1,589`.

**Exact decomposition of all `S = 27,439,756` cuts:**
- **Ties (`ra == rb`):** `15,141,385` = **`55.18%` of `S`** (`1.0000 r - 233`, exact combinatorial identity `ties == r - 1` per block with 0 unmarked closures; per-block median `54.4%`, range `48.0%–77.5%`).
- **Strict loser bands:** `12,296,782` = **`44.81%` of `S`**, grouped into `2,599,316` strict phases (`k >= 2`: `958,895`; `k >= 64`: `24,727`). Total phases = `17,742,290` (**`0.6466 S`**).
- **Where strict loser bands went in Arm B1/B2:**
  - **Absorbed whole inside multi-band segments (0 per-loser reads, 0 per-loser writes):** `3,089,505` (**`25.12%`** of strict losers; `409,385` segments, mean `7.55` bands/seg).
  - **Split via backward galloping search on immutable `pref`:** `2,798,766` (**`22.76%`** of strict losers; `1,042,248` searches, **`1.91` `pref` probes/search**, `1,986,315 = 0.0724 S` total probes).
  - **Combined multi-band elimination:** **`47.88%` (`5,888,271`) of all strict losers** required zero per-loser width reads and zero per-loser word/slot writes.
  - **Remaining already-fragmented singletons:** **`52.12%` (`6,408,511`) of strict losers** were singletons created by earlier ties/isolations, causing `7,860,144` segment hops (`0.2865 S`, mean `3.02` hops/strict phase, per-block worst-case phase `1,055–3,754` hops, median max `1,446`).

**Cross-arm operation & memory comparison (233 Wikidata blocks):**

| Arm | Bitset lookups (`×S`) | Segment splits (`×S`) | Phase locator hops / scans | Gallop probes | Total joins (`×S`) | Long rules `>16 B` | Writer copy cmds | Peak memory |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| Shipped `ForcedCells` (scalar) | — | — | 27,439,756 cuts | — | 27,439,756 (`1.000`) | 8,176,313 | 2,528,876 | ~6 MiB |
| **Arm B1** (`RefiningSeg`) | 32,883,675 (`1.198`) | 30,281,839 (`1.104`) | 7,860,144 seg hops | 1,986,315 | **23,360,701** (`0.851`) | **6,679,391** | **1,995,504** | 40.66 MiB |
| **Arm B2** (`RefiningFast`) | **15,141,385** (`0.552`) | **19,751,255** (`0.720`) | 7,860,144 seg hops | 1,986,315 | **23,360,701** (`0.851`) | **6,679,391** | **1,995,504** | **20.89 MiB** |
| **Arm C16** (`Summary-16`) | 32,883,675 (`1.198`) | 30,281,839 (`1.104`) | 2,853,317 chunk + 3,903,314 stop | 1,986,315 | 23,399,725 (`0.853`) | 6,718,415 | 1,984,572 | 59.42 MiB |
| **Arm C32** (`Summary-32`) | 32,883,675 (`1.198`) | 30,281,839 (`1.104`) | 2,701,784 chunk + 4,054,268 stop | 1,986,315 | 23,393,872 (`0.853`) | 6,712,562 | 1,983,775 | 71.92 MiB |

*Note on shipped `ForcedCells` writer counts:* measured directly on these exact 233 blocks in a separate `features = ["owned-writer"]` verification pass (`32,705,252 / 4 = 8,176,313` long rules, `10,115,504 / 4 = 2,528,876` copy commands, `233/233` full-period blocks, `0` fallbacks; `write_owned` 1-pass scan+copy = `114.0 ms`), then `"owned-writer"` was removed so all paired timings below compare against **100% uninstrumented** shipped `ForcedCells` and `ForcedLazyCells`.

**Notable positive structural results:**
1. **Shared winner-phase Tag-DAG beats scalar `Cells` on *all three* grammar/writer metrics simultaneously:**
   - Total joins: **`-14.87%`** (`27.44 M → 23.36 M`; `1.812 r → 1.543 r`), via `2,307,041` bands inside multi-band segments re-absorbed by a second winner before splitting (`310,369` multi-band tag compositions) plus `1,616,034` within-phase tag-cache hits.
   - Long rules (`>16 B`): **`-18.31%`** (`8,176,313 → 6,679,391`), `100.00%` visited (0 dead rules).
   - Deferred copy commands: **`-21.09%`** (`2,528,876 → 1,995,504`; `171.2 MB`, `85.80 B/cmd`). Unlike global long-rule interning (`0212-chatgpt.md` §3, which *increased* copy commands `+53%`), sharing composed phase tags replaces $k$ binary rules `(w_A1, (w_A2, v_i))` with one shared tag rule `(w_A1, w_A2)`, eliminating *both* rules and copy commands.
2. **Arm B2's `other`-pointer cache + zero-alloc tail ties** cut bitset lookups **`-53.95%`** (to exactly `r - 1 = 15,141,385`; L0 single-word hit rate `77.30%`), segment splits **`-34.78%`**, allocated segments **`-70.1%`** (`2.000 r → 0.597 r`, peak live `T = 66,784`, `B = 45,776`), and peak memory **`-48.6%`** (`40.66 → 20.89 MiB`).
3. **Why 2-level Chunk Summary (Arm C16/C32) fails on fragmented suffixes:** arbitrary-position splices and tie isolations split chunks down to **1.93 (`C16`) / 1.98 (`C32`) segments per skipped chunk** (`5.36 M` segments across `2.70 M` whole chunks in `C32`), and adjacent spliced chunks carry distinct tags so tag-equal coalescing merges only **`9.3%`** of splits (`416,894` merges vs `4,495,613` chunk splits, plus `682,276` chunk tag pushdowns). Total locator hops fall only `-14.1%` (`7.86 M → 6.75 M`) while peak memory balloons to `71.92 MiB`.

### 3. Per-Block Quantiles (233 Wikidata Blocks, `data/wikidata-quantiles.txt`)

| Metric | min | p10 | median | p90 | max |
|---|--:|--:|--:|--:|--:|
| `S / r` | 1.291 | 1.730 | 1.837 | 1.909 | 2.082 |
| `phases / S` | 0.572 | 0.616 | 0.641 | 0.673 | 0.835 |
| `ties / S` | 0.480 | 0.524 | 0.544 | 0.578 | 0.775 |
| `b1_hops / strict_phase` | 2.554 | 2.789 | 2.995 | 3.367 | 3.798 |
| `b1_max_hops` (worst phase in block) | 1,055 | 1,244 | 1,446 | 2,182 | 3,754 |
| `b2_bitset / S` | 0.480 | 0.524 | 0.544 | 0.578 | 0.775 |
| `b2_splits / r` | 1.257 | 1.293 | 1.308 | 1.315 | 1.322 |
| `b2_rules / r` | 0.234 | 0.396 | 0.456 | 0.488 | 0.532 |
| `b2_cmds / r` | 0.062 | 0.091 | 0.147 | 0.161 | 0.174 |
| `c32_stop_scans / strict_phase` | 1.514 | 1.533 | 1.554 | 1.581 | 1.680 |

### 4. End-to-End Paired Interleaved Rust Timings (233 Wikidata Blocks, Uninstrumented)

Environment: 2-vCPU Intel Xeon @ 2.30 GHz Linux VM (`rustc 1.99.1`, `opt-level=3`, `lto="fat"`, `codegen-units=1`, 5 paired interleaved rounds alternating arm order `[0..5]` / `[5..0]`, warm reusable buffers, **uninstrumented** `ForcedCells`/`ForcedLazyCells`, `STATS=false`). Note: shared VM host contention causes round-to-round spread, so paired per-round ratios are reported alongside medians (`data/wikidata-summary.txt`).

| Arm | Median total (ms) | vs `ForcedCells` | vs `ForcedLazy` | Round ratios vs `Cells` (5 rounds) | Stage breakdown (median ms) |
|---|--:|--:|--:|---|---|
| **Shipped `ForcedCells`** (`unsafe`) | **1,028.60** | `1.000×` | `0.807×` | `1.00×` | (`198` admitted `Cells`: `755.4 ms`) |
| **Shipped `ForcedLazyCells`** (`unsafe`) | **1,275.27** | `1.240×` | `1.000×` | `1.02–1.50×` | (`228` admitted `LazyCells`: `1,066.0 ms`) |
| **Arm B1** (`RefiningSeg`, safe) | **5,114.95** | `4.973×` | `4.011×` | `4.24–6.08×` | end-to-end |
| **Arm B2** (`RefiningFast`, safe) | **4,224.48** | **`4.107×`** | **`3.313×`** | `3.40–5.26×` | `init=387.5`, `induce=3,546.7`, `write_shared=279.5` (`write_2pass=283.4`) |
| **Arm C16** (`Summary-16`, safe) | **8,626.22** | `8.386×` | `6.764×` | `6.94–10.48×` | `induce=7,920.6` |
| **Arm C32** (`Summary-32`, safe) | **8,721.86** | `8.479×` | `6.839×` | `7.44–9.99×` | `induce=7,988.4` |

## Causal Diagnosis & Verdict

**Verdict: EXACT OPERATION + SCOPED END-TO-END COST OBSTRUCTION (do not enqueue on i9).**

1. **Both per-loser reads AND per-loser writes DO go away inside untouched multi-band segments (`47.88%` of strict losers)**, and the shared winner-phase Tag-DAG + `write_owned_shared` genuinely shrinks the grammar (`-14.87%` joins, `-18.31%` long rules, `-21.09%` copy commands) while closing §6.4's unwritten writer gap with a `279.5 ms` safe-Rust single-reverse-scan writer (nearly tied with `write_two_pass` at `283.4 ms`).
2. **Yet even a completely tree-free locator (Arm B2) loses end-to-end by `4.11×` (`3.31×` vs `LazyCells`) for three quantitative, structural reasons:**
   - **The combinatorial tie floor (`55.18%` of `S`):** Because `ties == r - 1 = 15,141,385` on Wikidata, total phases cannot fall below `0.6466 S` (`1.547×` hard step-count ceiling). Even with zero-alloc tail ties and cached `other` pointers, the `15.14 M` ties still require `15.14 M` bitset lookups, `19.75 M` segment splits, and `30.29 M` word resolutions—each paying random memory accesses into `split_idx`, `segs`, `base_word`, and `t_to_b`/`b_to_t`. At `~37 ns/cut` total in shipped `Cells` (`1,029 ms / 27.44 M`), B2's `induce` spends `~200 ns/phase` (`3,547 ms / 17.74 M`), over `5×` the break-even budget of `58 ns/phase`.
   - **Fragmentation of the remaining `52.12%` of strict losers:** Earlier tie isolations shatter multi-band segments into singletons (`6.41 M` singleton hops, up to `3,754` in one phase), and a 2-level chunk summary (Arm C16/C32) fragments to `<2` segments/chunk because spliced chunks carry distinct tags and cannot coalesce cheaply (`8.39–8.48×` vs `Cells`).
   - **Footprint & prefetch asymmetry:** Shipped `Cells` fits in ~6 MiB with fixed-offset slot arrays and 8 software prefetches (`FAR=12/NEAR=6`); Arm B2 needs `20.89 MiB` across auxiliary locator arrays (`pref`, `split_idx`, `t_to_b`/`b_to_t`, `base_word`, `segs`) plus `init = 387.5 ms` alone (already `37.7%` of `ForcedCells`'s entire runtime!).
3. **What this changes in the programme's picture:**
   - Any one-turn winner-phase constructor whose locator adds `> ~20 ns` of maintenance/lookup work to the `15.14 M` ties (`55.2%` of cuts) cannot beat scalar `Cells` on Wikidata regardless of how fast it jumps over strict phases—even a tree-free flat bitset + static-prefix locator (`0.552 S` bitset lookups, `0` tree rotations) misses break-even by `4.1×`.
   - Conversely, the **shared winner-phase Tag-DAG + `write_owned_shared`** is a verified, exact, command-reducing representation (`-18.3%` long rules, `-21.1%` copy commands, `0` dead rules); any future attempt to capture it cheaply would have to avoid modifying the `55.2%` tie fast path (e.g., running directly on `Cells`'s existing slot layout without a general dynamic range locator).

## Reproduce

```bash
# 1. Extract the 12 pinned Wikidata windows from origin/bench-data (SHA-256 verified against bench/wikidata.json):
git fetch --depth=1 origin bench-data
mkdir -p corpora/windows
for i in $(seq -w 0 11); do git show FETCH_HEAD:windows/wikidata-20261019/w$i.bin > corpora/windows/w$i.bin; done

# 2. Build and run exhaustive small-column, adversarial, and 233-block Wikidata checks + 5-round paired timings:
bash research/synthesis/cells-refining-segment-phase/run.sh corpora/windows 5
python3 research/synthesis/cells-refining-segment-phase/analyze_blocks.py research/synthesis/cells-refining-segment-phase/data/wikidata_blocks.jsonl
```
