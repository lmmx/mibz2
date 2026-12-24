# R9 gap-tag-free-composition (R6 seed W7-2; decides U1's tag half)

State: COMPLETE (2026-12-24). Build-free: Python 3 + numpy on the captures. Raw outputs and scripts are in
`rounds/R9/gap-tag-free-composition/`. Analysis oracles (lf, psi, the oracle band cells) are used only for counting and
for exactness checks.

## Question

The construction lower bound (R4 CLB) says that with gap tags free, a construction needs at least d_SS ~0.91M x1
strip-strip compositions (0.87-0.94M). With gap tags charged as compositions it needs d_2 = 1,831,217. Open performs
2,668,970 elimination steps x1. The idea: compose only strip-strip (SS) junctions, and derive each I-gap / R-block tag
by a branchless restriction (a 2-3-compare search over sorted piece ends) instead of an elimination step. At floors
(5.327 ns per step) the frontier gives that lever T2 - T2a = 4.91 ms. Two questions: is there an exact construction
whose composition count is near d_SS, with selection overhead within the reopen line (<= +4.9 ns/step)? And what does
deriving the tags without composition actually buy?

## Mechanism or bound (exact)

### M0. Event taxonomy of Open's elimination (exact replay; equal to block-costs on 16/16)
Each Open step composes the junction (last[x], first[y]) of the two list tails. Classified by the atom kinds at that
junction:
- **SS**, both strip atoms: SS = puts exactly, and distinct SS junctions = d_SS.
- **ST**, bare I-gap atom on the bottom side: a pop, or a split that creates a boundary. Distinct = d_IS.
- **EN**, bare R-block atom on the top side: pop or split. Distinct = d_SR.
- **LIT**, both bare (a J∩R literal cell). LIT = d_IR exactly. A LIT junction is never composed twice.

So steps = SS + ST + EN + LIT and d_2 = d_SS + d_IS + d_SR + d_IR. Open's excess over d_2 is entirely SS duplicates
(SS - d_SS) plus ST/EN duplicates.

### M1. IH: implicit holes (strip pieces only, gap tags derived by position)
- **Arena.** The arena is Open's with the gap atoms removed. The top list holds the strip pieces in row order. The
  bottom list holds the same pieces in the F order of their images.
- **Order.** Open's own order: right-end induction with M descending, using pointer lists. There is no selection
  search.
- **Fold.** Each iteration computes `M2 = max(end(top tail domain), end(bottom tail image))`. If `M2 < M`, it emits
  the literal record `[M2, M)` (translation 0, empty word) and sets `M := M2`. This takes one compare/max and a
  branchless append. The record's position is its tag, because the I-gap (J run) and R-block containing `[M2, M)` are
  the ones containing its rows. Search depth is 0.
- **Events.** If both tails end at M, it is an SS composition (botWins / topWins / equal, as in Open). If only the
  top tail ends at M, the bottom side `[fy, M)` is an I-gap. The tail's domain part beyond fy is *started*: a pop if it
  is the whole piece, otherwise a split with a new piece. If only the bottom tail ends at M, the top side is an R-block
  and the image part is *terminated* (pop/split). A word that is both started and terminated is a final band word.
- **Seal.** Final words plus literal records are cut at F buckets, as in Open's seal.

Law (simulation): IH performs exactly Open's non-LIT events in Open's order. Each LIT event of Open is one fold
emission. Hence IH iterations = steps - LIT, SS(IH) = SS(Open) = puts, and the final cells are identical to Open's
final nodes. This was verified on 16/16 blocks: counts per class, the cell set (domain, width, translation, word
hash, length) equal to the oracle band cells, and the band count equal to block-costs.

### M2. IH-P: the W7-2 construction proper (compose only SS junctions; all tags static)
Before the loop, each strip is cut at the J-run boundaries strictly inside its domain (mode J) and at the preimages of
the R-block boundaries strictly inside its image (mode R). JR does both. Each piece is flagged started (domain ⊆ J) or
terminated (image ⊆ R) by restriction.

Tag derivation is a merge of the sorted strip ends with the sorted boundaries (1.72-1.77 merge elements per
boundary; galloping depth 1.56-1.59 compares per boundary). Alternatively, a fixed 2-compare branchless search per
strip resolves 97.1% of strips (JR), and a 3-compare search resolves 98.8%. The rest (up to 329 cuts in one strip)
need a data-dependent exit.

Literal cells come from the fold, exactly as in M1. In JR the loop then contains **only SS compositions** plus the
fold. Hybrids:
- W: whole source/sink strips pre-flagged, no cuts.
- Jw / Rw: cuts on one side, whole-piece flags on the other.

Every mode is exact on 16/16 (finals equal the oracle cells; lift merges 0). Static J/R cuts never split a final cell,
because a final lies inside one J run with its exit inside one R-block. They split only *intermediate* words.

### B1. Bound: the right-end (zero-selection) family cannot approach d_SS
- (a) Folding holes changes no SS event (M1), so SS >= puts = 1,647,746 x1 = 1.73 d_SS (1.77-1.82 d_SS on the
  samples).
- (b) Refining the pieces (any static tag cut) maps each coarse SS composition to at least one composition per refined
  part of its overlap (the R7 T2 refinement argument applied to SS events). So SS can only grow. Measured on 16/16:
  +8.1% (J), +13.7% (R), +21.1% (JR).
- (c) Every one of the 7 variants keeps >= 1.09 d_2 loop events x1. **No variant attains a single event below d_2**,
  let alone near d_SS.

**Tag-sharing law.** An ST/EN split is what lets Open compose a shared remainder once for several tags. Static tags
convert these splits into duplicate SS compositions. Removing all 18,702 sample ST/EN events (JR) costs +12,348 SS
compositions (+0.66 per removed event) and 18,091 static cuts. So in this family, gap tags are free only for the LIT
class.

### B2. Outside the right-end family (evidence, not a proof)
- **Offline grammar.** A grammar (SLP) built offline over the *true* band strip-words W (an analysis oracle: W is the
  output) with batched RePair needs 1.30 d_SS (1.33 d_SS on the replication set).
- **Lower bound.** The matching lower bound |W2| + d_SS - ν is 1.0003 d_SS, so it does not exclude d_SS. The
  1.00-1.30 d_SS gap is open.
- **Census online orders.** Online orders from the census reach SS 1,265,597-1,279,489 x1 (1.33-1.39 d_SS), with
  total steps 2,223,511-2,236,586 (> d_2), at 159.6-831 ns/step selection, which is 33-170x the reopen line.

No construction reaches near d_SS, online or offline. No right-end construction reaches below d_2 (B1). A general
impossibility for arbitrary orders is not proved.

## Exactness

- **Proof/law.** M1 is a step-for-step simulation of Open minus LIT events. M2 is Open's induction on a refined arena
  with the same hole fold. Both produce Open's final cells, and so the same band set after the bucket seal.
- **Checks.** Exact equality was checked on 16 blocks, against the oracle cells (lf/psi chains, analysis only) and
  against block-costs (steps, botWins/topWins/equal, final and initial nodes, puts, put_bytes, bands). There were no
  counterexamples. Open's replay costs_diff = {} on all 16.
- **Band order.** IH emits literal records in descending position, interleaved with final words. A positional merge
  into the seal stream is charged at CMP per band. If Open's seal is order-free it is 0, but it is charged anyway.
- **Primary row.** The primary row p is a singleton R-block (thick run split at p). It is handled by the same hole or
  piece logic; all 16 blocks contain it.
- **Periodic blocks.** R1 periodicity contract: self-close events (x = y, thick cycle) involve strip-word nodes only
  and are kept exactly as in Open. No sample block is periodic, so this path is untested here.
- **Multi-cycle crafted L (R7 contract).** IH/IH-P skip no part of the walk and use no cycle structure. They compute
  Open's band set for any column, and delivery (wiring + chase) is Open's, unchanged. So the R7 contract holds exactly
  as it does for Open, and no class-H certificate is owed.
- **RLE1 seams, CRC, malformed input.** Downstream is unchanged, and the bands are identical, so the output bytes are
  too. Malformed-input checks stay as in Open's arena build (n, p bounds, run sums).
- **Termination and workspace.** The loop terminates because M strictly decreases on every fold and event. IH
  workspace is at most Open's (no gap atoms). IH-P JR uses 1.20M pieces x1, below Open's 1.80M initial nodes.

## Counts

Blocks:
- **Fresh 8:** fit 30 85 141 202; held-out 225 274 333 415 (`ids8.txt`). None is in the R4/R7 CLB lists; 85 is in the
  census S12 sample only.
- **Replication 8:** fit 153 54 216 65 176; held-out 270 297 389 (`ids_edge8.txt`). Freshness was not checked;
  replication only.

Raw outputs: `gtf8.jsonl`, `presplit8.jsonl`, `words8.jsonl`, `tags8.jsonl`, `agg8.txt`, `price.txt`, and the
`*_edge8` twins.

Fresh 8 totals (replication set in brackets):

| quantity | sample | share / ratio | x1 |
|---|---:|---|---:|
| Open steps (= block-costs) | 93,145 [85,247] | 1 | 2,668,970 |
| SS (= puts) | 58,631 | 0.6295 [0.6180] | 1,647,746 |
| d_SS (= distinct SS) | 33,213 | SS/d_SS 1.765 [1.821] | ~0.95M [0.91M] |
| ST (pop / split) | 9,611 (5,535 / 4,076) | 0.1032 [0.1133] | 275k |
| EN (pop / split) | 9,091 (5,998 / 3,093) | 0.0976 [0.1096] | 260k |
| LIT (= d_IR, never repeated) | 15,812 | 0.1698 [0.1591] | 453k |
| d_2 | 64,482 | steps/d_2 1.4445 [1.4731] | 1,831,217 |

Loop events per construction (all exact). Static cuts, tags and selection work are per construction:

| mode | loop events / steps (min..max) | x1 | / d_2 | SS / d_SS | extra SS x1 | static cuts x1 | selection work |
|---|---|---:|---:|---:|---:|---:|---|
| Open | 1 | 2,668,970 | 1.458 | 1.765 | 0 | 0 | right-end lists |
| N = IH | 0.8302 (0.819..0.842) [0.8409] | 2,215,894 | 1.210 | 1.765 | 0 | 0 | + 1 cmp/iter |
| W | 0.7953 [0.7949] | 2,122,540 | 1.159 | 1.765 | 0 | flags | + merges |
| J | 0.7812 [0.7825] | 2,084,946 | 1.139 | 1.908 | +132,818 | 259,603 | + merge J |
| Jw | 0.7479 (0.725..0.781) [0.7438] | 1,996,004 | 1.090 | 1.908 | +132,818 | 259,603 | + merges J, R |
| R | 0.8252 [0.8247] | 2,202,369 | 1.203 | 2.007 | +225,841 | 238,486 | + merge R |
| Rw | 0.7819 [0.7751] | 2,086,780 | 1.140 | 2.007 | +225,841 | 238,486 | + merges |
| JR (SS only) | 0.7620 (0.741..0.800) [0.7503] | 2,033,827 | 1.111 | 2.137 | +347,024 | 498,089 | + merges J, R |

- **Tags x1.** 491,921 I-gaps and 526,860 R-blocks, i.e. 983,843 J-run and 1,053,720 R-block boundaries.
- **Search depth per tag.** IH: 0 (positional). IH-P:
  - galloping 1.59 (J) / 1.56 (R) compares per boundary;
  - merge 1.77 / 1.72 elements per boundary;
  - a fixed 2-compare search resolves 98.5% (J), 99.0% (R), 97.1% (JR) of strips, and a 3-compare search 98.8% (JR);
  - binary search over a block's strips would be depth 12.
- **Put bytes x1.** +0.53M (J), +1.86M (R), +2.35M (JR) over 32.9M.
- **Words** (`words.py`):
  - W2 7,573 distinct multi-strip band words, W1 2,241;
  - matching lower bound 1.0003 d_SS;
  - offline RePair 1.2975 d_SS [1.3317];
  - suffix trie 4.51 d_SS, prefix trie 8.87 d_SS;
  - 92.7% of Open's SS compositions produce distinct words, so SS duplicates are same-bigram/different-context, and
    merging identical words would save 7%.

## Charged budget

Prices (map/prices.md):

| price | value | row |
|---|---|---|
| step floor | 5.327 ns | s3 'elimination' 4.91/5.33; F1 26 cyc |
| elim_step_l2_v6 (excl. put) | 4.50 ns | s4, i9p:5012-5019 |
| elimination stage, pf | 11.00 ns/step = 29.35 ms | s3 |
| put_inline_le16 / put_byte | 5.55 / 0.095 ns | s4, i9p:5033-5047 |
| elim_construct, per strip | 7.79 floor / 11.54 kernel / 11.69 pf ns | s3/s4 |
| node build (/2.388 nodes per strip) | 3.26 / 4.83 / 4.90 ns | derived from the elim_construct row |
| cmp32_avx2 | 0.282 ns/element | s5 |
| branch_miss | 3.65 ns | s4, i9p:5146 |
| realised data-dependent control | 10-20 ns per unit; 15 used | P10.2/P11.1 |

Bar: 8.05 ms. Strips->Bands bar budget: 39.79 ms of 47.84 replaced (s2). Seal cancels, because the band count is
unchanged.

**Pricing columns.**
- **lo** (branchless) charges: the fold at 1 cmp/iteration; static tags at cmp per merge element; extra pieces at the
  node price; a literal-stream merge at cmp per band.
- **hi** adds one branch_miss per emitted cut and per literal emission.
- **realised** prices cuts at 15 ns.

Net vs Open, ms x1 (negative = saving):

| mode | F (floors, uniform 5.327) lo / hi | M (kernels) lo / hi | PF (stage) lo / hi / realised |
|---|---|---|---|
| N = IH | **-1.56** / +0.10 | -1.18 / +0.47 | **-2.04** / -0.39 / -0.39 |
| W | -1.08 / +0.58 | -0.63 / +1.03 | -1.67 / -0.01 |
| J | -0.90 / +1.70 | +0.73 / +3.33 | -0.37 / +2.23 / +5.18 |
| Jw | -0.89 / +1.71 | +0.81 / +3.41 | -0.45 / +2.15 / +5.09 |
| R | -0.17 / +2.36 | +1.85 / +4.37 | +0.97 / +3.50 |
| Rw | -0.32 / +2.20 | +1.78 / +4.31 | +0.69 / +3.22 |
| JR (W7-2 proper) | +0.11 / +3.59 | +3.27 / +6.74 | +2.09 / +5.56 / +11.22 |

Breakdowns (frame F):
- **N:** loop -2.41 (453k LIT events removed), fold +0.62, seal merge +0.23.
- **JR:** loop -3.16, fold +0.57, tags +1.00, pieces +1.47, seal +0.23.

The replication set gives N -1.40 F / -1.85 PF.

**Against the bar (stage prices).** The best result is IH at -2.04 ms pf (0.25 bar), i.e. Strips->Bands charged
45.80 ms against the 39.79 ms budget. The seed's own construction (JR) loses: +2.09 ms pf, charged 49.93 ms.

**Against the frontier at floors.**
- The seed's value T2 - T2a (d_2 -> d_SS, 4.91 ms; 4.69 ms at the sample's d_SS) is attained at **0**: no variant goes
  below d_2.
- Count-only progress toward T2a is 54% (IH, 2.41 ms) to 80% (Jw, 3.58 ms) of T1 -> T2a (4.46 ms).
- After tag costs, at most 1.56 ms remains (IH).

**Conditional allowances (labelled, not in NET).**
- **C1, gap atoms never built.** IH/W do not materialise 1.05M gap nodes x1.
  - A node-linear reading of elim_construct would credit 3.42 ms F / 5.13 ms pf. That is unsupported, and the VM
    bulk-op ratio rejects it: gap scans are 2.38 + 3.62 of a 30.6 ns/strip classic arena (reject-only VM evidence),
    which caps C1 near 1.15 ms F / 1.73 ms pf.
  - At the VM cap, IH reaches -2.7 ms F / -3.8 ms pf (0.47 bar).
- **C2, bar-crossing condition at stage prices for IH.**
  - Pricing LIT steps at the full 11.00 ns stage step (generous: a LIT step has no put) requires a C1 >= 3.92 ms (44% of
    the 8.82 ms arena stage).
  - At the decomposed control share (6.40 ns), it requires C1 >= 6.01 ms (68%).
  - Both exceed the VM-indicated ~20% share, so the bar is not reached on supported readings.

**Realisation evidence (P9/P10/P11.1).**
- No interval-walk events are introduced. The loop is Open's pointer-list loop, so Open's realised step prices (frame
  PF) apply.
- Data-dependent control appears only in the IH-P cut tails and in a branchy fold. The hi/realised columns charge it,
  and it erases IH-P entirely.

## Verdict

**STOP** (scope: seed W7-2, i.e. composing only strip-strip junctions with tags derived by restriction, as a
structural count lever, at the bar and at the frontier's T2 - T2a value).
- The pure construction (JR) is exact but forces SS = 2.14 d_SS (+21% over Open's puts). It nets +0.1 to +2.1 ms
  (lo) and up to +11 ms realised.
- No exact construction found reaches below d_2 or near d_SS within the reopen line. Offline grammar compression
  over the true W reaches 1.30 d_SS; census online orders reach 1.33-1.39 d_SS at 33-170x the reopen line.
- Scoped IMPOSSIBILITY (B1) for the right-end zero-selection family: SS >= puts and loop events >= 1.09 d_2 (measured
  minimum), because tag refinement only adds compositions.

**U1 tag half, decided.** Gap tags are free only for the LIT class (17% of steps, exact, depth-0 positional tags).
ST/EN tags are not free: each ST/EN split is a sharing device, and removing it costs 0.66 SS plus about one static cut.

**Residue (typed-hole handoff, Open-internal).** The IH literal fold is a change inside Open's own elimination: same
order, same SS events, same bands. It is worth 1.2-2.0 ms x1 (0.15-0.25 bar) on supported prices, about 0 if the fold
is branchy, and up to 3.8 ms only with C1 at the VM cap. Hand it to the Strips->Bands (arena + elimination) owners as
an Open-kernel micro-lever, with C1 to be measured on the i9. It is not a structural route.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R9/gap-tag-free-composition
python3 -B gtf.py $(cat ids8.txt) > gtf8.jsonl            # 1 s: Open replay taxonomy + IH exactness (vs oracle, block-costs)
python3 -B presplit.py $(cat ids8.txt) > presplit8.jsonl  # 3 s: modes N W J Jw R Rw JR, exact checks
python3 -B words.py $(cat ids8.txt) > words8.jsonl        # 8 s: band-word structure, matching LB, RePair UB, tries
python3 -B tags.py $(cat ids8.txt) > tags8.jsonl          # tag search depth / cuts per strip
python3 -B agg.py > agg8.txt                              # tables A-C (asserts SS=puts, LIT=d_IR, IH=steps-LIT, bands)
python3 -B price.py > price.txt                           # charged budget, frames F/M/PF, C1/C2
# replication set
python3 -B gtf.py $(cat ids_edge8.txt) > gtf_edge8.jsonl; python3 -B presplit.py $(cat ids_edge8.txt) > presplit_edge8.jsonl
python3 -B words.py $(cat ids_edge8.txt) > words_edge8.jsonl; python3 -B tags.py $(cat ids_edge8.txt) > tags_edge8.jsonl
python3 -B agg.py gtf_edge8.jsonl presplit_edge8.jsonl words_edge8.jsonl > agg_edge8.txt
python3 -B price.py gtf_edge8.jsonl presplit_edge8.jsonl tags_edge8.jsonl > price_edge8.txt
```

`price_v1.py` / `price_v1.txt` are a superseded first pass. They double-charged the literal stream and put C1 into
the net. They are kept for the record.
