# Check of INV1 bands candidate 2: `bands-ppl-cf`

Independent adversarial checker of one candidate of
[bands.md](bands.md) §3 C2: pre-paired literals (`PairedArena`) on the exact-chain fold (`FoldedStrips`),
one shared two-order walk. `Strips -> Bands`. Build-free: Python 3 + numpy on the shared captures only. Pins:
decoder origin/master `10ffe9de12b6` (`/home/user/scratch/pic/base/src`, HEAD verified), #3940 head `3e28f5db`
(read with `git show`), captures per `../../captures/MANIFEST.json`. My code imports none of the inventor's
scripts: [bands_ppl_cf_check.py](../C/scripts/bands_ppl_cf_check.py). Charged decoder CPU (x1 ms), search
effort and wall time are kept apart; nothing here has a wall time.

## Verdict

**marginal: keep it for composition, don't refine it alone.** The semantics hold, the counts reproduce
exactly, and the inventor's arithmetic reproduces. The 11.68 ms x1 ceiling, though, prices the removed
elimination work at kernel A's stage price, which is stale. The eliminate figure 32.666 is exactly 2,668,970
steps x 12.239 ns (docs/journal/2026-12-19-cost-planner.md:27), and the BM8 kernel that ships costs about 0.69
of that a step (§4.1).

At the kernel that ships, the x1 ceiling is **9.2-10.8**. On all-block counts it is 10.1-10.8, and my point
estimate is 10.4: the central kernel factor 0.686, with the removed wire band priced between 4.0 and 8.65 ns.
That sits at the 10.58 bar, not 1.1 ms above it. It clears the bar only on optimistic readings of two
uncertain prices.

The realistic saving is **2.6** (all-block, central price). Across the price and count bases it ranges
1.6-3.2 with a branch-free shared walk, and 0.1-1.7 with a branchy one. The held-out ceiling is **6.4-8.9**,
below the bar at every price. Plausibility of clearing the bar on x1 and held-out together is 0.01.

The fold component repeats a measured decisive STOP (M1, §3) by proposing that STOP's own rescue, and the
rescue is not yet shown to work. On #3940's head the arena comes from a different, held constructor (§4.4).

| quantity | inventor | this check |
|---|---:|---:|
| counts (strips, nodes, steps, puts, bands, final) | as stated | reproduced exactly (independent code; shipped baseline = production on 8/8 x1) |
| exactness | 16/16 captures | 16/16 captures + 249,144 exhaustive small cases + 9,112 periodic / multi-cycle cases, 0 failures, all four variants |
| x1 ceiling | 11.68 | 11.64 at the inventor's prices (reproduced); 10.1-10.8 at the shipped kernel (all-block counts, f 0.686-0.766, or f 0.686 with S6 at 8.65 ns; 9.2-9.8 captures-scaled) |
| x1 realistic | 4.76 | 4.15 at the inventor's prices with the screened K2; 2.1-3.2 at the shipped kernel (central 2.6), with a branch-free walk |
| held-out ceiling / realistic | 8.52 / 2.73 | 8.86 / 2.57 at the inventor's prices (distinct wire band price 8.06 ns); 6.86 / 0.92 at the shipped kernel |
| recombination | yes | yes |
| duplicate_of | | none in the pool |

## 1. Reproduction

**The inventor's scripts.** I re-ran them unchanged, and their totals are identical to bands.md.

- `python3 bands_ppl.py --compose` (6.6 s): `TOTAL x1 exact=8 ... cf_exact=8 cf_ns=14924 cf_active=30556
  cf_lit_nodes=8557 cf_steps=61045 cf_puts=40662 cf_put_bytes=920855 cf_bands=22291 cf_chains=3119`; `TOTAL dev
  ... cf_steps=84822 cf_puts=50940 cf_bands=36460`.
- `python3 bands_walk.py` (2.5 s): `items=43914 switches=27751 exact=7033 ... cf_pieces=24189 cf_final=21841 cf_lit=8995
  cf_short=9609 cf_long=3687 cf_cold=11374`.
- `python3 bands_fold.py` (13.7 s): `full_ok=8 lps_ok=8 cf_ok=8 cflps_ok=8` for x1 and for dev.

**My own implementation** (`python3 bands_ppl_cf_check.py captures`, 9.5 s). It rebuilds everything from `L`
and `p`:

- the strips (the census definition, LIMIT 16, the run holding p cut at p);
- a reference first-return map, built by iterating LF from every J row until a thin row and comparing words
  by two 64-bit hashes plus length;
- the fold, with closed exact cycles kept raw;
- the PPL classes in the reduced row space;
- the arena lists;
- a right-end elimination written from `LeanBwt/Elimination.lean:162-189` (`WordIET.step`);
- assign_bottom and the seal split.

Results:

- Captured strips and thin rows: equal to the captures, 16/16.
- **Shipped baseline: equal to production on all 12 counters of block-costs.tsv, for 8/8 x1 blocks.** The
  counters are init_nodes, final_nodes, steps, self_close, bot_wins, top_wins, equal, puts, put_bytes, bands,
  bands_short and bands_long.
- Composed body, x1: strips 14,924, nodes 39,113 (30,556 active + 8,557 literal), steps 61,045, puts 40,662,
  put bytes 920,855, final nodes 21,841, bands 22,291 (literal 8,995, short 9,609, long 3,687). Dev: steps
  84,822, puts 50,940, final 35,841, bands 36,460. These are all the inventor's numbers.
- **An identity, confirmed per block on 16/16.** Every gap-gap step of the shipped elimination is exactly one
  literal run: shipped gap-gap steps 13,534 = PPL literal nodes 13,534 (x1), and 17,488 = 17,488 (dev). On the
  folded arena it is 8,557 = 8,557 (x1) and 12,488 = 12,488 (dev). So the PPL step cut is exactly the shipped
  elimination's gap-gap steps.
- **The fold removes only literal bands** (13,939 -> 8,995; short and long unchanged). That confirms the
  inventor's correction to seed-words.

**Charged arithmetic.** `python3 bands_ppl_cf_check.py price` gives 11.64 ceiling and 4.74 realistic at the
inventor's prices and with the inventor's K2. The 0.02-0.04 difference is S4. At the inventor's stated 1.8 ns a
final node (bands.md:71), the 151.5k removed final nodes give 0.27 realistic and 0.41 ceiling, not 0.30 and
0.45. Every other term matches: S1 4.58/5.87, S2 1.85, S3 1.67/2.78, S5 0.75/1.40, S6 0.56/0.60, K1
2.27/0.76, K3 1.2/0.4, K4 0.60/0.11. The ceiling and realistic saving are therefore reproduced *at the stated
prices*. §4 tests the prices themselves.

## 2. Exactness: counterexample search (none found)

**The argument.** Both deletions are inductions on subsets of the interior, and first-return maps compose
(inducing on A and then on a subset B equals inducing on B directly):

- Absorbed rows `D_x = I_y` lie in a domain and in an image. Removing them replaces y's passage with LF² on
  D_y, which is still one translation because the image is exact.
- A literal run is top terminal -> interior -> bottom terminal through two empty-word gap nodes. Making it
  one terminal-to-terminal node removes the interior rows of J ∩ S.

k (J rank) and d (thin rank) are untouched by either deletion. This is checked below, not mechanised. Lean
supplies the step semantics (`Elimination.lean:162-189`) and the translation law (`BWT.lean:140`); the
first-return lemma itself is not in Lean.

| test | cases | failures |
|---|---:|---:|
| 16 captures, per row (k, d, word), variants shipped / fold / PPL / fold+PPL | 16 blocks x 4 | 0 |
| exhaustive: every L in {0,1}^n for n <= 11 and in {0,1,2}^n for n <= 7, every p, LIMIT 0..3 | 249,144 | 0 |
| ... of which with exact links / closed exact cycles / literal nodes | 43,878 / 88,153 / 188,916 | 0 |
| periodic, multi-cycle and constant blocks: 32 periodic words x 4 repetitions, 300 periodic run-blown words, 300 random run-structured words; BWT with stable ties; LIMIT 0/1/3/16; p in {true p, 0, n/2, n-1} | 9,112 | 0 |

Edge cases covered by these tests:

- The primary row: every p, including a p inside a long run, so that strips shorter than LIMIT+1 appear at the
  cut and exact links run across it.
- Block edges: gaps at rows 0 and n-1.
- Multi-cycle LF: closed exact cycles, including constant blocks with `I_y = D_y`. They are kept raw and
  closed by selfClose.

**Downstream state.**

- Links are identical. Literal bands carry the literal code `a` and consume no dictionary code, so short and
  long bands keep their codes and order.
- RLE1: `raw_mass` is additive per row, so it is unchanged. `suffix_bands` and `interior_bands` are pushed
  only for short and long bands (out_scratch_flat.rs:739-848), so they are unchanged. `aa_bands` gets fewer
  entries but covers the same rows. Its consumer (open/interval_rle.rs:416-591) binary-searches y_first/y_last
  (still monotone) and emits hits row by row, so the hit set, its 4,096 cap and the guards are unchanged.
- Fallbacks:
  - The widest node is unchanged on 16/16 blocks (29,665 x1 max, under `CERTIFIED_WIDTH` 32,768;
    endpoint.rs:104).
  - Put bytes fall, so there is no new tape failure.
  - Nodes stay below `3ns+3` and `NARROW_NODES` on every capture (`over_bound=0`, `over_narrow=0` per block;
    x1 totals 39,121 against 65,895).
  - In the worst case PPL pieces can reach about 4ns boundaries, so production needs a node-count guard
    before trusting the `3ns+3` arena (endpoint.rs:630). This is a correctness obligation (B5 invariant I),
    not a measurable cost.

## 3. STOPs this candidate meets

- **M1 strip-to-strip exact-chain precollapse** (frontier/deltas/2026-12-17-open-strip-chain-precollapse.md;
  research/composition-probes/open-strip-chain-precollapse/README.md §4-5). DECISIVE STOP: neutral end-to-end
  (api 0.9967).
  - Binding cost: discovery plus chain copy cost +85.3 ms on the VM (x4, 1 worker; 28 ns a strip), against
    -71.6 downstream (elim -40.6, seal -11.7, wire -19.0). `node_build` stayed flat (102.38 -> 102.09) "because
    dead strips still branch".
  - The fold in this body is M1's fold, and the "zero-extra-pass" fused walk is M1's own named rescue. The body
    *prices* that rescue (K1-K4 = 4.95 realistic, 1.27 floor). It does not demonstrate it.
  - My branch screen (§4.3) shows that a branchy fusion recreates M1's failure. Screened with one predictor
    per decision type (captures.txt `w_bp_skipdom` 9,074 and `w_bp_skipimg` 9,072 over 21,957 strips), the skip
    decisions alone mispredict 0.41 per strip in each order. That is about 624k mispredicts x1, or 2.28 ms,
    more than the 1.67 ms realistic node-emission credit (S3). M1 measured exactly this as a flat
    `node_build`.
  - So the binding cost is removed only if K1 is genuinely branch-free. That is UNKNOWN.
- **theory-structure.md C3 "exact strip-tower pre-contraction"**: STOP, "below the bar even free", 4.2 ms
  optimistic. Its counts are wrong: it assumed steps fall by at most 272k and puts are unchanged, while the
  all-block census measured steps -545k and puts -363k. Its number is therefore superseded. Its conclusion
  still holds for the fold alone: the inventor's 9.96 ceiling becomes about 8.2 at the shipped kernel's price.
- **L282 nested strip composition (#4010, 1.97x, binding MISP).** C3 is its exact subset. This body makes no
  data-dependent cuts, so L282's binding cost does not apply.
- **dead-ends.tsv:251 literal-band coalescing at the seal** (STOP). Here the band removal is a by-product of
  the fold, with no seal-side detection, so it is not a repeat. Its measured 3.5-4.0 ns a band was taken on a
  0.19-0.25 ns/row kernel; the direct route runs the scalar `wire_fwd_edges_aa` (open.rs:2128). See §4.6.
- **The L192, L224 and L225 elimination-kernel lessons.** The body does not change the kernel, so none of
  them is repeated. They do bear on §4.1: the shipped kernel is BM8, which "subsumes" BM7-BM10.
- **C1 `bands-ppl`** alone is marginal (2.96 ceiling). This body is C1 plus M1.

## 4. Charges the candidate missed or mispriced

### 4.1 The removed elimination work is priced on a kernel that no longer ships (decisive for the ceiling)

The inventor prices the removed work as follows:

- S1: 6.19 ns realistic (`elim_step_l2_prod` = #3733 bench **A** x 59.3%) and 7.93 ceiling
  (`(32.666 - puts x 6.99) / steps`).
- S2: puts at 5.55 / 13.8 ns.

All of those are kernel-A-era prices. map/prices.md:53 marks the eliminate stage "STALE: atlas-elim-bm8
ships; VM share 0.61344". `atlas-elim-bm8` is a default feature at the pin (Cargo.toml `default`), and the
shipped loop is `eliminate_narrow_bm8_avx2` (out_scratch_flat.rs:2060), with register-held tails (V6 style)
and the AVX2 32 B inline join.

**The stage figure is kernel A's price times the x1 count.** 2,668,970 steps x 12.239 ns = 32.666 ms, where
12.239 ns is kernel A's `10t_direct` elimination price (docs/journal/2026-12-19-cost-planner.md:27). The arena
figure is the same kind of product: 755,021 strips x 13.007 ns (:26) = 9.821 against 9.819. So 32.666 is not a
0.5.35 measurement of the BM8 loop.

The evidence for the shipped kernel's per-step cost:

1. Bench A is 9.617 ns a step, and V6 is 7.026 (0.730x). In context, V6 runs at 7.587 (1T) and 8.472
   (10T) ns a step, against kernel A's in-situ 9.727 (1T) and 10.862 (`10t_stream`): **0.78x**
   (docs/journal/2026-12-19-cost-planner.md:27,53).
2. BM8 runs at 0.8632 / 0.8953 of V6 (stops-c L225): **0.88x**.
3. So the shipped kernel costs about 0.78 x 0.88 = **0.686** of the kernel the 32.666 ms was measured on.
   Applying the 0.78 ratio to `10t_direct` puts eliminate at about 22.4 ms x1.
4. The range runs from 0.61 to 0.766:
   - 0.61 takes V6's absolute 10T 8.472 x 0.88 against the 12.239 `10t_direct` price. It is optimistic,
     because it mixes `10t_stream` with `10t_direct`.
   - 0.766 is the measured whole-call `pf_v6b` 0.9783, applied whole to elimination: -7.65 ms x1. Its CI
     [0.9335, 1.0252] is too wide to pin the factor (release-prices.json `i9_arms_0535_members`).

The arena price is not inflated the same way. V6/V6b's construct regression (per-node memset) is fixed in the
shipped `node()`, which stores the link words directly (out_scratch_flat.rs:1610-1621). So the arena sits at
about the master/V6c level (V6c 10.57 against master 10.34 ns a strip, 1T;
docs/journal/2026-12-19-cost-planner.md:55), and S3 is kept as priced.

Re-priced on the shipped kernel (factor f on S1/S2 only). The x1 rows are read on all-block counts, using the
census fold counts on all 233 blocks (steps 2,123,725, puts 1,285,185, strips 482,534, nodes 1,133,943) and the
PPL increment from the captures:

| basis | f | S1 r/c | S2 | gross r/c | book r/floor | **realistic** | **ceiling** |
|---|---:|---|---:|---|---|---:|---:|
| x1 captures-scaled, inventor's prices | 1.0 | 4.58 / 5.87 | 1.85 | 9.69 / 12.91 | 5.54 / 1.26 | 4.15 | 11.64 |
| x1 captures-scaled | 0.686 | 3.14 / 4.03 | 1.27 | 7.67 / 10.48 | 5.54 / 1.26 | 2.13 | 9.22 |
| x1 all-block | 1.0 | 4.99 / 6.39 | 2.06 | 10.56 / 14.07 | 5.73 / 1.32 | 4.84 | 12.75 |
| x1 all-block | 0.686 | 3.42 / 4.39 | 1.41 | 8.35 / 11.42 | 5.73 / 1.32 | **2.62** | **10.10** |
| x1 all-block | 0.766 | 3.82 / 4.90 | 1.57 | 8.91 / 12.09 | 5.73 / 1.32 | 3.19 | 10.78 |
| x1 all-block | 0.61 | 3.04 / 3.90 | 1.25 | 7.81 / 10.78 | 5.73 / 1.32 | 2.09 | 9.46 |
| held-out (dev) captures-scaled | 1.0 | 3.87 / 4.96 | 1.39 | 7.73 / 9.99 | 5.16 / 1.14 | 2.57 | 8.86 |
| held-out (dev) captures-scaled | 0.686 | 2.65 / 3.40 | 0.95 | 6.08 / 8.00 | 5.16 / 1.14 | 0.92 | 6.86 |

Notes on the table:

- "book r" uses my screened K2 (§4.2).
- The held-out S6 uses the distinct wire band price, 8.06 ns (release-prices.json `band_vm.distinct_ns`).
- With S6 at the 8.65 ns `wire_band` price instead of 4.0 (§4.6), add 0.70 to the x1 ceilings.
  - At f = 0.686: 9.92 (captures-scaled) and 10.80 (all-block).
  - At f = 0.766 with all-block counts: 11.48. This is the only reading that clears the bar by more than 0.3.

**Reading:** at the shipped kernel's central price, the x1 ceiling is 10.1-10.8, against 10.58. The held-out
ceiling is below the bar at every price.

### 4.2 K2 piece-class mispredicts: 0.506 a piece, not 0.3

`python3 bands_ppl_cf_check.py screen` runs a gshare proxy (16k 2-bit counters, 12-bit history, the model
class of callgrind's simulator). It is never a time. It gives 12,230 mispredicts over 24,189 pieces on the x1
captures (0.506 a piece) and 0.432 on dev. Realistic K2 rises from 0.88 to 1.48 x1, and from 1.05 to 1.52
held-out.

### 4.3 A branchy shared walk is M1's failure mode (charged only in the "branchy" realistic)

On the same gshare proxy, x1 captures:

- The shipped walks' gap tests: 12,688 mispredicts over 43,914 decisions (0.289 an item). These are paid
  inside the shipped arena stage, and the body's walk replaces them.
- A branchy shared walk, all decision streams interleaved in one predictor:
  - side and skip decisions: 20,333 mispredicts over 87,828 decisions (0.463 an item);
  - piece classes: 12,230;
  - chain-end exits: 5,869.

Scaled to x1 (x 34.39 strips), the branchy body makes 1.32M mispredicts (4.82 ms), against the shipped walks'
0.44M (1.59 ms): +3.23 ms. Of that:

- 1.48 is K2 at my screened rate, already charged.
- About 0.74 is the chain-end exits, inside K3.
- The rest, the side and skip increment, is **0.96 ms x1** (0.635 ns an item). With one predictor per
  decision type (captures.txt `w_bp_*`, 32,588 mispredicts) it is **2.50 ms** (1.65 ns an item).

The inventor's K1 (1.5 ns an item realistic, 0.5 floor) is per-item work. Charged on top of it, a branchy walk
takes the realistic saving from 2.62 to 0.1-1.7 (all-block, central price). The K1 floor in the ceiling
presumes a branch-free merge. M1's flat `node_build` is this failure, measured. Two cautions apply:

- A scalar branchless merge has a load -> compare -> advance chain of about 6-7 cycles an item (1.2-1.4 ns).
  The 0.5 ns floor therefore needs a SIMD merge and a second emission pass, and both are UNKNOWN.
- L192 and L224 found that branchless selection on a dependent chain was 1.17-1.49x slower in the elimination.
  The node build is not the elimination's chain, so this is a caution, not a STOP.

### 4.4 #3940's head builds the arena with a different, held constructor

bands.md §0 says the bodies "price identically on master and on 3e28f5db" because the retained-rank node build
"is not on this route (rank = None)". **That holds on master only.**

- On master it holds even though `retained-ranks` is a default there. `try_rank` is false wherever
  `rle_meta.enabled` (open.rs:938-946, `kernel_hit!(RankSkipProgram)`). The deferred Program therefore builds
  with the three-pass constructor (out_scratch_flat.rs:548-640), and the fused seal-wire path also needs
  `!rle_meta.enabled` (open.rs:980).

- At 3e28f5db, `front-ranks` and `program-ranks` are defaults (`git show 3e28f5db:Cargo.toml`: "the deferred
  Program of decode_parallel's fresh whole-output route takes the retained-rank constructor, its RLE1 metadata
  (`ret_start`) written as the nodes are").
- On that branch, the objective route's arena comes from `retained::rank_nodes_from_edges`
  (`3e28f5db:src/open/endpoint/out_scratch_flat/retained.rs`):
  - strips carry `thin_before`, not `to`;
  - domain nodes are emitted in one pass, with `ret_start` written by `Starts` inside that pass;
  - image gaps come from differences of thin ranks in byte order, with no `image_order` gather;
  - the lists are closed by six scalar link updates.

On that route the body must be rebuilt inside the held producer of `ret_start` and the arena. An absorbed
strip's domain node is emitted before the image pass can identify the link, so the fold there needs a pre-pass
(M1's failure mode) or deferred emission. S3 and K1-K4, priced against master's three-pass build, do not
transfer. The construction-side net, already -3.3 (realistic) on master (S3 1.67 against K 4.95), is likely
worse against the leaner constructor. Production must wait for #3940 to land or release.

### 4.5 Stage attribution (a label error, not a double count)

bands.md puts assign_bottom inside eliminate (32.666). The cost-map stage timer opens `ElimSeal` before
`e.assign_bottom` (research/cost-map/patch_wt.py:256-300), so S4 is a seal saving and the 7.93 step share
contains no assign_bottom. No change to the totals.

### 4.6 The wire band price is uncertain both ways

S6 uses 3.5-4.0 ns a removed band (dead-ends.tsv:251). That was measured on a kernel running at
0.193-0.245 ns a row. The direct route runs the scalar `wire_fwd_edges_aa` (about 0.77 ns a row, W00) with a
per-band aa test (open.rs:2152-2167). A removed continuation there plausibly saves a loop exit plus the aa
loads, about 5-8.65 ns (atlas `wire_band` 8.65). M1's VM wire share (-19.0 ms, 2.04 x1 scaled) is higher
still, but it is VM and pre-branchless.

I charge 3.75 realistic and show 8.65 as the ceiling variant (+0.70). Held-out uses the measured distinct
price, 8.06.

### 4.7 Charged and found zero

The body writes no Output, so there is no first-touch, CRC or RLE1 settle cost. RLE1 metadata and hits are
unchanged (§2). No new fallback appeared on the captures. Lost MLP is negligible: the arena is 16 B nodes,
L1/L2-resident, at 39k nodes x 16 B per 8 blocks.

On the proxy, a removed step carries 0.50 mispredicts against the 0.46 average:

- shipped: 39,176 over 84,488 steps;
- body: 27,559 over 61,045 steps;
- fold steps alone: 0.32 each, below average. That is consistent with M1 measuring 0.74x the elimination
  saving modelled from its steps and puts.
- PPL's gap-gap steps: 0.67 each, above average.

So pricing removed steps at the average step share is fair in aggregate. The problem is the price level
(§4.1), not the mix.

## 5. Novelty and duplicates

- **Recombination: yes.** It fuses C1's new representation (`PairedArena`, registered in types.md) with
  seed-words' `FoldedStrips`, which is M1's fold. The new element is sharing one identification walk.
- The identity "every shipped gap-gap step is a literal run" is a real new fact, now checked per block.
- duplicate_of: none. Pool entries c1-c4 are MTF/RLE2, front, Huffman and table-cache bodies.

## 6. Plausibility, uncertainty, next action

- **Plausibility 0.01** of saving at least 10.58 ms x1 on x1 *and* held-out. The held-out ceiling is below the
  bar at every price. x1 alone is about 0.03: the ceiling sits at the bar and the realistic saving is 2.1-3.2.
- **Uncertainty 0.5.** It is dominated by the shipped kernel's in-situ step and put price (f 0.61-1.0) and by
  whether K1 can be branch-free.
- **Refine hint (single most valuable).** Price S1+S2 on the kernel that ships before any construction work:
  - Replay `eliminate_narrow_bm8_avx2` on the 16 captured shipped and fold+PPL arenas, in the shared replay
    harness (one build, the kernel unchanged).
  - The ceiling reaches the bar only if S1+S2 is at least 6.28 ms x1, all-block scaled. With S6 at 8.65 ns
    the threshold is 5.58. The inventor's prices give 8.45, and the BM8 in-context estimate gives 5.80.
  - The replay gives a fractional time cut φ of the kernel, so the elimination saving is φ x E, where E is the
    in-situ BM8 stage, 22.4-25.0 ms x1.
  - Kill it as a standalone if φ x E < 6.28, that is φ below 25-28%. The step cut is 30.2% all-block (27.7% on
    the captures). M1's fold cut 15.5% of elimination time for a 20.4% step cut (0.76x the step fraction),
    which on this body suggests φ of about 23%.
  - Only if it passes, screen the shared walk (instructions and mispredicts) against #3940's retained
    constructor, not master's three-pass build.
- **Next action.** None alone. Keep it as a composition piece (about 2.6 ms x1 realistic, additive with
  per-step kernel bodies and with `Bands -> Links` bodies that do not depend on the literal band count). It is
  re-derived on the retained constructor once #3940 lands or releases.

## Witness

All commands run from `research/explorations/paid-inversion-climb/synth/C/scripts`. Inputs are the 16
captures (MANIFEST.json), research/cost-map/results/block-costs.tsv and vocab/prices.md, at pin
`10ffe9de12b6`. Outputs are in `out/`.

```
python3 bands_ppl_cf_check.py captures   # 9.5 s -> out/bands_ppl_cf_check.captures.txt
  TOTAL x1 strips_ok=8 thin_ok=8 ship_ok=8 cf_ok=8 ppl_ok=8 cfppl_ok=8 prod_match=8
    ship_steps=84488 ship_puts=50676 ship_bands=27235 ship_gapgap=13534 ship_bpmiss=39176
    cfppl_strips=14924 cfppl_init=39113 cfppl_litn=8557 cfppl_steps=61045 cfppl_puts=40662
    cfppl_put_bytes=920855 cfppl_final=21841 cfppl_bands=22291 cfppl_b_lit=8995 cfppl_b_short=9609
    cfppl_b_long=3687 cfppl_absorbed=7033 cfppl_chains=3119 cfppl_widest=29665 cfppl_bpmiss=27559
  TOTAL dev ship_ok=8 cfppl_ok=8 ship_steps=110758 cfppl_steps=84822 cfppl_puts=50940 cfppl_bands=36460
    cf_gapgap=12488 cfppl_litn=12488 cfppl_final=35841
python3 bands_ppl_cf_check.py small      # 121 s -> out/bands_ppl_cf_check.small.txt
  SMALL cases=249144 fails=0 with_links=43878 with_closed_cycles=88153 with_literal_nodes=188916
python3 bands_ppl_cf_check.py periodic   # 16 s -> out/bands_ppl_cf_check.periodic.txt
  PERIODIC cases=9112 fails=0 with_links=578 with_closed_cycles=1287
python3 bands_ppl_cf_check.py screen     # 1.6 s -> out/bands_ppl_cf_check.screen.txt
  TOTAL x1 ship_dec=43914 ship_miss=12688 walk_dec=87828 walk_miss=20333 pieces=24189 cls_miss=12230
    chain_end_miss=5869 nodes_cfppl=39121 bound_3ns3=65895 over_bound=0 over_narrow=0
  TOTAL dev pieces=37502 cls_miss=16194 over_bound=0
python3 bands_ppl_cf_check.py price      # reads the two files above -> out/bands_ppl_cf_check.price.txt
  x1 captures f=1.0 REALISTIC 4.15 CEILING 11.64 | f=0.686 2.13 / 9.22
  x1 all-block f=1.0 4.84 / 12.75 | f=0.686 2.62 / 10.10 | f=0.766 3.19 / 10.78 | f=0.61 2.09 / 9.46
  dev captures f=1.0 2.57 / 8.86 | f=0.686 0.92 / 6.86
```

The inventor's witnesses were re-run unchanged (`bands_ppl.py --compose`, `bands_walk.py`, `bands_fold.py`),
with the totals quoted in §1.
