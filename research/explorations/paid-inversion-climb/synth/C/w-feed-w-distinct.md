# feed-w-distinct: mechanisms that pay on the held-out regime (distinct blocks)

Climb instance w, task feed-w-distinct (principal feed: "Mechanisms that pay on the held-out regime (distinct
blocks) | Cell distinct, run early"). Root: any (held-out). Prior: free. Pins: decoder 10ffe9de12b6, #3940 head
3e28f5db, captures per captures/MANIFEST.json. BUILD-FREE (Python 3 + numpy on the shared captures and recorded
tables only). Units: x1 CPU ms over the 233 Open blocks unless marked "x1-eq" (the same bytes, 209.7 MB, of
held-out data).

Status: COMPLETE. Two candidates: K1 STOP (the bound on held-out-specific mechanisms, with the list of x1 classes
that lose), K2 marginal recombination (closes #3940's held-out leg; x1 saving ~0, kept for composition). One
finding the map's conclusion missed: #3940 realises 0.33 of its class-law transfer on distinct blocks (section 1.4).

`synth/RANK.md`, `synth/RANK-w.md` and `synth/pool-w.jsonl` did not exist when read; the climb candidates checked for
duplication were those in `INV1/*.md` and `synth/C/*.md` (instance w siblings algebra, composition, format;
instance b seeds, including E1 `evict-output-paced-clflushopt`).

## 0. Inputs read and the regime facts used

- Regime (task, census `map/census-data/results/distinct.txt`): m/n 0.2247 (x1 0.1267), 4.45 B a visit (7.89),
  LONG 61% of bytes, literal visits 76.6% of m (81.6%), 12-lane line reuse at 256 KiB 0.447 (0.672).
- c00 VM stage table, 1 worker, output kept (`research/composition-probes/unit-price-drift/results/
  stage-prices-and-arms.txt`): total 2.4278 against 1.8165 ns/B (1.337x); per-unit prices on distinct 0.62-0.93
  of x1 (pass1 0.665 per record, emit 0.622 per visit, chase 0.851, huff 0.926), within_cap 7.7x per record.
- i9 fresh first call, 10 workers: distinct-1200 232.2 ms for 853,199,974 B; x4 136.5 ms for 838,790,648 B, so the
  distinct call is **1.672x** x4 per byte (the VM says 1.337x; the 2 MiB VM L2 hides the i9's L2 misses).
- distinct-1200 census (`research/composition-probes/shared-cache-residual/results/census.txt`): 927 Open-shaped
  big blocks (97.78% of bytes, 1,413.0 plan ms), 21 big blocks on the fallback walk (2.22% of bytes, 112.8 plan ms
  = 7.4%, 5.37 ms a block against 1.52), 249 tiny literal blocks. Wikidata x1/x4: 233 Open, 0 on the fallback.
- i9 cache model, first 48 blocks (`shared-cache-residual/results/cache-model.txt`, a model): 256 KiB L2 read misses
  a full block, chase 28,000 (x1) against 123,000 (distinct); fallback walk 799,000 on refused blocks.
- Live hold: #3940 `program-retained-ranks` at 3e28f5db (front-ranks): the front queues ranks and lists strips
  itself; no run records, no Pass 1, and no `within_cap` (the front's exact `m` and strips are checked against
  `OpenCells::cap` at its end, `src/runs/ranks.rs:80-81`). i9: x4 0.960 [0.952, 0.967] default, 0.967 [0.951,
  0.983] jcc32; distinct 0.987 [0.979, 0.995] / 0.988 [0.984, 0.992]; predicted distinct 0.950-0.975.

## 1. Held-out against x1: where the work goes

Witness: `python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/heldout_screen.py` (0.2 s; output
also in `scripts/out/heldout_screen.json`).

### 1.1 Exact counts on the 16 captures (PROVED by exhaustive count on these blocks)

| per byte, 8 blocks each | x1 | held-out (dev) | ratio |
|---|--:|--:|--:|
| MTF/RLE2 symbols | 0.14265 | 0.20602 | 1.444 |
| run records r (maximal L runs) | 0.09528 | 0.13468 | 1.413 |
| thin rows m (visits) | 0.15597 | 0.23311 | 1.495 |
| strips | 0.00305 | 0.00340 | 1.114 |
| LONG words | 0.00903 | 0.01033 | 1.144 |
| literal visits | 0.12891 | 0.17916 | 1.390 |

(The 8 x1 captures over-sample dense x1 blocks; the full-corpus ratios are larger: syms 1.72, records 1.78, m 1.83.)

- Literal MTF symbols equal run records exactly on all 16 blocks (ratio 1.0000): every maximal L run is one literal
  symbol plus an optional RUNA/RUNB group. So #3940's `MAX_LITERALS` gate (`literals * 100 > max_len * 16`) is a gate
  on r/n.
- **All 8 held-out blocks sit in the `within_cap` band** (0.10 <= r/n < 0.21; r/n 0.104-0.147), so on master every
  held-out Open block pays the `within_cap` pre-scan; 3 of 8 x1 captures do (39 of 233 full x1 blocks).
- None of the 8 held-out blocks is declined by #3940's gate (largest 0.147 of max_len against 0.16) and none exceeds
  `Cap::dense` (largest m/n 0.258 against 0.27). One x1 capture (b270, r/n 0.200) is declined by the gate and keeps the
  shipped path, at the price of the front's bitmap pass, which runs before the count.

### 1.2 Class-transfer law (PRICED from the measured c00 table)

For a stage-local saving, T = (held-out relative gain) / (x4 relative gain) = held-out stage share / x1 stage share.
The i9 column divides the stage's per-byte ratio by the i9 call ratio 1.672 instead of 1.337; it is the lower edge
if the i9's extra distinct cost lies outside the stage.

| stage | x1 share | c00 share | T (VM) | T (i9, lower edge) |
|---|--:|--:|--:|--:|
| huff | 14.3% | 17.1% | 1.192 | 0.953 |
| chase | 9.9% | 11.5% | 1.167 | 0.933 (higher on the i9: L2 misses, 1.3) |
| inj | 0.5% | 0.6% | 1.165 | 0.931 |
| mtf | 12.3% | 13.4% | 1.091 | 0.872 |
| wire | 5.9% | 6.2% | 1.057 | 0.845 |
| seal | 4.6% | 4.4% | 0.951 | 0.760 |
| pass1 | 13.7% | 12.2% | 0.887 | 0.709 |
| emit (spell, CRC, first touch) | 22.2% | 19.0% | 0.853 | 0.682 |
| len | 1.4% | 1.1% | 0.822 | 0.657 |
| elim | 9.4% | 7.3% | 0.775 | 0.619 |
| econ (arena, per strip) | 5.3% | 3.4% | 0.643 | 0.514 |
| within_cap | 0.4% | 3.8% | 10.3 | 8.2 (held-out-only) |

### 1.3 Measured i9 pairs (frontier/deltas readbacks)

| arm | x4 | distinct | T |
|---|--:|--:|--:|
| #3940 front-ranks, default / jcc32 | 0.960 / 0.967 | 0.987 / 0.988 | **0.325 / 0.364** |
| #3923 stream-source-pool, default / jcc32 | 0.754 / 0.776 | 0.762 / 0.765 | 0.967 / 1.049 |
| output reuse, later calls | 0.894 | 0.923 | 0.726 |
| K1 chunked MPW 128k, default / jcc32 | 0.9337 / 0.9479 | 0.9387 / 0.8931 | 0.925 / 2.05 |
| direct prefault 128k | 0.9911 | 1.0103 | -1.16 |

Held-out QUALIFY (point <= 0.980) given x4 gain g: g >= 2%/T. With T >= 0.667 the x4 leg (upper <= 0.970, so a
point gain of about 3.5%) implies the held-out leg; below 0.667 the held-out leg binds: T 0.60 needs 3.33%, T 0.33
needs 6.06%.

### 1.4 The finding: #3940 realises a third of its class law on distinct blocks (UNKNOWN cause, model fit)

By its classes #3940 should transfer at 0.71-0.89 (Pass 1 removed) and also removes `within_cap`, which every
held-out block pays (1.49% of d.tsv time, 3.3% of c00, 0.4% of x1). Expected distinct about 0.957-0.966; measured
0.987. A two-price model fits both i9 points: removed Pass 1 + `within_cap` per record (3.288 ns x1, 2.797 ns c00,
measured), added front-ranks work c per record, records 1.781x per byte, call 1.672x per byte:
T = 1.781 (2.797 - c) / (1.672 (3.288 - c)) gives **c = 2.58 ns/record** (2.54 for jcc32). Then x1 nets 0.71 ns a
record (11.5 ms x1, against the 14.1 ms that x4's 4.0% implies) and held-out only 0.22 ns a record (6.3 ms x1-eq,
1.07%, predicting 0.989 against 0.987 measured). Reading: the front's added queueing is priced per record and does
not get cheaper on distinct blocks, while the Pass 1 it removes costs 0.665 of x1 a record there. This is a model
on VM unit prices (UNKNOWN class), not a measurement; it is the cheapest explanation consistent with both points,
and it says #3940's held-out leg will not be closed by more of #3940.

### 1.5 The chase's L2 penalty on held-out (UNKNOWN class: a fill-buffer latency model)

Twelve lanes are near the fill-buffer bound, so a hop costs about the mean L1-miss latency over the lanes in flight.
With L2 16 and loaded L3 70 cycles and the census reuse (0.672 against 0.447), mean latency is 1.361x on held-out
(1.256 at L3 45 cycles, 1.435 at 100). Charged at the corrected chase price (29.2 ms / 26,567,581 = 1.099 ns a visit)
over 47.12 M held-out visits per x1 of bytes: **18.7 ms x1-eq (13.3-22.5)**, about 3.2% of the held-out call
(about 590 ms x1-eq), and nothing on x4. It is the largest held-out-only cost not covered by a prior record. The
cache model's 400 ms (4.45 ns a miss, no overlap) is an upper bound that ignores the twelve lanes.

## 2. Candidates

### K1 `heldout-only-bound` (STOP for a held-out-specific single mechanism)

- Signature: none (a bound). Root RawRuns -> Output, regime distinct.
- Claim. No exact single mechanism can qualify from held-out-specific savings, and no stage-local compute saving pays
  relatively more on held-out than its x4 share predicts by more than 1.19 (VM). On the i9 the limit is 0.95 for stages
  that carry none of the i9's extra distinct cost. Memory and first-touch mechanisms are not covered by this bound:
  their measured T runs from -1.16 to 2.05 and is noisy between builds.
  1. Every stage-local class's held-out gain is T times its x4 gain (1.2). T <= 1.19 on the VM for every stage except
     `within_cap`. On the i9 the chase also carries its L2 term.
  2. The held-out-only costs are:
     - the fallback walk on refused blocks: 2.85% of d.tsv time, 12.5% of c00, 7.4% of distinct-1200 plan time;
       prior records #3935 build-once, cap 0.30, unit-price-drift second bound;
     - `within_cap`: 1.49-3.3%; prior records #3928 counting pass and #3940, which removes it;
     - the chase's L2 penalty: <= 22.5 ms x1-eq, 0 on x1.
  3. The only one left to a new mechanism is the L2 penalty. Removing it needs a smaller per-row link, and L277
     (`decoder-composition--wired-link-encoding`) binds that family on CHAIN + BOOK + SPILL:
     - a link carries 26-30 bits on every block (`next` 17-18 bits plus a 14-15 bit code; 0/233 fit in 24);
     - the shipped chase packs both into one u32 (`open/out_tail_tour.rs:1640-1646`);
     - a 3 B stride puts a `lea` on the dependent chain;
     - code rebuild adds 12 live registers at 12 lanes;
     - an index-only array plus a code array doubles L1 misses a hop, and fill buffers are the binding resource.
  4. Wider lanes are bound by L275 (memory-held lanes 0.4-0.7 ns a hop) and the 12 fill buffers.
- ceiling_ms_x1 0: every held-out-only term is 0 on x1. On held-out, at most 22.5 ms x1-eq if the L2 penalty were
  removed for free.
- What survives for the climb is the screen in 1.2-1.3. Classes with T < 0.667 must clear x4 by 2%/T, not 3%:
  - econ / strips;
  - elim / steps;
  - len;
  - emit, first touch and byte-proportional memory: about 0.68 on the i9, 0.73 measured for output reuse;
  - any mechanism whose added work is priced per record but removes work that is cheaper on distinct (#3940,
    measured T 0.33).
- Evidence classes:
  - PROVED: counts and band membership (exhaustive on 16 blocks).
  - PRICED: the transfer table (measured c00 shares, i9 call ratio).
  - UNKNOWN: the L2-penalty latency model and the #3940 fit.
- Next action: a free i9 oracle of the chase with links at 3 B stride, or links shrunk by any means, on distinct
  blocks. This is L277's own rescue test, here on the regime where the footprint gain is about twice x1's. If it
  gains < 15% of held-out chase time, the L2 term is dead too.

### K2 `heldout-leg-closer` (recombination: #3940 + dense-block admission bound + build-once; marginal, kept for composition)

- Signature. Inside #3940's `try_front` end check `t.m <= cap.m` (`src/runs/ranks.rs:80-81` at 3e28f5db):
  `Cap'(m, r, n) = m <= 0.30 n && <the unit-price-drift second bound on m/r>` replaces `Cap::dense` for
  0.10 <= r/n < 0.21.
  - The front's own `m`, strips and records are the inputs. They are already produced by #3940's front, so there is
    no second producer of Pass 1, run records or ret_start.
  - Declined blocks keep the shipped path, with #3935's build-once so that Open is not rebuilt three times.
- Stages replaced: on newly admitted dense blocks, the fallback walk (Segmented `room_segments`) and the second
  shipped front that #3940 runs after a late cap refusal. Nothing on x1 or x4: Wikidata x4 has no full block on the
  fallback.
- Exactness: route choice only. Open and the fallback produce the same bytes (both checked by CRC). The admission
  bound changes which exact route runs.
- State bookkeeping:
  - Inputs are `m`, strips and r per block, already in #3940's `Ranks` (`t.m`, `t.strips`, `records`). Cost: one
    compare per block (233 on x1: 0 ms).
  - The newly admitted blocks run Open, which costs 0.40-0.53 of the walk on Wikidata distinct
    (`unit-price-drift/results/newly-admitted-blocks.txt`, "d" rows: open/seg 0.32-0.57). Those blocks have
    m/n 0.270-0.302 and r/n 0.156-0.177. Blocks with r/n > 0.16 are still declined by `MAX_LITERALS` before the
    queues, so the gate must move with the bound. That edit is to the held program, so it is the hold owner's call.
  - Guard: rs- and text-like blocks with m/n 0.30-0.39 and m/r 2.1-2.8 lose under Open (1.15-2.9). The second
    bound on m/r keeps them on the walk; without it the 0.30 cap failed its frozen rule on two corpus totals
    (shared-cache-residual round 5).
- Counts:
  - distinct-1200: 21 big fallback blocks, 112.8 of 1,527.7 plan ms;
  - d.tsv: 32 of 2,968, 177.4 of 6,221.4 ms;
  - c00: 19 of 361, 106.9 of 855.0 ms.
- Charged saving on held-out, measured VM ratios:
  - fallback part: (1 - 0.43..0.50) x 7.4% of plan x 0.81 (plan share of the call) = 3.0-3.4% of the distinct call
    on distinct-1200 weights (17.7-20.1 ms x1-eq);
  - on d.tsv weights it is 1.62% (9.6 ms x1-eq);
  - plus #3940's double front on late refusals, which the bound removes. That part is UNKNOWN, <= 0.5%.
- Expected: held-out 0.987 x (0.968..0.984) = **0.955-0.971**, which meets <= 0.980 in expectation. x4 is unchanged
  at #3940's 0.960 / 0.967 [0.951, 0.983], so the jcc32 x4 upper still fails 0.970. This closes the held-out leg
  only, and x4 still needs about 1.3-2% more from another mechanism.
- ceiling_ms_x1 0.0 and est 0.0: x1 has no fallback block, and `within_cap` is already gone in #3940. Below the
  bar, so it is not refined further and is kept for composition.
- Uncertainty: the i9 share of fallback time at ten workers is UNKNOWN. The model's 799,000 L2 misses a refused
  block suggest the i9 share is higher than the VM's, not lower. The second bound's exact form is in
  `unit-price-drift/second-bound.patch`.
- Prior records:
  - #3935 open-build-once;
  - shared-cache-residual cap-030 (11 held-out Wikidata blocks 53.2 -> 26.5 ms);
  - unit-price-drift arm 1 (d.tsv 0.9665, c00 0.8751, x1 0.9958 at one worker);
  - #3928 counting pass (closed);
  - #3940.
- Novelty: recombination; nothing new is typed.
- Next action: the composition sibling's i9 arm. #3940 with the moved gate and bound, on Wikidata x4,
  distinct-1200 and the guard corpora. It kills this candidate if distinct stays above 0.980 or a guard exceeds
  1.015.

## 3. Which x1 mechanisms lose on distinct blocks

| mechanism or family (record) | class | T | held-out verdict |
|---|---|--:|---|
| #3940 front-ranks (live hold) | per record, adds about 2.6 ns/rec | 0.33 measured | fails 0.980 alone (0.987) |
| bands C2 `bands-ppl-cf` (INV1/bands.md) | per band / step | x1 ceiling 11.68 -> held-out ceiling 8.52 | loses |
| strip / arena producers (L-econ, 2026-12-22 long-visit residual: strip construction 33 ns x 755k) | per strip | 0.51-0.64 | loses |
| elimination-internal (Schur-T 0.804x elim-only, total 1.075/1.204x) | per step | 0.62-0.78 | loses |
| E1 `evict-output-paced-clflushopt` (instance b) | per byte | about 0.68 (i9 lower edge); held-out tapes 1.77x per byte move W to about 1.26 MB, inside its benefit range (UNKNOWN) | uncertain, likely loses relatively |
| output reuse (later calls) | per byte | 0.73 measured | loses relatively |
| direct prefault 128k | per byte | -1.16 measured | loses |
| finish placement / local finish (oracle 0.969 x4, 1.004 distinct) | schedule | < 0 | loses |
| literal contraction (psi-closure-decay: 1.5 ms Wikidata, 1.9 ms distinct wall) | per visit | 0.75 relative | loses relatively |
| Huffman / MTF front (FJ1 marginal, MTF lane-swap 2.5 ms) | per symbol | 0.87-1.19 | transfers; x4 decides |
| chase-internal (L271, L275, L277) | per hop | 0.93-1.17 (+ L2 term) | transfers; x4 decides, bound by L2 |
| wiring AVX2 on the `aa` path (Rank 7a not on the direct route; recombination) | per visit / band | 0.85-1.06 | transfers; ceiling about 5-7 ms, sub-bar |
| #3923 overlap, K1 MPW | schedule, first touch | 0.93-2.05 measured | transfer |

## 4. Witnesses and next actions

- `synth/C/scripts/heldout_screen.py` produces sections 1.1-1.5. Command:
  `python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/heldout_screen.py`
  - Inputs: captures/load.py (16 blocks), map/census-data/results/{x1,distinct-s20}-blocks.tsv, and the hard-coded
    recorded tables with their sources in the docstring.
  - Key outputs:
    - dev per-byte ratios syms 1.444, r 1.413, m 1.495;
    - 8/8 dev blocks in the `within_cap` band;
    - 0/8 declined by `MAX_LITERALS`;
    - T table;
    - #3940 T 0.325 / 0.364;
    - chase L2 term 18.7 (13.3-22.5) ms x1-eq;
    - held-out call about 590 ms x1-eq, 2% = 11.8 ms.
- Cheapest next actions, in order:
  1. A VM per-block split of #3940 against master on c00 (unit-price-drift `harness/cross.py`, one worker). It
     tests the c = 2.58 ns/record fit: Pass 1 removed against front work added, by route outcome. Owner: the
     #3940 hold.
  2. The K2 composition arm on the i9 (composition sibling).
  3. L277's free 3 B-stride chase oracle on distinct blocks at ten workers (K1's last open term).
