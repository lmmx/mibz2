# R4 construction-lower-bound: a lower bound on band-construction events across all construction orders

Status: COMPLETE (2026-12-24, worker R4 "construction-lower-bound"). Build-free (Python + numpy on captures, core Lean).
Verdict: **IMPOSSIBILITY, scoped to model M** (all interval-composition constructions of Open's sealed bands, in
any order, with any sharing). Every exact construction in M performs at least **d_2 = r2_E = 1,831,217
compositions x1**. Open performs **2,668,970 = 1.4575 x** that bound. On the 12 blocks counted here the ratio runs
from 1.33 to 2.09, and the all-233 median is 1.44. Any redesign that changes the event count can remove at most Open's 837,753 duplicate
junction creations. That is **<= 9.22 ms x1 pf at Open's stale stage price (1.14 bars, and only with zero selection
overhead)**, and **<= 4.47 ms (0.55 bar) at i9 floor prices**. Simulation-style constructions (P8, P10 prefix reuse,
the R2 tower) need 1.57-4.21 x Open's compositions.

## Question

Three exact constructions of Open's 827,858 sealed bands and words exist (x1):
- Open right-end Rauzy elimination: 2,668,970 node steps, 32,908,218 tape bytes;
- R2 cut-orbit-bands backward tower: 9,767,342 pieces, 6,040,140 compressed events;
- P8 forward simulation: 11,244,755 dependent steps = 12,072,613 word bytes.

R2 streaming-induction proved an impossibility for Open's own order only. The rauzy-census proved the floor r2_E
for Rauzy orders on Open's arena only. **Changed premise:** this round bounds all construction orders and
algorithms. It defines a model that contains all three constructions, derives a lower bound on events, counts it
exactly on fresh blocks and decides whether Open's 2.67M is within a small constant of the bound.

## Mechanism or bound (exact)

### Model M (interval-composition constructions)

The atoms are the pieces of Open's arena E:
- **top pieces:** strips (thick fragments, with a thick run containing the primary row p split at p) and R-blocks
  (maximal R intervals in row order; p is a singleton R-block);
- **bottom pieces:** strip images LF(S) and I-gaps (maximal J runs between strip images in F order, J = LF(R)).

Open does not split I-gaps at byte buckets. R2's roots do, which gives a finer variant with +11,847 atoms x1.

A state is a set of pieces, each a row interval with a translation and an **atom word**. The operations are:
- **split/restrict:** the word is unchanged;
- **compose:** a piece A whose image meets the domain of a piece B gives a piece with word w_A ++ w_B. This is
  the only operation that creates a new adjacency;
- **factor:** take any factor of an existing word, for free. This generously covers middle sub-pieces,
  copies and LZ-style reuse;
- **compare, test, lookup, emit:** free.

The output is Open's sealed bands. Each band is a piece whose word is its atom path (I-gap, S_1, ..., S_k,
R-block), and its byte word follows from the strips' bytes.

M contains:
- **Open's elimination.** Every bw/tw/eq step composes one top node with one bottom node and creates exactly one
  junction (last atom of x, first atom of y). The replay identity below shows this.
- **The R2 tower.** Each floor composes the piece below with a strip.
- **P8.** Each step composes the walk prefix with the next strip.
- **P10 prefix reuse.** Shared prefixes are DAG sharing.
- **Others:** every Rauzy order of the census, chain compression, doubling and hash-consing.

### Junction bound (theorem, Lean-checked)

**Lemma.** In any word program (atoms, free factors and concatenations of earlier words, in any order, with any
reuse), the number of distinct bigrams in all produced words is at most the number of concatenations. Each
concatenation creates at most one new bigram, its junction. Atoms and factors create none.

Two core Lean 4.37.1 files prove it. Both depend only on propext, Classical.choice and Quot.sound, with no sorry:
- `construction-lower-bound/JunctionProgram.lean`, theorem `program_bound`, covers arbitrary programs of
  atom/factor/cat steps.
- `construction-lower-bound/JunctionBound.lean`, theorem `distinct_bigrams_le_nodes`, covers composition DAGs
  closed under children. It also proves `bigram_mem_juncs`: every bigram of a derived word is the junction of some
  node in its derivation.

**Identification.** The bigrams of the band words are exactly the E-overlay pieces, the nonempty intersections
of a bottom piece and a top piece:
- Every row y lies on exactly one band path. If y is in J it starts a band. Otherwise psi(y) is a strip row and y
  = LF(psi(y)) continues that row's band. LF is one n-cycle through R, so the backward walk reaches J.
- At row y the band contributes the bigram (bot[y], top[y]), where bot = top o psi off J.
- Two intervals meet in at most one interval, so the distinct pairs are the overlay pieces, and
  d_2 = #overlay pieces = |{strip row boundaries} u {strip-image F boundaries} u {n}| \ {0}. This is the
  census's r2_E formula.

Therefore **every construction in M performs at least r2_E compositions: 1,831,217 x1**, or 1,843,064 over R2's
bucket-split atoms. The census proved this floor for single-cell Rauzy steps on Open's arena. The junction lemma
extends it to every order and every sharing pattern, including non-Rauzy DAGs, towers and simulations.

**Higher-order SLP bound.** The bound max_k d_k/(k-1), with d_k the distinct atom k-grams, is attained at k = 2 on
all 12 blocks. On the fresh 8, d_2..d_6 = 60,712 / 47,559 / 46,155 / 45,608 / 45,375. It adds nothing beyond d_2.

### Refinement for composition DAGs without free factors: private junctions

Three facts about final words:
- an I-gap atom occurs only at position 0;
- an R-block atom occurs only at the end;
- final words are pairwise distinct.

So no final word is a factor of another, and the composition that produces a final word W_B serves only band B.
Let B0 be the set of final words none of whose junctions is private (used by no other final word). A word in B0
has its root junction j shared with another final word, and that word's derivation must create j again. A shared
junction used as a root by s_j >= 1 words is therefore created at least max(2, s_j) times. This gives
**compositions >= d_2 + ceil(|B0|/2)**.

On the fresh 8 blocks, B0 = 2,545 of 28,616 final nodes and the bound is 61,986 = 1.021 d_2. The x1 estimate is
about 1,869,644, and Open/bound is about 1.43.

The refinement does not hold under free factor extraction: a junction can then be reused by extracting a factor.
The verdict therefore rests on d_2 alone.

### Subclass bounds: simulation constructions

Some constructions build each band word one atom per composition and share only identical walk prefixes. For
them, compositions >= the number of trie nodes:
- **Forward strip trie** (psi direction, keyed on the strip sequence). It equals row-order consecutive-LCP sharing
  exactly on 8/8 blocks, which is the class of the principal's P10 row-order prefix reuse. Fresh 8: **128,534 =
  1.437 x Open's steps**. x1 (P10 native): 4,186,735 own non-terminal steps = **1.569 x**; 4,961,365 own lookups =
  1.859 x.
- **Backward trie** = R2 tower floors: 9,249,406 x1 = **3.466 x**; fresh 8: 308,693 = 3.45 x.
- **No sharing** = P8: 11,244,755 x1 = **4.213 x**.

(clb.py's T_psi = 171,441 keyed the root on the R-block. That was over-restrictive, and simtrie.py supersedes it.)

Only general DAG sharing, as in Open's elimination, gets below the forward trie. The junction bound caps what
remains below Open at 31.4%.

### What the bound says about Open

On 12/12 blocks, **Open's steps = d_2 + duplicate junction creations, exactly**. Open's distinct junctions = d_2.
x1, 837,753 steps (31.4%) re-create a junction that another node already holds. On the fresh 8, the duplicates
split as eq 6,117 / bw 5,732 / tw 16,900, so 59% occur in top-wins steps. These are the only steps any construction
in M could remove. The census's best measured order removes 445,459 of them (2,223,511 steps), so the optimum in M
lies in [~1.87M, 2,223,511].

### Candidates that are not lower bounds for M (Open is the counterexample)

| candidate | fresh 8 | vs Open's 89,461 steps | status |
|---|---:|---:|---|
| image-cut crossings (R2 traces; equal to R2 records) | 284,654 | 3.18 x | algorithm-specific, not a bound |
| bands + byte-word suffix-trie nodes (R2's floor proposal) | 29,046 + 192,192 | 2.47 x | not a bound (needs words first) |
| byte-word prefix trie | 93,702 | 1.05 x | not a bound |
| overlay pieces cut by a cut trace ("cut-propagation classes") | 19,890 | 0.22 x | weaker than d_2 |
| d_2 (junction bound) | **60,712** | **0.679 x** | **valid for all of M** |

## Exactness

**Proof.** The lemma is formalised in Lean, in both the program form and the DAG form. The identification of
d_2 with the overlay pieces and with r2_E is elementary (above) and verified numerically. The private refinement
is elementary and not Lean-checked; the verdict does not use it.

**Identities checked** by `check.py`: 14 per fresh block and 12 per edge block, all PASS.
1. r2_E formula = d_2 over Open atoms = Open replay's distinct junctions.
2. Open steps = distinct junctions + duplicates, split eq/bw/tw.
3. The Open replay matches block-costs.tsv: m, strips, init/final nodes, steps, bw/tw/eq, diff {}.
4. The final-node count of the private pass = the replay's final nodes.
5. Bands from the LF trie and from the psi trie = block-costs bands.
6. Tower floors = R2 records.
7. P8 steps = R2 band_word_bytes - bands.
8. Crossings = R2 records.
9. d_2 over R2 atoms = R2 strip_span_sum + root_overlaps.
10. delta argmax = 2.
11. LB_priv <= Open steps.
12. Strip trie = row-order LCP, and strip trie <= old T_psi.

The cross-check against the R2 all-233 records also matches on all 8 fresh blocks.

**Blocks.** Fresh 8: 7, 57, 103, 160 (fit); 240, 277, 323, 405 (held-out). Edge 4: 270 (highest ratio), 153
(lowest), and 54 and 216 (primary row inside a thick run).

**Periodic blocks.** The argument uses "LF is one n-cycle through R". None of the 233 blocks is periodic. Under the
R1 periodicity contract, a periodic block T = u^k is reduced to its primitive root first; LF on the root is one
cycle and the bound applies to the root's bands verbatim.

**Primary row.** p is in R and forms a singleton R-block atom. A thick run containing p is split at p into two
strips. Both atoms are counted, and blocks 54 and 216 pass every identity.

**RLE1, CRC and necessary output bytes.** These are unchanged. The bound is a counting statement about the
Strips->Bands construction. It needs no runtime verification and changes neither the bands nor any downstream
byte, RLE1 seam or CRC.

**Scope and escapes (outside M, not bounded here):**
1. **Different atoms.** Changing R (the width <= 16 rule, LIMIT, the thin/thick rule) changes the bands themselves,
   so that is another hole. Coarser atoms are impossible: the strips are maximal translation intervals, R-blocks
   and I-gaps are maximal, and R2's bucket split is finer (+11,847).
2. **Non-interval information.** Emitting words without composing them, from decoded text, sa/isa oracles or
   Pass-1 side information, is outside M. This is P9.3's "pieces free from Pass 1" rule.
3. **Holes that skip bands** (ThinQ+Strips -> Output and the like) are not bounded here.
4. **Per-unit price.** M counts compositions. SIMD, batching or chain compression change the price per
   composition, not the count. R2's 6.04M "compressed events" are a coarser unit, and its compositions are its
   9,249,406 floors.

**Not proved.** That d_2 is attainable. The optimum lies in [~1.87M, 2.22M].

## Counts

Fresh 8 plus edge 4. Commands are under Replay; raw outputs are in `construction-lower-bound/`.

| block | split | strips | bands | d_2 = r2_E | LB_priv | Open steps | steps/d_2 | dup eq/bw/tw | strip-trie | tower floors | P8 steps | crossings |
|---|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|
| 7 | fit | 3452 | 3816 | 8548 | 8689 | 12403 | 1.451 | 1025/722/2108 | 19235 | 38776 | 47584 | 35324 |
| 57 | fit | 2005 | 3000 | 5650 | 5810 | 8783 | 1.555 | 580/625/1928 | 9455 | 45203 | 49102 | 43198 |
| 103 | fit | 3615 | 3540 | 8209 | 8310 | 11566 | 1.409 | 813/519/2025 | 17550 | 44119 | 50940 | 40504 |
| 160 | fit | 1520 | 2337 | 4241 | 4318 | 6254 | 1.475 | 319/411/1283 | 9321 | 19851 | 28560 | 18331 |
| 240 | held-out | 3653 | 3293 | 8156 | 8270 | 11383 | 1.396 | 815/586/1826 | 19514 | 38452 | 47340 | 34799 |
| 277 | held-out | 3956 | 5576 | 10909 | 11255 | 17182 | 1.575 | 1161/1507/3605 | 20849 | 40445 | 50399 | 36489 |
| 323 | held-out | 2954 | 3594 | 7406 | 7554 | 10673 | 1.441 | 716/638/1913 | 16160 | 41237 | 48384 | 38283 |
| 405 | held-out | 2884 | 3890 | 7593 | 7780 | 11217 | 1.477 | 688/724/2212 | 16450 | 40610 | 49705 | 37726 |
| 270 | edge | 568 | 1072 | 1703 | 1784 | 3557 | 2.089 | 85/514/1255 | - | 22759 | 31202 | 22191 |
| 153 | edge | 1566 | 2226 | 4100 | 4131 | 5459 | 1.331 | 227/223/909 | - | 11679 | 16576 | 10113 |
| 54 | edge | 4291 | 4338 | 10547 | 10717 | 16005 | 1.517 | 1503/1026/2929 | - | 46986 | 57506 | 42695 |
| 216 | edge | 3155 | 2733 | 6950 | 7055 | 9774 | 1.406 | 779/454/1591 | - | 34046 | 38237 | 30891 |

**Fresh-8 totals:**
- d_2 60,712; LB_priv 61,986; Open steps 89,461, so steps/d_2 = 1.4735 and steps/LB_priv = 1.443;
- duplicates 28,749;
- strip trie 128,534; tower floors 308,693; P8 372,014;
- bands 29,046; final nodes 28,616; init nodes 58,930; m 980,537; strips 24,039;
- junctions with a gap atom 32,010.

**All 233 blocks, x1** (`all233.txt`, from existing records without loading captures: R2 records give d_2 over R2
atoms, block-costs.tsv gives steps):
- d_2(R2) = 1,843,064 and census r2_E = 1,831,217, so 11,847 bucket-spanning I-gap splits;
- steps/d_2(R2): pooled 1.4481, min 1.3148 (block 153), p10 1.3866, median 1.4397, p90 1.5452, max 2.0314
  (block 270);
- **steps/r2_E pooled 1.4575**;
- tower pieces 3.660 x steps, floors 3.466 x, P8 4.213 x.

## Charged budget

**Hole:** Strips -> Bands, par_fused (prices.md s2). Replaced 47.84 ms x1 = arena 8.82 + elimination 29.35 +
seal 9.67; bar budget 39.79; bar 8.05.

**No 10 GB/s cap:** the hole cannot reach 10 GB/s even at zero cost, and 10 GB/s needs 69.74 ms net (prices.md s0).

**Operations charged.** A construction in M must:
- acquire the atoms: the strip table and the strip images in F order, plus the gap atoms;
- perform at least d_2 compositions;
- emit the bands and their words.

Exactness is by construction, and verification is the unchanged downstream CRC. x1 ms = count x ns / 1e6. Raw
output: `price.txt`.

| tier (prices) | atoms | compositions | bands + words | **total** | Open at same prices | lever (Open - bound) |
|---|---:|---:|---:|---:|---:|---:|
| stage, stale (s3: construct 11.69/strip, elimination 11.00/step incl. puts, seal 11.68/band) | 8.83 | d_2: 20.14 | 9.67 | **38.64** | 47.85 | **9.22 = 1.14 bars** |
| i9 floors 10T (s3, i9f: 7.79 / 5.33 / 5.92) | 5.88 | d_2: 9.76 | 4.90 | **20.54** | 25.01 | **4.47 = 0.55 bar** |
| B*-seal: radix strips [A-radix, CONDITIONAL] + elim_step_l2_v6 4.50 (s4, i9p:5019, excl. put) + seal floor 5.92 | 3.10 + 0.55 [A5] | 8.24 + 0.37 refs | 4.90 + 0.89 LONG [A-words, A6] | **18.04** | 21.98 | 3.94 = 0.49 bar |
| B*-lo: as above, but band records and inline words at word_copy_le16 0.52 (i9p:4975) [CONDITIONAL] | 3.64 | 8.61 | 1.45 | **13.71** | 17.65 | 3.94 = 0.49 bar |

**P9 realisation, applied to the composition term** (d_2 events):

| price per event | source | d_2 x price |
|---|---|---:|
| one MLP hop 1.33 ns | rand_hop_mlp_open_l2, i9p:4961 | 2.44 ms, **REJECTED**: P9 shows that one-hop allowances are not realised |
| P9.3 measured exact-AVX2 realisation, 3.5-6 x the hop | 4.66-7.98 ns | **8.52-14.61 ms** |
| scalar realisation, 5-15 x the hop | 6.65-19.95 ns | 12.18-36.53 ms |
| Open's own measured kernels | 4.50 (v6) to 5.33 (floor) ns | **8.24-9.76 ms**, the best realised per-event price |

**Best possible charged cost** (bound x realised per-event price):
- the composition term is **8.2-9.8 ms x1**;
- a complete construction in M costs **20.54 ms at realised i9 floors**;
- with radix atom acquisition (CONDITIONAL) it costs 18.04 ms;
- with record-copy band emission (CONDITIONAL, and in doubt: P10 measured per-band handling at about 25-40 ns VM
  for a band-for-band replacement) it costs 13.71 ms.

**Simulation subclass at equal per-event price.** P10's 4,961,365 own lookups x 4.50 = 22.33 ms, against Open's
steps x 4.50 = 12.01 ms. That is structurally +10.3 ms before any per-band work. It agrees with P10's VM STOP
(1.32-1.40 x Open) and the P8 STOP.

**Decision facts:**
- At like-for-like prices, the event-count lever in M is at most **9.22 ms (stage, 1.14 bars) / 4.47 ms (floors,
  0.55 bar) / 3.94 ms (B\*)**.
- It requires the bound to be attained with zero selection overhead. In the census, the best order removes 53% of
  the removable steps at 831 ns/step, and the online_flat order removes 52% at 159.6 ns/step, against
  production's 24.6 ns/step (census README:17-23).
- The census's reopen criterion of at most +4.9 ns/step overhead still applies to any order. This round shows that
  no non-Rauzy order can do better on count than the same 31.4% ceiling.
- Everything else in the hole is a per-unit price: Open at stage prices (47.84) against Open at its own floors
  (25.01) is a 22.8 ms engineering lever on Open's own arena, elimination and seal kernels. It is not a
  construction redesign.

## Verdict

**IMPOSSIBILITY (scoped).**

**Scope:** every algorithm that writes Open's sealed bands from strips by splitting, composing (translating),
comparing and emitting pieces of Open's IET, with words built from atoms by concatenation and free factor
extraction, in any order and with any sharing.

**Claim:** every such algorithm performs **>= 1,831,217 compositions x1**. Open performs **1.4575 x** that, and
for composition DAGs without factor extraction about **1.43 x** the refined bound.

**Consequences:**
- Open is within a small constant of every construction in M.
- Construction redesigns are bounded to removing Open's 31.4% duplicate junction creations. That is worth at most
  **4.47 ms x1 (0.55 bar) at i9 floors**, and at most 9.22 ms (1.14 bars) at the stale stage price with zero
  overhead, which no measured order approaches.
- Simulation, tower and prefix-reuse constructions are 1.57-4.21 x above Open in compositions and cannot win on
  structure.

**Not covered** (each is a different lever):
- per-unit kernel price on Open's own stages: 47.84 -> 25.01 at floors;
- atoms that change the bands (R, LIMIT);
- information from outside M (Pass-1 by-products, text);
- holes that skip bands.

The destination of 10 GB/s cannot come from this hole at all.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R4/construction-lower-bound
python3 clb.py 7 57 103 160 240 277 323 405 > fresh8.jsonl 2> fresh8.err   # ~8 s; content tries use oracle T only
python3 clb.py --no-content 270 153 54 216 > edge4.jsonl
python3 private.py 7 57 103 160 240 277 323 405 > private8.jsonl          # private junctions, cut classes, crossings
python3 private.py 270 153 54 216 > edge4-private.jsonl
python3 simtrie.py 7 57 103 160 240 277 323 405 > simtrie8.jsonl          # strip-keyed forward trie = row-order LCP
python3 all233.py > all233.txt                                            # records only, no captures
python3 check.py > checks.txt                                             # identities + table
python3 price.py > price.txt                                              # writes price.json
L=~/.elan/toolchains/leanprover--lean4---v4.37.1/bin/lean   # `lean` on PATH has no default toolchain here
$L JunctionBound.lean && $L JunctionProgram.lean                          # silent = checked
```

Inputs: captures via `tools/blocks.py`; `research/cost-map/results/block-costs.tsv`; R2
`rounds/R2/cut-orbit-bands/all233.?.jsonl`; census r2_E and orders (rauzy-census results README:17-23, 84-114);
prices (map/prices.md s0, s2, s3, s4); P9.3 and P10 (principal/notes.md).
