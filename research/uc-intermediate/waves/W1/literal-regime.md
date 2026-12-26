# W1 inventor, angle "literal regime": chain-free literal skip sweeps

Wave W1 of `uc-intermediate`, inventor role. Train splits only. These ids were never loaded:
- x1 ids >= 117;
- distinct ids with ord % 50 == 25.

Scripts and outputs are under `waves/W1/literal-regime/`, and every number below is reproduced by the witness
commands in s9. Prices come from `model/MODEL.md` (frozen) and its `inputs/`. Units are x1 ms unless stated.

**Result in one paragraph.**
- **The new operation.** A one-step literal composite, which absorbs a literal successor into its predecessor's
  link, is built **chain-free**. A post-`edited_length` sweep over bytes in descending order composes a literal
  row only over a literal successor whose own byte has already been processed.
- **Law.** No composite is ever skipped: J/dead = 1.0000 on 117/117 TRAIN and 60/60 distinct DEV blocks. The
  removed set is fixed by the constructor, not by the walk parity. It removes **26.93% of m**, against 19.79%
  for the shipped-shape bipartite patch (stops-c L249) and 22.51% for the prior skip-wiring best (R1, W0=2). It
  needs gathers on only 37.37% of m, against 81.9% for a walk-parity sweep.
- **Pricing.** Priced constructor-first, the best body (B2) nets **+2.95 ms x1 central [-11.3, +11.4]**, which
  is sub-bar. Its fixed bookkeeping alone, 4.64 ms, is 30% of its 15.53 ms value. Reaching the bar would need
  <= 0.11 ns per candidate all-in; reaching near-bar would need <= 0.50 ns.
- **The walk-parity variant (B1)** is killed at -5.3 ms.
- **Ceiling.** Even removing every literal visit for free is worth 47.3 ms x1, which is below the 108.8-130.1 ms
  gap.

---

## 1. Inputs read, and the prior closures this angle touches (exact assumptions)

**Closure atlas rows (MODEL.md s6) touched**
- *literal contraction / pairs / streaks: 1.5-1.9 ms net.*
- *chain fold: free fold 9.06-9.79.*
- *wiring variants: Links = Q o D^-1 random on one side.*
- *Links -> Output via link decoders: m probes.*
- *per-byte traversal.*

The prior STOP files behind them were read, and their binding assumptions are as follows.

| prior STOP | mechanism | exact assumptions that bind | what this file changes |
|---|---|---|---|
| R1 `rounds/R1/literal-streaks.md` (STOP, cost bound) | K=2 skip-wiring J(x) = code(F x, F y) \| psi_R(y) on literal x whose successor y is skippable (literal, run width W0..16, not p, not an anchor). The dead set is the walk parity. | (i) Composition pre-wire by a sequential I-order pre-pass, because post-wire gathers (#21, #24) were assumed too dear. (ii) W0 >= 2, because width-1 rows cost one run event each (0.51 removed rows per event). (iii) Walk parity decides the dead set. (iv) Stale chase price 1.433 ns, saving 2.554/2.392 ns. Best: sequential W0=2, 5.98M removed (22.51%) at 10.36-26.89 ms construction (1.73 ns per removed row against <= 1.21 allowed), net +4.91 best. | (i) The post-wire gather is measured, not assumed (E0 LRU + E1 Cachegrind, s3.3). (ii) W0 = 1 is included, since the per-row sweep has no run events. (iii) **Walk parity is replaced by a chain-free order (s3.1)**, so no composite is wasted. |
| stops-c L249 pull-form literal-pair patch (STOP, CONSTR + SHARE) | A pre-chosen bipartite set: v is deleted when u, v are forward-literal with byte(u) in A and byte(v) in B. Uses B-first wiring, an isB bitset and arithmetic pair codes. | m falls 19.79%. Wiring increment 0.242 ns/row: order + bitset 0.088, classification 0.057, eligible patch 0.097. **Post-wiring saving only 0.382 ns/row**: chase 0.275, spelling 0.107, because "spelling is only 4.9% faster for 19.8% fewer codes". Net 1.5/1.9 ms wall, free ceiling ~10.1 ms x1. | The chain-free order needs no byte classes and no bitset. Its candidate test is one compare against `ret_start[a+1]`. It removes 36% more rows (26.93% of m). It must run after `edited_length`, so it pays a separate sweep (s4). |
| stops-c L250 / L251 | Plain wiring from literal monotonicity; coalescing adjacent literal bands | Placing the translation pieces *is* the permutation (SHARE). A removed band is worth 3.5-4.0 ns. | Not reopened. The per-band price is reused for B1's band iteration. |
| `bwt-digram-return-map` (#24, dead-ends.tsv:24) | 1-hop digram contraction with a pre-chosen eliminated set E (K -> E -> K) | E -> E transitions in hex/digit buckets limit the cut. A new constructor cost 52-56 ms (1W), 1.169-1.179x. | The chain-free set needs no pre-chosen E. E -> E chains are cut greedily in byte order, and Open's construction is kept. |
| BRIEF s4 #21 (post-Open row-graph contraction) | Chasing 13.5M row edges costs more than emitting | Contraction over all rows | Only literal rows are touched, and only 37% of m is gathered. |
| R2 identifier-core, R6 identifier-io-bound | D2 two-phase lanes; D0 pack8/pack16 literal spelling | D2 hop work -8.98 ms consumed by units/refill/dispatch. D0 -0.84/-0.46 ms. | Not reopened. B2 changes neither spelling nor lanes. |
| R9 IH literal fold; chain fold | Elimination-internal literal folds | Per-strip guard mispredicts; 1.2-2.0 ms | Not touched. B2 runs after construction. |

The frozen prices used are from MODEL.md s2:
- removed visit 2.17 (2.6 optimistic);
- chase hop 1.10;
- random gather L2 1.33 / L3 4.45;
- dependent L1 load 1.02 per lane;
- branch mispredict 3.65;
- `put_inline_le16` 5.55 (inputs/pic-vocab_prices.md);
- `wire_row` 0.214;
- seal and wire band 3.5-4.0 (marginal);
- bookkeeping margin 1.3x (s3 rule 2).

The traffic rule is s4. Conversion is 0.385 ms wall per ms x1 (single body).

**Pessimistic removed-visit value used as the lo end: 1.52 ns** = chase 1.10 x 0.887 + spelling 0.54. The 0.887
is R1's reuse factor: skipped visits reuse lines. The 0.54 is the spelling saving measured per removed code in
L249: 0.107 / 0.1979.

## 2. The literal regime on captures (E0, TRAIN 117 blocks; `streaks.py`, `agg_streaks.py`)

- m = 13,042,101.
- Literal visits = 10,692,603 (81.99% of m).
- 1,172,314 maximal literal streaks in tour order, mean 9.12 visits.

| streak length (visits) | streaks | literal visits | share of literal visits |
|---|---:|---:|---:|
| 1 | 310,464 | 310,464 | 2.90% |
| 2-3 | 242,120 | 607,612 | 5.68% |
| 4-7 | 265,194 | 1,352,962 | 12.65% |
| 8-15 | 155,102 | 1,532,278 | 14.33% |
| 16-31 | 53,142 | 1,127,461 | 10.54% |
| **32-63** | **146,078** | **5,744,666** | **53.73%** |
| 64+ | 214 | 17,160 | 0.16% |

| bracket (word before -> word after) | streaks | literal visits | share |
|---|---:|---:|---:|
| short 2-16 B -> short | 540,469 | 2,976,151 | 27.83% |
| **short -> long > 16 B** | 367,413 | 5,967,291 | **55.81%** |
| long -> short | 151,167 | 700,146 | 6.55% |
| long -> long | 113,265 | 1,049,015 | 9.81% |

- **Literal rows by own L-run width:** w=1 45.8%, w=2 12.0%, w=3 5.4%, w=4 5.5%, then 1.7-3.9% for each width
  from 5 to 16.
- **Streaks of 32 visits or more** (the identifier class: GUID-like statement ids and numeric ids) hold **53.89%**
  of literal visits. **67.30% of those are width-1 rows**: each is its own context, so no run structure predicts
  its successor.
- **Adjacent literal pairs in tour order:** 9,520,289. Of these, 69.27% have equal own width, and 29.44% have equal
  width >= 2. The latter are strand bundles, R1's towers.
- **What ends a streak:** 65.6% of literal visits sit in streaks that end in a long word, i.e. where the text
  re-enters a repeated template through thick strips. The long word before a long-bracketed streak averages
  106.6 B.

**Consequence for the angle.** The literal mass is dominated by width-1 identifier rows. They are unpredictable
from runs, so any exact scheme must make at least one random access per literal row, either in construction or in
consumption. The only lever left is to merge a literal visit's hop, tape code and spell into its predecessor's.
That is K=2 composition, worth at most half the literal visits (in a streak of L literal visits at most
floor(L/2) can be absorbed). The family ceilings are:
- all literal visits removed free: 21.78M x1 x 2.17 = **47.3 ms** (56.6 at 2.6). That is 36-52% of the gap, so
  this is not a destination family.
- K=2 maximum (half): 23.6 ms (28.3 at 2.6).

## 3. New invariants (exact counts, TRAIN; DEV distinct for robustness)

### 3.1 The chain-free law (new operation)

**Setting.**
- Open's plain links after `edited_length`: `edges[x] = code << bits | psi_R(x)`, with code = F[x] (< 256) exactly
  for literal x.
- The 96 lane anchors and p already carry the stop-code sentinel. This is Open's own `chase_pages` sentinel,
  installed before the sweep rather than after.
- **Sweep.** Visit bytes a = 255 .. 0. In byte a, take each literal source x in increasing D. Let
  y = psi_R(x). If y lies in a strictly higher byte (D(y) >= ret_start[a+1]) and y's link is still a plain
  literal code, write J(x) = code(a, F[y]) << bits | psi_R(y).

**Law.** No composite J(x) is ever skipped by the chase. Therefore dead = J, exactly.

**Proof.**
1. x is skipped only if its unique predecessor w = LF_R(x) holds J(w).
2. That requires F[x] > F[w] and x plain when w is processed.
3. Byte F[x] > F[w] is processed before byte F[w], so J(x) was already decided by then.
4. If J(x) was written, x's code is a bigram code (>= 256), so w cannot compose over x.

The same argument holds in ascending order (F[y] < F[x]) and with same-byte pairs taken in D order (dasc, ddesc).

**Counts** (`chainfree.py`, `agg_chainfree.py`):

| order | candidates (gathers) | / m | J = dead | dead / m | dead / literal | J / dead | dead / cand | bigram codes (max/block) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| asc | 5,301,243 | 40.65% | 3,446,809 | 26.43% | 32.24% | **1.0000** | 0.650 | 64,537 (876) |
| **desc** | **4,873,858** | **37.37%** | **3,512,747** | **26.93%** | **32.85%** | **1.0000** | **0.721** | 76,595 (1,079) |
| dasc | 5,596,531 | 42.91% | 3,529,094 | 27.06% | 33.01% | 1.0000 | 0.631 | 68,059 (908) |
| ddesc | 5,086,913 | 39.00% | 3,550,434 | 27.22% | 33.20% | 1.0000 | 0.698 | 78,731 (1,105) |
| contrast: asc then desc (not chain-free) | - | - | 5,547,470 J / 4,243,335 dead | 32.54% | 39.68% | 1.3073 | - | - |
| contrast: walk-parity in-place (B1) | 10,683,444 | 81.92% | 6,312,110 J / 4,330,468 dead | 33.20% | 40.50% | 1.4576 | 0.405 | 137,619 (1,897) |
| contrast: walk-parity two-phase | 10,683,444 | 81.92% | 9,512,094 J / 5,006,551 dead | 38.39% | 46.82% | 1.900 | 0.469 | 157,635 (2,203) |

- **desc dead/m per block:** min 24.30%, p10 25.11%, median 26.90%, max 29.87%.
- **desc dead rows by class:** width-1 1,681,387; width >= 2 1,831,360.
- **DEV (distinct, 60 blocks):** desc dead 24.14% of m, candidates 35.04%, J/dead 1.0000 on 60/60, codes max
  1,109.
- The fused-in-wiring yield (`fused.py`, compose iff F[y] > F[x] in byte-descending wiring) is identical to desc:
  3,512,747 = 3,512,747. Fused composition would be chain-free too, but it is blocked (s4.6).

### 3.2 Sweep-order monotonicity: bigram codes are sequential

- Within byte a, literal sources ascend in D, their successors ascend (Lean `psi_m_strictMono_on_literal_bucket`),
  and F is sorted, so F[y] is non-decreasing along the sweep.
- Hence each composite bigram (a, b) is one contiguous run of the sweep. Measured: pairs == runs on 117/117 blocks
  (two-phase census, `locality.py` D).
- So codes are allocated by a single compare per candidate (b != prev_b), predictable except at the 76,595 pair
  changes. No hash and no 256 x 256 table is needed.
- Worst block uses 1,079 codes (desc), against the 16,383 stop at 18 bits on top of Open's ~1.8k.

### 3.3 Composition gathers are local; the chase is not (E0 LRU + E1 Cachegrind)

**E0 model.** Fully associative LRU over 64 B lines: 512 lines (32 KiB, L1) and 4,096 lines (256 KiB, the i9 L2).
Open's 12-lane 96-anchor quantum order is modelled for the chase (`locality.py`).

| access stream | count | L1 | L2 | beyond L2 |
|---|---:|---:|---:|---:|
| chase hops, all | 13,042,101 | 12.0% | 56.7% | 31.3% |
| chase hops onto literal w=1 rows | 4,902,517 | 8.7% | 54.1% | 37.2% |
| **B2 (desc) candidate gathers**, all | 4,873,858 | **58.9%** | 27.3% | **13.7%** |
| B2 gathers, y literal w=1 | 2,180,620 | 34.1% | 47.2% | 18.7% |
| B2 gathers, y literal w >= 2 | 2,425,008 | 79.4% | 11.3% | 9.3% |
| B1 (parity) gathers, all literal sources | 10,683,444 | 54.9% | 29.6% | 15.5% |

On DEV the larger m (mean 202K, i.e. 790 KiB of links) raises the B2 beyond-L2 share to 20.3%.

**E1 Cachegrind (deterministic).**
- Setup: `vmcheck`, I1/D1 32 KiB 8-way, LL = 256 KiB 4-way standing in for the i9 L2, no prefetcher.
- The sweep's sequential scan misses (`scan_only`) are separated from its random-gather misses.
- Chase counts cover the plain and the composed chase together.

| block | m | chase D1 miss / hop | chase LL miss / hop | sweep D1 miss / cand | sweep LL miss / cand | of which sequential | random LL miss / cand | ratio to chase LL |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 89,874 | 0.843 | 0.197 | 0.472 | 0.133 | 0.088 | 0.045 | 0.23 |
| 30 | 175,783 | 0.881 | 0.467 | 0.576 | 0.288 | 0.086 | 0.201 | 0.43 |
| 90 | 221,139 | 0.881 | 0.539 | 0.544 | 0.313 | 0.090 | 0.223 | 0.41 |

**Calibration to the measured chase hop** (1.10 ns):
1. Weight the misses at 1.33 for a D1 miss that hits L2 and 4.45 for an L2 miss.
2. Take the chase's weighted cost as 1.10 ns.
3. The sweep's random-gather memory part per candidate then comes out at 0.41 / 0.53 / 0.50 ns on blocks
   0 / 30 / 90.

The test kernel retires 37.7 instructions per candidate (scalar), so the full sweep is bounded by instruction
throughput, not by memory (s4.2).

### 3.4 Rows touched by the B2 scan

- The descending suffix scan touches 6,872,879 rows on TRAIN, 1.410 per candidate (52.7% of m). The extra rows
  are non-literal rows interleaved in the candidate suffix, plus one stopping row per byte (`touched.py`).
- Literal/non-literal transitions: 453 per block. Bytes with sources: 83.1 per block.
- So the scan's branches are predictable. The interleaved rows are a real sequential cost.

### 3.5 Output equivalence on every link map (exactness law)

- Every composite has J(x) = psi_R(psi_R(x)), with the skipped intermediate psi_R(x) a non-anchor literal row whose
  link was plain when read.
- So each chase segment's *covered* row sequence (visits, plus each composite's intermediate) is exactly the
  psi_R orbit from its anchor to the next anchor.
- Counting covered = hops + composite hops therefore gives the same (count, follower map) as Open's
  (taken, follower). This holds for **any** link map, including malformed or non-injective ones.
- Open's acceptance (`taken == m`, one 96-cycle, the `taken > m` loop bound) is reproduced decision for decision,
  and an accepted walk spells the identical bytes.

**Replay** (`replay.py`). This is a segment-faithful chase with sentinels, and the bytes are spelled from the
dictionary.

| replay | blocks | accepted | output bytes equal to T | J == dead | malformed probes equivalent | codes max |
|---|---|---|---|---|---|---|
| B2 desc, TRAIN | 117 | 117 | 117 | 117 | 117 | 1,079 |
| B2 desc, DEV | 60 | 60 | 60 | 60 | 60 | 1,109 |
| B1 parity, TRAIN | 117 | 117 | 117 | n/a | 117 | 1,897 |
| B1 parity, DEV | 60 | 60 | 60 | n/a | 60 | 2,009 |

The probes are 4 per block: 2 successor swaps and 2 non-injective merges, all applied before the sweep.

## 4. Bodies (MODEL.md s7 form, constructor first)

x1 scaling: TRAIN counts x 26,567,581 / 13,042,101 = **x 2.03706**, applied by retained visits. Distinct blocks
are priced separately in s4.5.

### B2. Chain-free descending literal skip sweep (the body)

**1. Signature.**
- Input: Open's links after `edited_length`, its dictionary, `rle_meta.ret_start[257]`, and the chase sentinels.
- Intermediate: the same `edges[0..m)` with composite links on chain-free literal sources, plus about 670 two-byte
  inline16 entries per block (max 1,079).
- Output: the same `Program`. The chase counts covered rows. Emit is unchanged, since composites are ordinary
  short codes.
- Replaces: 7,155,687 x1 chase hops, page-tape codes and short-code spells (26.93% of m).
- Adds a post-`edited_length` pass. Nothing in front, arena, eliminate, seal or wiring changes.

**2. Constructor price (first).** Counts are TRAIN x 2.0371; the range is [lo, central, hi] in ms x1.

| item | count x1 | unit [lo, central, hi] | ms [lo, central, hi] |
|---|---:|---|---|
| candidate compose: sequential read of edges[x], candidate compare, gather edges[y], literal test, select, store | 9,928,356 | [0.50, 0.80, 1.40] ns | [4.96, 7.94, 13.90] |
| non-candidate rows passed by the scan (sequential read + predictable test) | 4,072,132 | [0.10, 0.25, 0.37] ns | [0.41, 1.02, 1.51] |
| bigram code allocation: mispredict + slot/len push, x 1.3 bookkeeping margin at central/hi | 156,029 | [4.65, 11.96, 17.16] ns | [0.73, 1.87, 2.68] |
| scan transitions (105,549 x 3.65 ns) + byte setup (19,362 x 5 ns), x [1.0, 1.3, 1.6] | - | - | [0.48, 0.63, 0.77] |
| chase covered count: SIMD compare + popcount per lane-quantum (800.8k quanta = 1.32 turns/hop x 19.41M hops / 32), x 1.3 | 800,800 | [0.3, 0.5, 1.0] ns x 1.3 | [0.31, 0.52, 1.04] |
| sentinel install moved before the sweep; restore unchanged | 96 per block | 0 | 0 |
| allocations: none (in place; inline16 already reserves 2,048 entries, growth once per Buffer) | - | 0 | 0 |
| **constructor** | | | **[6.89, 11.98, 19.90]** |

Where the unit prices come from:
- *Candidate compose.* The lo end is the E1-calibrated memory part (0.41-0.53) with full overlap and an AVX2
  vectorised kernel. It matches L249's measured patch price of 0.49 ns per patched row. The hi end is a scalar
  kernel: about 14 instructions at IPC 3 (0.88 ns) plus a non-overlapped memory part (0.53).
- *Non-candidate rows.* About 50% of `wire_row`.
- *Bigram code allocation.* R1 charged `put_inline_le16` per composite code.

**3. Consumer price.**

| item | ms [lo, central, hi] |
|---|---|
| emit: composites are 2-byte inline16 codes on the unchanged short-code path; no new branch | 0 |
| dictionary hot set +11.1 KiB average (+17.9 KiB max) beside ~30 KiB: more slot loads miss L1 | [0.3, 0.6, 2.3] |
| `edited_length` / RLE1: runs before the sweep; edited rows carry codes >= 256 and are never composed or skipped | 0 |
| CRC tiling, first touch, output bytes: unchanged (byte-identical stream) | 0 |
| **consumer delta** | **[0.3, 0.6, 2.3]** |

**4. Removed shipped cost and net.**
- Removed: 7,155,687 removed visits x [1.52, 2.17, 2.6] = [10.88, **15.53**, 18.60] ms x1 (lane stages: chase,
  tape, per-event spelling).
- **Net = 15.53 - 11.98 - 0.60 = +2.95 ms x1 central**, range [10.88 - 22.20, 18.60 - 7.19] =
  **[-11.32, +11.41]**.
- In wall time: 1.14 ms at 0.385. This is 2.3-2.7% of the gap; the free ceiling of 18.6 ms is 14-17%. **Not a
  destination body.**
- **Allowance.** To reach the 9.80 bar, the candidate compose must cost <= (15.53 - 9.80 - 4.64) / 9.93M =
  **0.11 ns** all-in. To reach the 5.9 near-bar line it must cost <= **0.50 ns**, which is the optimistic
  vectorised end.

**5. Traffic.**
- New per-block working set: dictionary +11.1 KiB; page tape -61.4 KiB (271 -> ~210 KiB, at 2 B per removed code);
  edges unchanged (in place). Net **-50 KiB**.
- 1.43 - 0.05 + 0.88 = 2.26 MiB, which is still above 2 MiB. The partial credit is 15.8% of the excess, applied
  to the tape share of the cliff (+129 MB x4): about 5 MB x1, i.e. ~0.05 ms. That is negligible and is not
  counted.
- B/B delta: -0.068 gross scratch writes at most (14.3 MB x1 of tape against 209.7 MB of output); credited
  about -0.004.

**6. Exactness and malformed input.**
- Exactness is s3.5. Composites are psi_R^2 steps over non-anchor literal intermediates, and the chase counts
  covered = hops + composite codes, a contiguous code range compared with SIMD.
- Acceptance is identical to Open's on every link map. Replays are byte-exact on 117/117 TRAIN and 60/60 DEV,
  with 4 malformed probes per block equivalent.
- **Refusal and fallback points are Open's own:** capture refusals, `edited_length` refusals, chase
  `taken > m` (now `covered > m`), and the 96-cycle check. A refused block re-runs as today, at the shipped
  fallback price; B2 adds no new refusal.
- **Code-space guard.** Composition stops, with the remaining links plain, when `lens.len()` reaches
  `stop - 1`. This is exact, because a partial composite set is still exact.
- **Memory safety.** Every gathered index is a target value already present in `edges` (written by wiring or
  `edited_length`), so the chase's own index invariant covers it. Each composite target is an existing target.
  On a malformed map where monotonicity fails, codes may be allocated twice for one pair, which is harmless and
  bounded by the guard.
- **New unsafe code would need B5.** The kernel needs `get_unchecked` gathers under the same proof the chase
  uses.

**7. Closure rows and escape.**
- *literal contraction / pairs / streaks (1.5-1.9 ms).* B2 escapes L249's binding "pre-chosen bipartite set, 19.8%
  cut, classification + bitset 0.145 ns/row" with a 36% larger exact cut, no classification and no bitset. It
  escapes R1's binding "walk parity + pre-pass per run event" with no parity waste and no run events.
- It does **not** escape the SHARE half of L249's binding. The value per removed literal visit is 2.17 (or less:
  L249 measured 0.54 ns of spelling per removed code). The sweep must touch 1.39 candidates and 1.96 rows per
  removed visit, and pay 4.64 ms of fixed bookkeeping.
- **Verdict: sub-bar composition element.**

**8. Witness.**
```
cd /home/user/mibz2/research/uc-intermediate/waves/W1/literal-regime
python3 chainfree.py x1 $(cat train_ids.txt) > chainfree_train.raw && python3 agg_chainfree.py chainfree_train.raw
python3 replay.py desc x1 $(cat train_ids.txt) > replay_desc_train.jsonl
python3 touched.py x1 $(cat train_ids.txt) > touched_train.jsonl
```

### B1. Walk-parity in-place literal skip sweep (killed)

**Signature.**
- An in-place post-`edited_length` sweep over **all** literal sources in increasing D.
- It composes whenever y's link is still a plain literal code (y not an anchor or p).
- The dead set is the walk parity: R1's skip-wiring at W0 = 1, built by gathers.

**Constructor (x1).**

| item | ms [lo, central, hi] |
|---|---|
| gathers on 21,762,848 literal sources at [0.50, 0.80, 1.40] ns | [10.88, 17.41, 30.47] |
| 459k literal bands iterated at 2.5-4.65 ns, x 1.3 | [1.15, 2.24, 2.78] |
| 280,339 bigram codes | [1.30, 3.35, 4.81] |
| chase covered count | [0.22, 0.48, 0.95] |
| **constructor** | **[13.55, 23.48, 39.01]** |

- **Consumer delta:** about 1,200 more codes per block, 19 KiB: [0.4, 1.0, 3.0].
- **Removed:** 8,821,436 x [1.52, 2.17, 2.6] = [13.41, 19.14, 22.94].
- **Net central -5.34 ms x1, range [-28.6, +9.0]. Killed.** Walk parity wastes composites (J/dead 1.458) and
  needs a gather on every literal row (2.47 per removed visit).
- Exactness and the malformed plan are as B2's (replays in s3.5). Traffic is as B2, with the dictionary
  +19 KiB and the tape -76 KiB.
- **Witness:** `python3 locality.py x1 $(cat train_ids.txt) > locality_train.jsonl && python3 agg_locality.py
  locality_train.jsonl`; `python3 replay.py parity x1 $(cat train_ids.txt)`.

### 4.5 Distinct blocks (priced separately, MODEL s3 rule 6)

On DEV (60 blocks, m mean 202K, 4.45 B a visit), B2 per retained row works out as follows:
- value: 0.2414 x 2.17 = 0.524 ns;
- cost: candidates 0.3504 x ~1.0 ns (beyond-L2 share 20.3% against 13.7%, so the memory part scales up), plus
  bookkeeping ~0.18;
- **net per row ~0.**

B1 on DEV: dead 30.15% of m, gathers 76.7% of m, so net per row is negative.

### 4.6 Variants considered and dropped (numbers in the scripts)

- **asc / dasc / ddesc.** Each is dominated by desc: more candidates per removed row, or +1.1% dead for +4.4%
  candidates.
- **asc then desc.** Not chain-free: J/dead 1.31, 32.54% of m, with the candidates of both passes.
- **W0 = 2 in place.** Dead 20.31% of m at the same gather count.
- **Short-word x composites** (word(x) ++ F[y]). Two-phase gives +4.9% of m dead, but about 1,700 new inline codes
  per block (~27 KiB) cost more than they save.
- **K = 3.** R1: 3-byte codes overflow code space on 43 blocks.
- **Fused into byte-descending wiring.** Same yield as B2, with no separate scan (saves ~1 ms + the sequential
  read share). It is **blocked by exactness**:
  - `edited_length` runs after wiring and needs plain links. AaBand intersection and the
    `cmp2/cmp3_single_hop` probes read single-step words, and a literal count byte absorbed into a composite
    would escape the RLE1 edit.
  - A not-yet-wired `edges[y]` holds stale arena/strip words that can read as a literal code (the zero-filled
    long-dedup table reads as code 0 -> target 0).
  - Rescue would need non-literal-first wiring plus a composite-aware `edited_length`. At L249's measured
    increments (0.328 ns/row scaled to 37% candidates, plus codes), a fused B2 would net about +4.4 ms, still
    sub-bar.

## 5. FROZEN forecast (written and frozen before any held-out split was read; held-out splits never read)

| key | body | constructor ms x1 [lo, c, hi] | consumer delta | removed | net central | net [lo, hi] | WS / traffic | verdict |
|---|---|---|---|---|---:|---|---|---|
| B2 | chain-free descending literal skip sweep | [6.89, 11.98, 19.90] | [0.3, 0.6, 2.3] | 15.53 [10.88, 18.60] | **+2.95** | [-11.32, +11.41] | -50 KiB/block; -0.004 B/B credited (-0.068 gross) | **sub-bar** (composition element) |
| B1 | walk-parity in-place literal skip sweep | [13.55, 23.48, 39.01] | [0.4, 1.0, 3.0] | 19.14 [13.41, 22.94] | **-5.34** | [-28.6, +9.0] | -57 KiB/block | **stop** (killed) |

**Family verdict.** For literal K=2 skip by link composition (walk-parity or chain-free, pre- or post-wire), the
**bar is closed**. The binding cost is the per-candidate sweep price, at least 0.41-0.53 ns of memory alone,
calibrated E1, plus about 0.3-0.9 ns of instruction throughput. To that is added 4.6 ms of fixed bookkeeping,
against a value of 2.17 x 0.72 = 1.56 ns per candidate.

Reopen only with either of:
- an i9 measurement of a candidate compose at <= 0.11 ns all-in (bar), or <= 0.50 ns (near-bar);
- a removed-visit value of at least (9.80 + 12.58) / 7.156M = **3.13 ns**. The frozen model says 2.17, and L249
  measured about 1.9.

## 6. VM check (reject-only, E2): inconclusive instrument, no rejection drawn

`vmcheck/` is a separate tiny crate with its own target dir. Its kernels run on link tables dumped from TRAIN
captures:
- the Open-shaped 12-lane chase;
- the B2 sweep: branchy, branch-minimised, and decoupled with prefetch;
- a scan-only kernel and a gather-only kernel.

Results, with the 4-core VM shared with other workers:

| run | chase ns/hop | B2 sweep ns/cand (branchy / bm / decoupled) | scan only | gather only, sweep order / random | full ascending branch-free scan ns/row |
|---|---|---|---|---|---|
| `vm_out.txt` (3 runs, 8 blocks) | 1.50-1.98 | 5.48-5.95 / 6.27-6.80 / 7.45-8.08 | 1.98-2.16 | - | - |
| `vm_out2.txt` (loaded) | 3.33-5.14 | 10.16-10.57 / 14.9-15.8 / 16.5-16.6 | 4.76-5.08 | 0.89-1.17 / 1.02-1.44 | 1.25-1.50 |
| `vm_out3.txt` (loaded) | 3.24-5.26 | 10.21-10.56 / 11.3-12.4 / 14.8-15.6 | 3.15-3.57 | 0.80-0.99 / 0.93-1.28 | 1.44-1.69 |

**Reading.**
- Gathers alone in sweep order cost 0.18-0.30 chase hops. This is consistent with s3.3.
- The full sweep in these naive kernels costs 2-3.4 chase hops per candidate. If that transferred, B2 would be
  rejected (36 ms of construction).
- But the same VM charges a vectorisable branch-free sequential scan 1.25-1.69 ns per row, more than 10x any
  plausible i9 price. So the instrument is throughput- and bandwidth-starved, and biased against throughput-bound
  kernels relative to the latency-bound chase.
- No rejection is drawn and no support is claimed.
- `covered == m` held on every run of the composed table, an independent check of s3.5.

## 7. Counterevidence and risks

- **The removed-visit value is the largest soft term.** L249 measured that 19.8% fewer codes made spelling only
  4.9% faster, i.e. about 0.54 ns per removed code. With the frozen chase hop that is about 1.64-1.9 ns per removed
  visit, not 2.17. At 1.64, B2's central net would be -0.8 ms.
- **The candidate compose price has no hardware measurement for this loop.** L249's 0.49 ns per patched row is the
  closest i9-anchored price, and it was measured fused inside wiring.
- **Dictionary growth beside the CRC tile in L1** is priced by judgement ([0.3, 0.6, 2.3]).
- **The E0 LRU model overstates the chase's misses** relative to the measured 1.10 ns hop: catalog prices on the
  LRU mix give 2.16 ns. All memory terms are therefore calibrated to the chase, not priced raw.
- **Composition** with other lane bodies at c = 0.88 lowers B2 further.

## 8. Next questions

1. Can a vectorised, run-bounded B2 kernel (AVX2 gather over the 285 candidate regions a block) be shown in E1 to
   need <= 4 instructions and <= 0.25 random LL misses per candidate? That is the only route to the 0.50 ns
   near-bar allowance.
2. Can `edited_length` be made composite-aware (or RLE1 count rows pre-marked) so that B2 fuses into
   byte-descending wiring? The yield is identical (26.93%). This would remove the separate scan and the
   sequential reads, about 1-3 ms of the constructor.
3. What is the measured per-removed-code spelling saving on the 0.5.38 emit at ten workers? L249's 0.54 ns would
   close B2 at the central; the frozen 2.17 assumes about 1.07.
4. The identifier class (53.9% of literal visits, 67.3% width 1) is untouched by any K=2 body beyond half its
   visits. Is there an exact consumer that spells hex-identifier streaks from a row-order structure without one
   random access per byte? Prior evidence (R2 D0 packs, R6 I/O floor) says no.
5. Does the chain-free law transfer to other one-step absorptions? Candidates are short-word x plus a literal y, or
   a literal x plus the first byte of a long word. Chain-freedom holds for any processing order in which the
   absorbed row's decision is final before its absorber reads it.

## 9. Files and witness commands

All files are under `/home/user/mibz2/research/uc-intermediate/waves/W1/literal-regime/`. Each command runs in
about 1-2 min on 3 cores.

| file | content | regenerate |
|---|---|---|
| `train_ids.txt`, `dev_ids.txt` | `B.split('x1')[0]` (117 ids, all < 117); `B.split('distinct')[0]` (60 ids, all ord % 50 == 0) | `python3 -c "import sys; sys.path.insert(0,'../../../tools'); import blocks as B; print(' '.join(map(str,B.split('x1')[0])))"` |
| `streaks.py`, `agg_streaks.py`, `streaks_train.jsonl`, `streaks_train_summary.txt`, `streaks_e12.jsonl` | s2 census | `python3 streaks.py $(cat train_ids.txt) > streaks_train.jsonl; python3 agg_streaks.py` |
| `locality.py`, `agg_locality.py`, `locality_{train,dev}.jsonl`, `*_summary.{txt,json}` | s3.3 chase and gather LRU locality; parity sweeps (B1); W0=2; bigram pieces | `python3 locality.py x1 $(cat train_ids.txt) > locality_train.jsonl; python3 agg_locality.py locality_train.jsonl` (DEV: `distinct`, `dev_ids.txt`) |
| `chainfree.py`, `agg_chainfree.py`, `chainfree_{train,dev}.jsonl`, `*_summary.{txt,json}` | s3.1 chain-free law, all orders | `python3 chainfree.py x1 $(cat train_ids.txt) > chainfree_train.raw; python3 agg_chainfree.py chainfree_train.raw` |
| `fused.py`, `fused_train.jsonl` | s4.6 fused-wiring yields | `python3 fused.py x1 $(cat train_ids.txt)` |
| `touched.py`, `touched_train.jsonl` | s3.4 scan rows | `python3 touched.py x1 $(cat train_ids.txt)` |
| `replay.py`, `replay_{train,dev}.jsonl` (B1), `replay_desc_{train,dev}.jsonl` (B2) | s3.5 exactness and malformed probes | `python3 replay.py parity x1 ...`; `python3 replay.py desc x1 ...`; `distinct` likewise |
| `vmcheck/` (`dump.py`, `src/main.rs`, `Cargo.toml`, `vm_out*.txt`, `cg_b{000,030,090}.out`) | s6 VM check and s3.3 E1 Cachegrind | `cd vmcheck; python3 dump.py 0 15 30 45 60 75 90 105; CARGO_TARGET_DIR=$PWD/target cargo build --release; ./target/release/vmcheck 000 015 030 045 060 075 090 105; valgrind --tool=cachegrind --cache-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 --cachegrind-out-file=cg_b000.out ./target/release/vmcheck cg 000; cg_annotate cg_b000.out` (dumps and target dir are deleted after use) |

Parallel runs (`xargs -P 3`) can interleave JSON lines; the aggregators parse with `raw_decode` and re-sort by id.
