# R6 mtf-window: MTF ranks as free local side information (what Pass 1 can decide in a small MTF-record window)

Status: FINAL (2026-12-24). Verdict **STOP**, with a scoped **IMPOSSIBILITY** for the bounded-window class.
Inventor: R6 mtf-window. Build-free (Python + numpy on captures; no builds, no harness edits).

## Question

The source is RANKING-2 seed W3-5. At Pass-1 time the decoder holds, for each MTF run record, the byte and the
width (cut at 127). The MTF index (rank) and the running MTF list exist inside the front end, and the global byte
counts are known. MTF ranks are a deterministic function of the L prefix, so the question is one of **locality**.
Which downstream decisions that Open now makes in the arena, elimination, seal and wiring are functions of an O(1)
window of records plus O(1) per-byte state? Those are the decisions Pass 1 could emit for about O(1) uops per record.

The decisions measured are:
- strip F-bucket position;
- thin-queue order;
- band starts;
- identifier/literal-streak membership;
- C-thin selection.

The round STOPs if no decision has a bounded window, or if the removable work is below the 8.05 ms bar.

## What the decoder has at Pass-1 time (master 9792490c, read-only; every line re-checked)

- **Records.** `Runs.runs: Vec<u16>`, each `byte << 8 | length`, cut at `CAP = 127` (src/runs.rs:30, :145-147).
  - A length <= 127 leaves one spare bit, so the record has no room for an MTF rank.
  - Records are written by the scalar front `front_scalar_with_syms` (src/runs.rs:384-466) and by the AVX2 front's
    `long!` / `emit!` macros (src/runs.rs:766, :790).
- **Global byte counts are known before Pass 1.**
  - `Runs.counts: [u32; 256]` (src/runs.rs:152) is accumulated by the front: scalar `counts[c] += run` and `+= 1`
    (src/runs.rs:436, :456); AVX2 `cnt` (src/runs.rs:761) and `f.counts = cnt` (src/runs.rs:908).
  - So the bucket starts C[c] exist before the first record is read (`starts(counts)`, src/open.rs:567).
- **The MTF index is not in the record.** It exists only transiently in the front.
  - Scalar: RUNA/RUNB symbols (`s <= 1`, src/runs.rs:421) extend the open zero-run, and a run closes at `run != 0`
    (src/runs.rs:429). Then `nn = (s-1).min(255)` moves `list[nn]` to the front (src/runs.rs:446-449).
  - AVX2: the symbol is read at src/runs.rs:858, and deep ranks go through `second()` (src/runs.rs:874).
  - The 256-byte MTF list is front-local state.
  - Pass 1 decodes only `w = rec & 0xFF` and `a = rec >> 8` (src/open.rs:472-473 scalar, :538-539 AVX2).
- **n, p, CRC** come from the block header and the front. `records_injective` (src/open.rs:446) and
  `seq_is_injective` (src/runs.rs:947) certify that adjacent records change byte.
- **Pass 1's state** (`StripState` src/open.rs:346; `push_strip` :370; `take_thick` :398; `process_chunk_slot8`
  :457 and its AVX2 twin :516) holds:
  - the running retained count (the D-rank) and the L position;
  - per-byte thin-queue slot cursors;
  - per-byte `thick` and `thick_rows`;
  - strip records with `to_field = thin_a` (retained-ranks, :378) or `thin_a + thick_rows[a]` (:380);
  - the primary split (from :421) and the mark (`st.mark = m`, :428).

## Mechanism or bound (exact)

**Model M_W.**
- A decision about record k is *W-local* if a fixed function of three inputs decides it at time k + W:
  - the records k-W..k+W (byte, width, MTF rank);
  - any state an online reader accumulates from records 0..k+W;
  - the header fields n, p, the in-use map and the byte counts.
- "Any state" is deliberately unrestricted, so the impossibility below holds for every machine, not just for
  small tables.
- The stored block CRC is excluded. A rule that recovers future content from a 32-bit output hash is not a
  Pass-1 rule.

**Law A (ranks are redundant).** For a maximal run k of byte c, the MTF rank is the number of distinct bytes among
the runs strictly between the previous run of c and k. At a first occurrence it is the number of distinct bytes seen
so far plus the not-yet-seen in-use bytes below c.
- Proof: the move-to-front invariant keeps the list ordered by last access, then by initial order.
- Checked on 159,359 runs with 0 mismatches.
- So ranks are a function of the per-byte last-occurrence vector, which is 256 words of O(1) per-record state.
  "MTF ranks as side information" adds computation to model M_W, not information.

**Decision table.**

| decision | window | why | where it is computed now |
|---|---|---|---|
| strip F-bucket position f_s - C[c] | **W = 0** | f_s = C[c] + occ_c(s), a per-byte counter. Checked f_s == LF(s) on every run of 8 blocks | Pass 1 already (`push_strip` `to_field`, src/open.rs:370-388) |
| thin-queue order (I-rank, queue slot) | **W = 0** | per-byte counter in L order. Checked == oracle I-rank on 8 blocks | Pass 1 already (per-byte slot cursors) |
| R membership, D-rank, mark, record cuts at 127 | W = 0 | per-run width, running count | Pass 1 already |
| identifier class rA_id = R and A_id[F] | W = 0 | a function of the F bucket only: 80 class changes in D order on 8 blocks, all at bucket boundaries | free; R2 identifier-core STOPped on the literal price, not on classification |
| band start at an F-bucket boundary | W = 0 | forced cut: 653 of 20,005 maximal-band breaks; 11,756 x1 sealed cuts (bands - final nodes) | seal |
| literal(x) = psi(x) in R, hence literal-streak and identifier-streak membership | **none bounded** | the content lies at L-row psi(x): median 10,241-12,831 runs away (of 48-60K runs per block); 53.15% lies in the future | arena/elimination |
| band starts (maximal and Open-sealed), other than bucket cuts | **none bounded** | 0 of 28,443 sealed bands and 0 of 20,013 maximal bands are determined within 16 runs | elimination/seal |
| strip-image piece (PIDX: the run holding f_s) | **none bounded** | median 8,319-12,855 runs away; 54.06% in the future | arena |
| C-thin selection (R1/R4) | **none bounded** | 0 of 1,037 selected chains stay within 1,024 runs | n/a (R4 STOP) |

**Theorem (no bounded window; constructive).** For each of literal(x), the Open-sealed band start at D(x), the
maximal-band break at D(x), PIDX, and the C-thin chain length l, and for each tested W (1 to 8,192 runs), there are
two valid blocks L1 and L2 such that:
- they share n, p, byte counts and in-use map;
- they have the same records and MTF ranks through run k + W;
- the decision differs between them.

Hence no machine in M_W decides the decision correctly on both.

*Proof.*
- **Swap law.** Exchanging two adjacent distinct bytes of L changes LF in exactly the two swapped entries, which
  trade values. No other occurrence count moves, so LF' = LF o (i i+1). This is asserted on every instance.
- **Repair.** One swap splits the single LF cycle. A second swap at j, j+1 lying in different cycles merges them
  back.
- **Validity.** A column whose standard permutation is one cycle is the BWT of a primitive word, and the same p
  selects its rotation.
- **Construction.** Take a target that is the head of a maximal run of width exactly 17, lying more than W + 2 runs
  after the decision's own run. Swap 1 moves that run's tail past the next byte, so the run becomes width 16 (thin).
  Swap 2 is the cycle repair, placed after the window. The decision then flips:
  - LIT: psi(x) = target, so literal(x) goes False -> True. The pair (x-1, x) goes from mixed (always a break) to
    both literal, row-adjacent and in one bucket (never a break), so the maximal-band break and the replayed Open
    sealed band start flip.
  - PIDX: f_s = target, and the piece holding f_s changes from a strip to an R-block.
  - CTHIN: G_1 = LF(G_0) ends at the target run's tail, and G_1 leaves its run, so l >= 2 becomes l = 1.
- Both columns agree on every position up to and including the window's end, and therefore on every record, rank
  and state there.
- **Instances.** 33 of 33 constructed instances are valid and flipped: blocks 225 (held-out) at W = 1, 16, 256,
  4096; 89 (fit) at W = 1, 64, 1024, 8192; 393 (held-out) at W = 2, 32, 512.
- The construction applies whenever a width-17 run head lies beyond the window, which is the typical case: the
  deciding content sits about 20% of a block away at the median. QED.

**Where the information actually is.** literal(x) is fixed when Pass 1 reaches L-row psi(x), not x.
- At that moment Pass 1 already emits it, in F coordinates, as the thin-queue slot or strip image of psi(x)'s run.
  That is Open's existing Pass-1 output.
- Joining the D-side tiling (rows x) with the F-side tiling (images) is the arena and elimination work itself.
  - R3 pass1-without-arena: arena work movable into Pass 1 = 0; one-sweep F-piece emission +0.73 ms.
  - R4 construction-lower-bound: model M needs >= 1,831,217 compositions.
- A window adds nothing to that join.

## Exactness

- **W = 0 decisions** are exact counting laws and coincide with Open's Pass-1 outputs. They were checked on all 8
  blocks:
  - f_s == LF(s) on every run;
  - I-rank by per-byte counters == oracle;
  - LF(R) lies in F order;
  - replayed bands == oracle Psi_R;
  - return length 1 <=> literal;
  - the replay matches block-costs.tsv on m, steps, bands, final nodes and records.
- **Primary row.** R contains p, and a thick run holding p is split at p (src/open.rs:421-428). The W = 0 laws are
  per-row occurrence counts, so p changes nothing. In the fooling pairs p is fixed and never touched by a swap.
- **Periodic blocks (R1 contract).** The W = 0 laws are occurrence counts and hold for any LF, including k cycles.
  The impossibility needs only the primitive instances constructed here, since a rule must be right on every
  valid block. Nothing in this round changes cycle handling.
- **RLE1 seams.** RLE1 runs after inversion and is untouched by the decisions. Every fooling partner was inverted
  (convention checked: T(L1, p) == captured T on all 3 blocks) and passes mibz2's RLE1 parse (src/rle.rs:28-46: any
  count byte is accepted; only a final four-byte run with no count byte is rejected, as `RunUnfinished`). The
  partners are therefore complete valid inputs.
- **CRC.** Verified at settle and untouched. It is excluded from M_W as stated. Huffman tables and selectors can be
  chosen identical for both prefixes, since the same symbol alphabet is used.
- **Band-structure laws** (exact on 8 blocks):
  - D-consecutive pairs in one bucket, both literal and row-adjacent: 628,704 pairs, 0 breaks.
  - Mixed literal/non-literal pairs: 5,698 of 5,698 are breaks.
  - Pairs that are both literal but not row-adjacent: 4,957 breaks among 12,900. These come from intermediate
    non-R rows, which are non-local.
  - So band starts reduce to literal decisions plus non-local content.
- **No window table is an exact rule** (held-out, below). Pure-key rules (keys unanimous on the fit blocks) still
  make 3,222 / 2,929 / 2,969 held-out errors at W = 0 (litu / head_start / any_start), and 11-16 errors at W = 3
  while deciding only 0.24% of runs.

## Counts

Blocks are fit 12 30 89 130 and held-out 225 287 344 393 (B.split()), chosen fresh. Raw outputs are in
rounds/R6/mtf-window/.

Totals: n 7,199,936; runs 430,740; records 471,878; m 796,787; literal rows 645,064; thick runs 27,872; Open steps
93,545; sealed bands 28,443; final nodes 28,062; maximal bands 20,013 (agg8.txt).

**Share of decisions whose deciding content lies within W maximal runs** (|run index difference| <= W; agg8.txt):

| decision (population) | W=1 | 4 | 16 | 64 | 256 | 1024 | 4096 | 16384 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| LIT literal(x) [rows of R] | 0.0041% | 0.028% | 0.138% | 0.564% | 2.10% | 7.95% | 24.8% | 62.5% |
| LIT, identifier-class rows | 0.0036% | 0.029% | 0.130% | 0.486% | 1.70% | 6.79% | 22.9% | 63.2% |
| PIDX [strips] | 0.032% | 0.079% | 0.291% | 0.879% | 3.12% | 11.9% | 36.1% | 60.4% |
| whole return path [rows of R] | 0.0041% | 0.028% | 0.129% | 0.530% | 1.97% | 7.49% | 22.0% | 53.2% |
| return path, non-literal rows | 0 | 0 | 0 | 0 | 0.073% | 0.65% | 4.12% | 10.2% |
| Open sealed bands [bands] | 0 | 0 | 0 | 0.049% | 0.995% | 6.66% | 22.2% | 42.5% |
| Open sealed: rows in local bands | 0 | 0 | 0 | 0.016% | 0.500% | 4.88% | 17.3% | 44.0% |
| Open steps of all-local nodes | 0 | 0 | 0 | 0.015% | 0.308% | 2.11% | 7.40% | 14.6% |
| maximal bands [bands] | 0 | 0 | 0 | 0.005% | 0.435% | 4.20% | 16.2% | 33.0% |
| C-thin selected chains, lf 2.85 (cthin8.txt) | 0 | 0 | 0 | 0 | 0 | 0 | 0.675% | 5.01% |

Further distance measures:
- Median run distance per block:
  - LIT: 10,241-12,831;
  - PIDX: 8,319-12,855;
  - whole path: 13,123-17,993;
  - against 47,958-60,042 runs per block.
- Same-byte offset: psi(x)'s run is within +-1 runs of byte F[x] for 3.1% of rows, within +-16 for 7.3%, and at a
  median of 314-459 runs of that byte.
- Future share: LIT 53.15%, PIDX 54.06%.
- Open's step classes: both words empty 15,984 (17.1%); one word empty 18,920 (20.2%).

**MTF-window tables, fit -> held-out** (window8.txt).
- The key is (byte, min(width, 17), min(rank, 64)) for runs k-W..k+W, plus an optional per-byte state: the previous
  same-byte run's width class, distance and rank.
- The population is thin runs: N = 402,868, of which 199,979 are fit and 202,889 are held-out.
- Labels are litu (all rows literal), head_start (the run head starts a maximal band) and any_start.
- "Bayes" is the in-sample least error of any function of the key, a lower bound for every window rule on this
  sample.

| W | state | decision | base rate | Bayes (in-sample) | unique keys | held coverage | held error | pure rule decides / held errors |
|---|---|---|---:|---:|---:|---:|---:|---|
| 0 | no | litu | 0.8545 | 0.1148 | 1.7% | 96.3% | 0.1285 | 15.4% / 3,222 |
| 0 | no | head_start | 0.0452 | 0.0407 | 1.7% | 96.3% | 0.0540 | 16.8% / 2,929 |
| 0 | yes | litu | 0.8545 | 0.0589 | 40.7% | 49.9% | 0.1336 | 31.7% / 5,593 |
| 0 | yes | head_start | 0.0452 | 0.0139 | 40.7% | 49.9% | 0.0507 | 41.9% / 2,073 |
| 1 | no | litu | 0.8545 | 0.0042 | 94.8% | 3.4% | 0.1327 | 3.0% / 871 |
| 1 | yes | head_start | 0.0452 | 0.0006 | 97.8% | 1.4% | 0.0452 | 1.3% / 105 |
| 3 | no | litu | 0.8545 | 0.0001 | 99.5% | 0.24% | 0.1447 | 0.22% / 11 |
| 3 | no | any_start | 0.0481 | 0.0001 | 99.5% | 0.24% | 0.0489 | 0.24% / 16 |

- From W >= 1, the near-zero in-sample Bayes error is memorisation: 95-99.5% of keys are unique.
- Held-out error returns to the base rate: 0.145 for litu (always predicting "literal") and 0.045 for head_start.
- No window rule generalises, and no exact rule exists.

**C-thin** (cthin8.txt; R4's exact greedy replay imported read-only):
- 107,552 thin groups; selected 1,037 at lf 2.85 (0.96%) and 1,304 at lf 1.43.
- Selected chains have mean l of 71.7. None stays within 1,024 runs.
- The best held-out MTF-window rule (W = 0) reaches precision 3.2% at recall 0.5%.
- Best single features: rank >= 16 gives precision 1.40% (recall 22.8%); width >= 12, not an MTF feature, gives
  2.85%. This agrees with R4's "<= 2.7% vs a 1-2% base rate".

**Fooling pairs** (fool_225.txt, fool_089.txt, fool_393.txt; distance from the decision's run to the target, in
runs; every pair valid and flipped):

| block | W | LIT | PIDX | CTHIN | sealed start flipped |
|---|---:|---:|---:|---:|---|
| 225 (held) | 1 / 16 / 256 / 4096 | 675 / 14,725 / 1,235 / 11,698 | 1,447 / 672 / 819 / 45,609 | 1,573 / 15,834 / 17,643 / 12,392 | yes x4 |
| 89 (fit) | 1 / 64 / 1024 / 8192 | 82 / 31,730 / 5,558 / 31,730 | 53,472 / 24,182 / 56,459 / 42,051 | 985 / 55,650 / 55,650 / 17,144 | yes x4 |
| 393 (held) | 2 / 32 / 512 | 2,087 / 202 / 12,771 | 8,395 / 30,901 / 8,395 | 8,986 / 19,336 / 12,697 | yes x3 |

## Charged budget

Prices come from map/prices.md (section and row cited) and principal P10. x1 ms = count_x1 x ns / 1e6, with counts
from prices.md section 1 (price.txt).

**Pass-1 increment.**
- Carrying the rank needs +1 B per record (one spare bit only): 1 B write in the front plus 1 B read in Pass 1. At
  0.006 (seq_read_l1l2_byte 10T, i9p:4874) .. 0.062 (seq_write_dram_byte 10T wall, i9p:4889) ns/B x 16,320,934
  records, that is **0.20 .. 2.02 ms**.
- Recomputing the rank in Pass 1 instead costs 46.35 ms (mtf_ssse3 2.84 ns/sym, prices.md section 5).
- Any table-driven window rule costs at least one lookup per record: 16.71 ms at dependent L1 1.024 (i9p:4905),
  10.94 ms at MLP L1 0.67 (i9p:4954). Each alone is above the bar.
- The rank decides nothing beyond W = 0 (Law A plus the theorem), so the increment buys no downstream removal.
- The W = 0 decisions cost 0 extra, since Pass 1 already computes them.

**Removable work.**
- **W = 0:** 0 ms, except that the 11,756 x1 bucket-boundary band cuts could be pre-marked. That is at most 0.137 ms
  at the seal price (11.68 ns/band) and at most 0.235 ms at P10.2's 20 ns of control per band start.
- **Bounded windows, free evaluation (CA-W):** removal <= sum over stages of price x locality share:
  - arena 8.82 ms x PIDX share;
  - elimination 29.35 ms x all-local step share;
  - seal 9.67 ms x local band share;
  - wiring 8.99 ms x local row share;
  - literal lever 15.27 ms (R1 literal-streaks' best priced gross saving at full literal knowledge) x LIT share;
  - C-thin 6.06 ms (R4 forest-DP oracle) x selected share;
  - plus the bucket cuts.

| W (runs) | 1 | 16 | 64 | 256 | 1024 | 4096 | 16384 |
|---|---:|---:|---:|---:|---:|---:|---:|
| removable upper bound (ms x1) | 0.24 | 0.28 | **0.41** | 1.06 | **4.20** | 13.13 | 27.76 |
| vs bar 8.05 | below | below | below | below | below | above | above |

**Conditional allowances (labelled).**
- **CA-W (free window evaluation; unrealisable; generous).** Evaluating a decision whose content lies W runs away
  needs a W-run buffer and the psi/LF interval walk inside it.
  - For W <= 1024 the bound is still under the bar even at zero cost.
  - At W >= 4096 runs (>= 7-8.5% of a block) the "window" is no longer a Pass-1 window. Its evaluation is the
    forward band family itself.
  - Under P9/P10 realisation that family is measured at 1.32-1.40x Open's replaced stages all-in (P10), and at
    >= ~1.1-1.3x without its two remaining levers. With both levers it reaches about 1 bar at most (P10.4: "capped at
    about 1 bar", near break-even). Its literal-band fast path saves only about 1.5 ms x1 (VM).
  - The literal lever at full knowledge already STOPped: R1 literal-streaks nets +4.91 ms best. Clearing the bar
    needs a LIT share of >= 52.7% even at zero cost, reached only at W = 16,384, about 30% of a block.
  - So at any W the realised band saving is at most the whole family's ~1 bar, and a windowed subset of the family
    can only remove less. The literal-band part is ~1.5 ms.
  - No allowance here prices an interval-walk event at an MLP hop or a band record at a store.
- **CA-floor (not used).** Pass 1 sits at stale 2.046 ns/record against a 1.065 floor (10T, prices.md section 3).
  That gives 16.01 ms of unrealised room. It is irrelevant here because the downstream work Pass 1 could absorb is
  empty.
- **CA-cuts.** Removing the bucket-cut control at 20 ns per band start (P10.2 upper end) is an upper bound. The
  seal still writes those band records.

**10 GB/s frame.** Runs->Output needs 69.74 ms net CPU saving (prices.md section 0; cap 119.16 ms = 7.87 ns/run).
The window class offers <= 0.41 ms at W <= 64 and <= 4.20 ms at W <= 1024 before paying for the rank: about
0.6% and 6% of the need.

## Verdict

**STOP** (cost bound), with a scoped **IMPOSSIBILITY** for the bounded-window class.

Scope:
1. Model M_W: any online Pass-1 machine with lookahead W and unrestricted state over records, ranks and header
   fields except the stored CRC.
2. Decisions: literal / literal-streak / identifier-streak membership, band starts (maximal and Open-sealed)
   except bucket cuts, PIDX, and C-thin chain length / selection.
3. Proven not W-decidable by valid fooling pairs at every W tested from 1 to 8,192 runs on held-out and fit blocks.

The decisions that do have a bounded window are W = 0 (strip F-bucket position, thin-queue order, R/D-rank/mark,
rA_id class, bucket cuts). They are exactly what Open's Pass 1 already computes. Removable work is 0 (<= 0.24 ms for
bucket cuts), under the 8.05 ms bar, and carrying ranks costs 0.20-2.02 ms for no gain.

**Changed premise relative to prior STOPs.** This round is not a repeat of:
- section-slice ("an MTF-readable slice decides 6.27% of L_D boundaries");
- R4 lyndon-thin-predictor (Pass-1 features carry no signal);
- R3 pass1-without-arena (arena work in Pass 1 = 0).

Those measured specific features or structures. This round asks the locality question for every listed
decision. It answers with a rank-redundancy law (A) and a state-independent impossibility (the theorem), which
closes seed W3-5.

**Transferable results.**
1. MTF rank = |distinct bytes since the previous same-byte run|. Ranks carry no information beyond 256 words of
   per-byte state, so no MTF-signature route gains information from ranks themselves.
2. The swap-and-repair construction gives valid primitive fooling pairs for any decision whose content lies at
   psi/LF images. It is reusable to kill any "decide it early" proposal.
3. D-consecutive, both-literal, row-adjacent pairs in one bucket never break a band; mixed pairs always do. Band
   starts reduce exactly to literal flags plus non-R intermediate rows.
4. Deciding content sits a median of about 20% of a block away, and 53% of it in the future. Any early-emission
   idea needs a deferred F-side write (the arrival-law family already priced in R1/R3), not a window.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R6/mtf-window
python3 mw_counts.py . 12 30 89 130 225 287 344 393 > counts8.jsonl 2> counts8.err   # ~2 s; writes runs_NNN.npz
python3 mw_agg.py counts8.jsonl > agg8.txt
python3 mw_window.py . 12 30 89 130 -- 225 287 344 393 > window8.txt                 # ~5 s
PYTHONDONTWRITEBYTECODE=1 python3 mw_cthin.py . 12 30 89 130 -- 225 287 344 393 > cthin8.txt 2> cthin8.err  # ~3 s; imports R4 core read-only
python3 mw_fool.py 225 1 16 256 4096 > fool_225.txt                                   # ~11 s each
python3 mw_fool.py 89 1 64 1024 8192 > fool_089.txt
python3 mw_fool.py 393 2 32 512 > fool_393.txt
python3 mw_price.py > price.txt
```
