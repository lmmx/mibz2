# Check of INV1 bands candidate 1: `bands-ppl`

Independent adversarial checker of one candidate of [bands.md](bands.md) §3 C1: pre-paired literal nodes
(`PairedArena`). Each maximal literal run becomes one terminal-only node at build time, and the unchanged
right-end elimination runs on interior width n - |lit|. `Strips -> Bands`.

The check was build-free: Python 3 + numpy on the shared captures only. Pins:

- decoder origin/master `10ffe9de12b6` (`/home/user/scratch/pic/base/src`);
- #3940 head `3e28f5db`, read with `git show`;
- captures per `../../captures/MANIFEST.json`.

My code imports none of the inventor's scripts: [bands_ppl_check.py](../C/scripts/bands_ppl_check.py). Charged
decoder CPU (x1 ms), search effort and wall time are kept apart. Nothing here has a wall time.

## Verdict

**STOP as a body. It may be kept only as an increment of a composition that already pays the two-order
walk.** The semantics hold and the counts reproduce exactly. The verdict rests on five findings.

1. **It repeats a paid-constructor STOP and leaves that STOP's binding cost in place.** PPL's interior IET is
   the Schur-T IET of `permutation-product-discovery--schur-strip-complement` (§3). Its literal rows are that
   record's `S_lit = [0,n) \ (T ∪ LF(T))`, its dgap pieces are `A = LF(T) \ T` and its igap pieces are
   `T_out = T \ LF(T)`. Its step identity (shipped steps - PPL steps = literal runs) is that record's
   Theorem A (`Open.steps - SchurT.steps == empty_both == final_lit`). Its binding cost is the O(s)
   interval-difference identification. Only one harness has timed both sides (VM). On Wikidata the
   identification sweep alone cost **1.20x** the elimination win, and 1.62x with the build delta. On distinct
   data the figures were 1.38x and 2.66x (map/live.md:458; docs/journal/2026-12-23-schur-strip-complement.md
   §4). PPL's only change to that body is where the literal rows go: pre-linked terminal nodes, not a bypass.
   That removes the coordinate map and band merge a Schur-T decoder would need to rejoin S_lit to the seal's
   input (the bands come out identical), but not the binding cost. The inventor's prior records do not
   cite this STOP. bands.md:30 cites only the later terminal-pairs extension, L247.
2. **The ceiling is below the 10.58 bar at every price.**
   - Optimistic, at the corrected eliminate: **4.39** ms x1.
   - At the stale stage price: 5.96.
   - With identification free, at stale prices: 6.72.
   - The whole "fewer steps" class has a zero-cost ceiling of 5.7-7.7 corrected (IND-STOP class 1,
     induction.md:164), and PPL's removed steps are 53% of that class.
3. **The realistic saving is negative**: **-1.39** ms x1 on master (range -3.18 to +0.58) and -2.49 on #3940
   head. On held-out data it is about twice as negative per byte (§5).
4. **The inventor's #3940 pricing claim is false.** bands.md:19-21 says the bodies "price identically on master
   and on 3e28f5db (rank = None)". At 3e28f5db, `front-ranks` is a default feature (Cargo.toml:64). Its comment
   (Cargo.toml:100-104) says decode_parallel's fresh whole-output route "takes the retained-rank constructor,
   its RLE1 metadata (`ret_start`) written as the nodes are". The code path is
   `src/placed/contiguous.rs:145-150` -> `runs::ranks::try_front` -> `try_program_ranks`. So PPL would have to
   change that held producer. It would also have to supply absolute image starts and might lose the implicit
   sequential top links (§4.5).
5. **An arena-capacity obligation was missed.** PPL needs up to 5ns+2 nodes, but the shipped allocation is
   `Kernel::nodes_most(ns) = 3ns+3` (endpoint.rs:630). 118 of 5,976 small blocks exceed it (worst: 20 nodes
   against 15 allocated, ns=4). No capture exceeds it (largest ratio 0.941). The BM8 kernel this feeds is
   unsafe, so the change is a B5 obligation (§4.6).

| quantity | inventor | this check |
|---|---:|---:|
| counts (nodes, steps, puts, final, bands) | as stated | reproduced exactly, independent code |
| exactness | 16/16 captures | 16/16 captures (first-return oracle, row by row) + 5,976 small blocks, 0 counterexamples |
| x1 ceiling | 2.96 | **4.39** (S1 at the Schur-T measured elim fraction); 2.2-2.3 with per-step S1; < 6.72 in every case |
| x1 realistic | -0.48 | **-1.39** (-3.18 .. +0.58) |
| #3940 head | "identical" | different constructor; realistic -2.49, ceiling 3.86 |
| held-out | -0.96 / 2.40 | per 8 captures -60.0 us against x1 -31.1 us at the inventor's per-item prices; S2 negative |
| novelty | new-representation | recombination: Schur-T S_lit deletion with its sweep fused into Open's build walks |
| duplicate_of | | none in the pool (c1-c4 are front-end cells) |
| STOP repeated | none named | Schur strip complement S_lit (map/live.md:458); IND-STOP class 1; #3996's open question |

## 1. Reproduction

**The inventor's scripts.** I re-ran both unchanged (checker effort: 3.2 s and 2.2 s), and their totals are
identical to bands.md:

- `python3 bands_ppl.py`:
  - `TOTAL x1 exact=8 ns=21957 full_init=53584 full_gaps=31627 ppl_active=37643 ppl_dg=6379 ppl_ig=9307
    ppl_lit_nodes=13534 full_steps=84488 ppl_steps=70954 ... full_puts=50676 ppl_puts=50676 full_final=26818
    ppl_final=26818 full_bands=27235 ppl_bands=27235 full_lit_bands=13939 ppl_lit_bands=13939`
  - `TOTAL dev exact=8 ... ppl_lit_nodes=17488 full_steps=110758 ppl_steps=93270 ... ppl_puts=59636
    ppl_final=40841 ppl_bands=41440`
- `python3 bands_walk.py`:
  - `TOTAL x1 items=43914 switches=27751 ... full_gaps=31627 ppl_pieces=29220`
  - `TOTAL dev items=48938 switches=28211 ... full_gaps=40852 ppl_pieces=42542`

**The inventor's arithmetic** reproduces:

- S1: 427,569 x 6.19 = 2.65; ceiling x 7.93 = 3.39, where 7.93 = (32.666 - 1,647,746 x 6.99 ns) / 2,668,970.
- K1: 1,510,042 x 1.5 = 2.27; at the floor, x 0.5 = 0.76.
- K2: 968,190 x 0.3 x 3.65 = 1.06.
- S2: 79,763 x 4.12 x 0.6 = 0.20, and 0.33 ceiling.
- Totals: -0.48 and 2.96.

One input does not reproduce. I get a weighted put price of 7.43 ns, not 6.99, from 5.55 / 13.8 ns and the
captures' 22.7% cold share. That input only moves the stale ceiling.

**My implementation** (`python3 bands_ppl_check.py captures`, 4.9 s) rebuilds everything from `L` and `p`:

- the census strips (LIMIT 16, the run holding p cut at p);
- a row-order event sweep classifying every maximal run as literal, dgap or igap;
- the shipped and the PPL WordIET;
- a right-end elimination written from `LeanBwt/Elimination.lean:162-189`, which records kinds and the BM8
  kernel's branch outcomes;
- an independent first-return oracle (numpy). From every J row it follows LF through strip domains to the first
  thin row, and it hashes the reversed byte path with two 64-bit hashes plus the length.

Key output:

```
TOTAL x1 n=7199885 ns=21957 nodes_s=53584 nodes_p=51177 lit=13534 steps_s=84488 steps_p=70954 puts_s=50676
  puts_p=50676 final_s=26818 final_p=26818 same_final=8 steps_identity=8 s_lt=22053 s_gt=35669 s_eq=26766
  p_lt=14201 p_gt=32394 p_eq=24359 items=43914 switches=27751 lit_lt=3863 lit_gt=1613 lit_eq=8058 lit_11=5176
  rows_s=8 rows_p=8 gs_s=56524 gs_p=47480 bi_s=74661 bi_p=49067
TOTAL dev n=7199802 ns=24469 nodes_s=65321 nodes_p=67011 lit=17488 steps_s=110758 steps_p=93270 puts_s=59636
  puts_p=59636 final_s=40841 final_p=40841 same_final=8 steps_identity=8 lit_lt=6849 lit_gt=2702 lit_eq=7937
  lit_11=4197 rows_s=8 rows_p=8 gs_s=69411 gs_p=62419
```

Every inventor count is reproduced. PPL's total nodes (interior plus literal) are **-4.5% on x1 but +2.6% on
held-out** (65,321 -> 67,011). The literal steps split into lt / gt / eq kinds as 3,863 / 1,613 / 8,058 on x1.
5,176 of them (38%; 24% held-out) are the (1,1) gap/gap meetings of #3996's class.

## 2. Exactness: CHECKED, with no counterexample found

`python3 bands_ppl_check.py small` (checker effort 1.7 s):

```
SMALL blocks=5976 same_final=5976 steps_identity=5976 rows_s=5976 rows_p=5976 lit=6618 max_ratio=1.2667
  over_bound=6 worst_node_ratio= ('col172', 4, 19, 14, 15)
COUNTEREXAMPLES 0
```

`over_bound` here compares nodes without the sentinel against 3ns+3. §4.6 counts against the allocation
properly, sentinel included, and finds 118 blocks.

The 5,976 small blocks come in five parts:

- the whole exhaustive set that `T.possible` uses (`blocks.exhaustive_suite()`, 4,476 columns to length 8);
- the 40-block fixed suite;
- 600 random real BWTs with LIMIT in {1, 2, 3, 4, 16};
- 60 periodic texts at LIMIT 1-3;
- 800 random columns, whose LF is arbitrary and multi-cycle.

The 16 captures are checked separately (§1, `same_final=8 steps_identity=8 rows_s=8 rows_p=8` on each half). On
every block the full terminal lists are equal: (k0, width, d0, word) for every final node. Both arenas also
reproduce the oracle's first-return map row by row.

`python3 bands_ppl_check.py edges` shows which edge cases were exercised:

```
EDGES small blocks=5976 no_strips=660 lit_at_0=3171 lit_at_end=2715 lit_has_primary=3541 lit_w1=3887
  lit_whole=660 multi_cycle=4626 multi_cycle_with_lit=3970 lit_blocks=4839 limits= {1: 4368, 2: 837, 3: 332, 4: 125, 16: 314}
EDGES captures blocks=16 lit_at_0=16 lit_at_end=10 lit_has_primary=2 lit_w1=2256 lit_runs=31022
```

That covers block edges, the primary row inside a literal run, strip-free blocks (one literal run spanning the
block), width-1 runs, multi-cycle LF and every LIMIT.

RLE1 interaction is argued from the code, not simulated. `ret_start` (out_scratch_flat.rs:562-604) depends only
on the thin-gap boundaries and `rle_meta.first`. A thin gap is a union of dgap and literal pieces, so its
boundaries are unchanged. The bands are identical (27,235 = 27,235; 41,440 = 41,440), so RLE1 decoding,
spelling, CRC and first touch see the same input.

**Why the shipped decoder spends exactly one step per literal run.** This is an argument sketch, not a Lean
theorem. `LeanBwt/Elimination.lean:933` (`step_represents`) covers one step. The first-return lemma for the
pre-paired build is not in Lean. Write G_d = [g0, g1) for the thin gap that holds a literal run [a, b) on the
domain line, and G_i = [i0, i1) for the J gap that holds it on the image line.

- A step inserts into the top list only right after the bottom tail's top occurrence. G_d's bottom occurrence
  is in the bottom terminal, which is never the tail while interior rows remain. So nothing is ever inserted
  inside G_d's domain-line span. G_d only shrinks from the right while it is the top tail (gt steps against
  the strip images covering [b, g1)), and likewise G_i.
- Row b, if b < n, lies in a domain or an image, whose piece starts exactly at b. So the right end R stops at b
  with the two tails G_d and G_i both ending at b. Maximality at a gives g0 = a or i0 = a.
- One step of width b - a then closes the run: eq if g0 = i0 = a; lt if only g0 = a (G_d drops into the top
  terminal right after G_i); gt if only i0 = a. It emits the literal final node and changes no other node.

This is the same statement as Schur-T's Theorem A, which that record checked on 833 real blocks. Here it is
CHECKED on 5,976 small blocks and 16 captures (`steps_identity` on every block).

## 3. The STOP it repeats

- **Schur strip complement, S_lit (map/live.md:458; frontier/deltas/2026-12-23-schur-strip-complement.md:7-9)**,
  a paid-constructor STOP. Its reopen condition is "must hit the k >= 5 puts core or remove `empty_one` without an
  O(s) pass", and the delta says "Do not retry `S_lit` ... stripping in Open". PPL fails all three parts:
  - puts are invariant (50,676 = 50,676; 59,636 = 59,636);
  - the removed steps are the `empty_both` literal meetings, not `empty_one` moves;
  - it identifies them with the O(s) merged two-order walk.

  The two IETs are the same structure: dgap = A, igap = T_out, literal = S_lit. Their elimination is therefore
  the same step for step, and that record's measurements apply directly:

  | VM timings, us a block | Wikidata | distinct |
  |---|---:|---:|
  | Open build | 86.62 | |
  | Open elim | 136.66 | |
  | Schur-T elim-only | **0.8044x** (-26.73) | 0.8202x (-31.90) |
  | `sweep_contig` | 32.10 | 43.87 |
  | merge-build delta | +11.26 | +40.90 |
  | total | 1.0745x | 1.2041x |

  PPL fuses the sweep into the build walk. To win it must do the identification below 0.83x of a contiguous
  standalone sweep, and even a free identification leaves the ceiling below the bar.
- **Schur terminal coordinates (map/live.md:459)**: 0.9605 against 0.7510, with reopen condition "remove active
  meetings or joins". PPL removes the literal meetings, but only through the O(s) pass the S_lit STOP prices.
- **IND-STOP class 1, "fewer steps" (induction.md:164)**: U_E = 0.3139 x eliminate gives 5.7-7.7 corrected
  (10.25 stale) at zero cost. PPL removes 16.76% of steps (447,383 of 2,668,970), 53% of U_E.
- **#3996's open question (map/live.md:81, :467)**: "a constructor that emits the (1,1) path contractions while
  it builds the lists, for under ~6 us a block". PPL is such a constructor for one class (38% of its removed
  steps are (1,1) gap/gap). Its identification costs **~15.5 us a block** at the central price (3.3 at the
  floor), against a realistic saving of 8.6 us a block. PPL does not change the elimination schedule, so it
  falls outside the live #3996 hold's mechanism (right-end-elimination-schedule-conjugation, to 24T16:11:45Z).
- **L246 strip-without-arena-node, CONSTR + SHARE**: "the stores are the cost". PPL still writes every node and
  two links a node; its node writes fall only 4.5% on x1 and rise 2.6% held-out.
- dead-ends.tsv:251 and :240 (cited by the inventor) are consistent. PPL avoids the seal-side detection that
  :251 paid for, so it does not repeat that STOP.

## 4. Charges (PRICED unless marked)

All figures are x1 CPU ms, route 10t_direct, release 0.5.35. `python3 bands_ppl_check.py price` prints every
term.

### 4.1 S1, the removed literal steps (eliminate)

There are 447,383 removed steps over all 233 blocks (Schur-T census, 1,920.1 a block). That is 16.76% of steps;
captures-scaled it is 427,538 (16.02%). The inventor's 6.19 ns is kernel bench A's `elim_step_l2_prod`, which
predates BM8, and the stale stage price 32.666 overstates eliminate 1.33-1.80x (induction.md:20-25; map/prices.md:53).

Per removed step:

| basis | ns |
|---|---:|
| kernel A x the BM8/A ratio 0.5558-0.6116 | 3.44-3.79 |
| the stage's non-put share at the corrected eliminate 18.2-24.6 | 4.41-5.97 |
| #3996's (1,1) removal ratio (9.9 / 13.2 ns VM) on the corrected mean step | 5.11-6.91 |

The sibling check of C2 independently derives a kernel factor of 0.686 (0.61-0.766), which gives 4.25 ns. I use
**4.5 ns (range 3.4-6.0)**, which puts S1 at **2.01 (1.52-2.68)**. Optimistic: the Schur-T measured elim-only
fraction, 0.1956, applied to the corrected 24.6 gives **4.81**. That fraction includes the effect of a smaller
working set (30% fewer active nodes), so it exceeds the step share. At the stale 32.666 it gives 6.39.

**Mispredict screen** (simulated gshare; ratios only, never a time). On x1-b1 it reproduces callgrind's
kind-branch rates exactly: aw<bw 0.187 and aw>bw 0.207 Bcm a step (induction.md:71). It underestimates the
word-emptiness branches (wx==0 0.159 against 0.268; wy==0 0.08 against 0.099), so the figures below are a
screen, not a count.

- x1: the removed steps are average (0.668 mispredicts each against 0.669 a step), so no extra credit is due.
- Held-out: they are below average (0.400 against 0.627), so each removed step is worth about 0.83 ns less
  there.

Lost MLP: none. The removed steps sit on the dependent tail chain, and removing them only shortens it.

### 4.2 S2, fewer gap-type nodes (arena)

79,755 fewer on x1 (29,220 pieces against 31,627 gaps), giving **0.20** realistic and 0.33 optimistic, as the
inventor has it. **Held-out has the opposite sign**: 42,542 pieces against 40,852 gaps (+4.1%), and total nodes
are +2.6%.

### 4.3 K, identification and construction (the binding cost)

Every block must pay for the merged from/to walk, so the whole set is charged (bookkeeping rule).

| analogue | ms |
|---|---:|
| inventor: branch-free K1 + K2 | 3.33 |
| Schur-T `sweep_contig`, VM->i9 at the build ratio 0.487 | 3.64 |
| Schur-T `sweep_contig`, VM->i9 at the elim ratio 0.572-0.773 | 4.27-5.78 |
| Schur-T merge-build delta | +1.28 |
| branchy merged walk (`python3 bands_ppl_check.py walks`) | 4.03 |
| floor | 0.76 |

The branchy walk's screen: the shipped two walks take 12,688 mispredicts and the merged walk 32,748, which is
**+0.914 a strip on x1 and +1.222 held-out**. A branch-free merge is latency-bound by its select-to-load
dependence, about 6-7 cycles an item. That sits at the inventor's 1.5 ns, not the 0.5 ns floor. I use
**K = 3.6 (range 2.3-4.9)**. Its exact price is UNKNOWN until replayed, but every analogue exceeds S1's
realistic value.

### 4.4 Zero credit, zero charge

Seal, wire, assign_bottom, spelling, RLE1, CRC and first touch see identical bands and terminal order. Their
cost is unchanged, though the arena's id layout differs.

### 4.5 #3940 head 3e28f5db (retained-rank constructor)

- **K3**: absolute image starts for the merge, 0.38-0.76. The retained build holds images in k coordinates
  only, as `(base[c] + thin_before, id)` scattered by byte.
- **K4**: explicit top links, 0-0.90. They cost nothing if ids are assigned in top-list order.
- **S2 x 0.56**, because the base arena is cheaper there.
- **Production obligation**: change the held `ret_start` producer in place. The live hold forbids a second
  producer.

Net on #3940: realistic **-2.49**, ceiling 3.86.

### 4.6 Capacity and fallback (`python3 bands_ppl_check.py capacity`)

The piece bound is 1 + ns + (4ns + 1) = **5ns+2**, against the shipped allocation 3ns+3. 118 of 5,976 small
blocks exceed the shipped allocation (worst: col172, ns=4, 20 nodes against 15). No capture does (largest
0.941; Wikidata's largest block has 5,264 strips, which needs 26,322 nodes).

There are two ways to meet the bound:

- **Raise `nodes_most`.** This also changes the scratch reservations at endpoint.rs:657 and open.rs:951, and it
  moves the Narrow/Wide switch (NARROW_NODES = 65,536) from ns > 21,844 to ns > 13,106. Held-out corpora with
  more strips a block would then take the Wide links.
- **Count the pieces first**, which is another O(s) pass.

Either way this is a B5 change under the unsafe BM8 kernel (link ids below capacity). `widest` may stay
conservative (all nodes) without affecting exactness.

## 5. Net

| route | realistic | ceiling |
|---|---:|---:|
| master x1 | **-1.39** (-3.18 .. +0.58) | **4.39**; 2.2-2.3 with per-step S1 |
| master x1, stale stage price | | 5.96 |
| master x1, free identification at stale prices | | 6.72 |
| #3940 head x1 | -2.49 | 3.86 |

At the inventor's per-item prices (per 8 capture blocks):

| captures | S1 | S2 | K | net |
|---|---:|---:|---:|---:|
| x1 | 60.9 us | 6.0 us | 97.9 us | **-31.1 us** |
| dev | 64.2 us | -4.2 us | 120.0 us | **-60.0 us** |

The bar is 10.58 ms x1, so no reading of any term reaches it.

## 6. Novelty, duplicate, plausibility

- **recombination: true.** The terminal-only literal node is a new representation relative to Schur-T, which
  handled S_lit outside the IET. It removes, at no cost, the coordinate map and band merge needed to rejoin
  S_lit to the seal's input. But the operation
  is still Schur-T's S_lit deletion, with its interval-difference sweep fused into Open's two build walks. The
  claimed novelty fact (one step per literal run, nothing else) is Schur-T's Theorem A.
- **duplicate_of: none.** The pool's c1-c4 are front-end cells.
- **Plausibility 0.005.** That is the probability that a body of this shape saves 10.58 ms on x1 and held-out.
  Free identification at the stale eliminate gives at most 6.72, and held-out is worse.
- **Uncertainty 0.15.** Individual terms carry about +-50%, but no combination changes the verdict.
- **Refine hint / next action.** Do not refine it alone. Its only value is as an increment where the merged
  from/to walk is already paid. That means C2's fold (bands--2--check.md: marginal at 9.2-10.8), or a
  constructor that gets the domain/image interleave from the run records for free.

  The cheapest step that would raise or kill even that use is a replay. Drive the shipped
  `eliminate_narrow_bm8_avx2` over the PPL interior arena for the 16 captures, against the shipped arena, and
  read in-situ cycles per removed literal step:
  - below about 3.4 ns, PPL's S1 cannot pay even the branch-free walk, so drop it from compositions;
  - near 6 ns, the C2 composition's ceiling holds.

  This needs a native build, so it is for the principal's replay harness, not this checker.

## 7. Witness

All commands run from `research/explorations/paid-inversion-climb/synth/C/scripts`. The inputs are the 16
captures per `captures/MANIFEST.json`, at decoder pin 10ffe9de12b6 and #3940 head 3e28f5db. Outputs are in
`out/bands_ppl_check-*.txt`, and the effort figures are checker wall time.

| command | effort | key output |
|---|---:|---|
| `python3 bands_ppl.py` (inventor) | 3.2 s | TOTAL lines quoted in §1 |
| `python3 bands_walk.py` (inventor) | 2.2 s | TOTAL lines quoted in §1 |
| `python3 bands_ppl_check.py small` | 1.7 s | `SMALL blocks=5976 same_final=5976 steps_identity=5976 rows_s=5976 rows_p=5976 ... COUNTEREXAMPLES 0` |
| `python3 bands_ppl_check.py captures` | 4.9 s | `TOTAL x1 ... lit=13534 steps_s=84488 steps_p=70954 puts 50676/50676 same_final=8 rows_p=8 gs_s=56524 gs_p=47480`; `TOTAL dev ... lit=17488 steps_s=110758 steps_p=93270 same_final=8 rows_p=8 gs_s=69411 gs_p=62419` |
| `python3 bands_ppl_check.py edges` | 2.9 s | lines quoted in §2 |
| `python3 bands_ppl_check.py walks` | 2.0 s | `TOTAL x1 ns=21957 ship_gs=12688 ppl_gs=32748 extra/strip=0.914`; `TOTAL dev ns=24469 ship_gs=8847 ppl_gs=38751 extra/strip=1.222` |
| `python3 bands_ppl_check.py capacity` | 3 s | `CAPACITY small blocks=5976 over_3ns+3=118 worst=(1.333, ('col172', 4, 20, 15, 22))`; captures max ratio 0.941 |
| `python3 bands_ppl_check.py price` | <1 s | `NET master x1: realistic -1.39 (range -3.18 .. 0.58); ceiling 4.39; stale-price ceiling 5.96; zero-identification stale upper bound 6.72`; `NET realistic -2.49, ceiling 3.86` (#3940) |

The source reads behind §4.5 and §4.6:

- `git show 3e28f5db:Cargo.toml` (lines 57-69 and 100-104);
- `git show 3e28f5db:src/placed/contiguous.rs` (lines 145-150);
- `git show 3e28f5db:src/runs/ranks.rs` (line 58, `try_front`);
- `src/open/endpoint.rs:79,630-640`.
