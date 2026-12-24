# C/b seed-words-rankcut-level-composition, candidate 1 check: FCLW2 (`fclw2-forest-compressed-lane-walk`)

Independent adversarial checker of one candidate from `b-seed-words-rankcut-level-composition.md` (C2). Climb C/b of
`explore--paid-inversion-climb`. Build-free: Python 3 and numpy on the shared captures, nothing compiled. Pins:
decoder origin/master `10ffe9de12b6` (shipped source `/home/user/scratch/pic/base/src`), captures per
`../../captures/MANIFEST.json`. The evidence classes PROVED / PRICED / UNKNOWN are kept apart. Search effort is kept
separate from charged decoder CPU (section 7), and no body has a wall time.

## Verdict

**STOP as a body; it adds nothing to a composition at checked prices.** Plausibility 0.03, uncertainty 0.4.

- **Counts and arithmetic hold.** An independent implementation reproduces every count exactly, and the inventor's
  charge reproduces term by term (floor 17.87, realistic 39.39, ceiling 27.31, saving -0.60 / +2.60 / +5.80).
- **Band values are exact wherever the body terminates.** That covers 16/16 captures, row by row against an LF-only
  oracle, with band boundaries equal to the shipped elimination replay. It also covers 2,708/2,708 exhaustive small
  blocks with no cycle.
- **The stated fallback is incomplete.** The rule is "m = 0 or a cycle met by R3's stack". But 186 of the 4,476
  exhaustive small blocks have a kid-forest cycle on an acyclic strip forest, and so do the exactly periodic LIMIT-16
  blocks `ab` x 4000 and `abc` x 3000. On these, R5b's parent-first composition never terminates; the inventor's own
  `rlc_fclw2.run` hangs (witness below). The repair is cheap: a three-colour mark in R5b, plus a W* cap and a spiral
  rule.
- **The realistic saving does not survive charging.** The inventor's +2.6 ms x1 omits about 5.1 ms of charges:
  - setup mispredicts 1.31;
  - setup instructions and L2 overflow 1.17;
  - the interleave of literal and walked bands 0.74;
  - lane state held in memory 0.72;
  - copies and cycle marks 0.50;
  - walk-control mispredicts 0.42;
  - guards 0.20.

  Net of a 1.08 ms credit in its favour (the seal's top-list chase), the realistic cost rises 3.97 ms. My own
  charge gives a realistic saving of **-1.38 ms x1** (range -4.58 to +1.82). Held-out it is **-4.2 ns a strip (-5.9%), -3.16 ms
  x1-equivalent**.
- **The ceiling is above the bar, but the walk is not where the money is.** The ceiling stays at 27.3 (21.6 without
  crediting the seal content at a 3 ns-a-band floor). Even with a free walk (R6-R8 = 0), the checked body costs 33.3
  ms against the 31.4 needed at mid.
- **Work moves rather than disappears.** The static setup plus bookkeeping (R1-R5b, R10, R11) is 24.1 ms checked (20.4
  inventor), 2.45x the arena it replaces. It consumes what the 0.54x walk compression saves.

## 1. Counts: reproduced exactly (independent code)

`fclw2_adv.py captures` shares no code with `rlc_census.py`, `rlc_fclw*.py` or `rlc_fclw2.py`. It finds containment
by searchsorted on partition-A cell starts, lays the local space out in IMAGE order (the inventor's is in L order), and
marks both forests with three colours.

| quantity | inventor x1 | checker x1 | inventor held-out | checker held-out |
|---|---:|---:|---:|---:|
| locates (iterations) | 45,807 | 45,807 | 56,147 | 56,147 |
| jumps | 48,343 | 48,343 | 60,104 | 60,104 |
| segments / splits | 12,259 / 2,638 | 12,259 / 2,638 | 20,735 / 5,017 | 20,735 / 5,017 |
| entries / literal J pieces | 9,512 / 13,939 | 9,512 / 13,939 | 15,763 / 18,085 | 15,763 / 18,085 |
| kids / domain kids / kid roots | 15,247 / 8,616 / 1,612 | 15,247 / 8,616 / 1,612 | 20,228 / 9,992 / 2,118 | same |
| cells / roots a strip | 1.757 / 0.190 | 1.758 / 0.190 | 1.889 / 0.240 | 1.889 / 0.240 |
| W* bytes, max kid depth | 75,151, 22 | 75,151, 22 | 63,322, 17 | same |
| jump word bytes, W* > 32 B | 272,553, 0.52% | 272,553, 0.52% | 278,381, 0.20% | same |
| strips meeting an unfinished parent | 17.8% | 17.76% | | 15.3% |
| shipped steps (replay) / production | 84,488 | 84,488 = 84,488 | 110,758 | 110,758 |
| bands / production | 27,235 | 27,235 = 27,235 | 41,440 | 41,440 |
| inline / LONG bands vs production `bands_short` / `bands_long` | | 9,609 = 9,609 / 3,687 = 3,687 | | 18,695 / 4,660 |
| local space share of n | 30.6% | 30.6% | 30.0% | 30.0% |

New counts the inventor did not report:
- band word bytes the seal must read: 344,231 x1 (LONG 303,242), 360,945 held-out;
- split-continuation copies 36,796 B x1 (1.68 B a strip; the inventor's lanes script gives 0.74), 42,469 held-out;
- pieces cut at splits 6,422 x1 (2.43 a split), 12,609 held-out.

Branch-outcome fractions that the charge needs (x1 / held-out):
- non-inside images: 19.0% / 24.0%;
- literal J pieces: 59.4% / 53.4%;
- thin kids: 43.5% / 50.6%;
- straddling domain kids: 18.7% / 21.2%.

## 2. Exactness search

**Captures, 16/16 exact (`fclw2_adv.py captures`).** Two independent references, plus the production band classes:
- Every band row (k, d, word) equals the first return of LF to a thin row. LF is computed from L alone (stable
  argsort), with no tour, walk, pos or text array. Word lengths and two 64-bit polynomial hashes are compared.
- Every band boundary and word (k0, len, word) equals the shipped elimination replay `ind_elimsim.py` after the seal's
  F-bucket split. That replay equals `block-costs.tsv` on the 8 x1 blocks.
- Inline and LONG band classes equal production's.

This also covers:
- the primary row, which is thin, cut at p;
- LIMIT-16 cuts on both sides of p;
- F-bucket starts;
- the first and last rows.

The captures contain no self-overlapping strip, and the widest strip is 24,979-29,665 rows (below the shipped
`CERTIFIED_WIDTH` 32,768).

**Exhaustive small suite** (`fclw2_adv.py small`; #4010's `blocks.exhaustive_suite`, 4,476 blocks at LIMIT 1 and 2,
compared with the DSL reference seal's `Bands`): `blocks 4476, ok 2708, mismatch 0, cyc_strip 1582, cyc_kid 186,
multi_cycle 3769, multi_cycle_ok 2001`.
- Where neither forest has a cycle, FCLW2 equals the reference on every block, including 2,001 multi-cycle (periodic)
  LF permutations.
- A corruption control (one byte appended to one band word) gives 1,491 mismatches, so the comparison
  discriminates.
- **Counterexample to the stated fallback.** 186 blocks have a kid-forest cycle while the strip forest is acyclic, so
  R3's stack finds nothing. The first is `bin_n4_p0_l1`:
  - L = [1, 1, 0, 0], p = 0, LIMIT 1;
  - strips [1,2) -> [3,4) and [2,4) -> [0,2); rows 1 and 3 form a thin-free LF 2-cycle;
  - the domain kid local [1,2) maps into itself.

  `fclw2_adv_hang.py 8` runs the inventor's unchanged `rlc_fclw2.run` on it: `WATCHDOG: rlc_fclw2.run still running
  after 8 s; innermost frame run line 65; len(path) = 34141348, x = 1, p2 = [-2, 1]`. Its forest step finished; its
  R5b loop does not terminate.

**Synthetic LIMIT-16 blocks** (`fclw2_adv.py synth`; cyclic BWT by prefix doubling, strips as `derive.py` makes them):
- Exactly periodic `ab` x 4000 and `abc` x 3000 (4,000 / 3,000 LF cycles, m = 1): **kid-forest cycle with an acyclic
  strip forest.** This is a valid bzip2 block (a file that repeats a short pattern), so R3-only detection hangs the
  decoder on real input.
- `random-300` x 30 exactly periodic (30 cycles, no forest cycle): exact rows, same bounds as the replay.
- Spirals, where the kid forest compresses nothing (FCLW2 locates against shipped steps):
  - `ab` x 4000 + tail: 4,000 against 4,003;
  - `(ab)^2000 c (ab)^2000 d`: 2,000 against 2,003;
  - RLE1-like `aaaa\xfb` x 2000: **4,001 against 2,009 (1.99x)**;
  - `abcabd` x 1000: 1,001 against 1,009.

  All are exact. The shipped spiral path (`widest > 32,768`, `eliminate::<true>` by `power`) has no FCLW2
  counterpart, so the body needs a spiral fallback rule.
- **W* growth** (`fclw2_adv_wstar.py`, a near-periodic base P repeated R times plus a tail). P = 2000, R = 100 over 16
  letters gives W* 218,564 B for 1,885 strips (115.9 B a strip against 3.42 on Wikidata), W* max 2,000 B and kid
  depth 212. W* can exceed the 32 B-slot design and grows as kids x period, so it needs variable-length storage, a cap
  and a fallback (the shipped tape has `FLAT_SPACE` 512 KiB).

**RLE1, `rle_meta` and the dictionary.** R9 must run the seal's own loop in k order. The seal deduplicates LONG words
by content through a 1,024-slot direct-mapped table that overwrites (`out_scratch_flat.rs:790`, in `induced_out_scratch_flat_with` :487), not by handle as
the inventor writes. Dedup, and the code numbering (`code = lens.len()`), are therefore order-dependent. FCLW2 is exact
only if R10 restores k order before R9, as the inventor's design does. Given identical bands in identical order,
`raw_mass`, `suffix_bands`, `interior_bands` and `ret_start` follow, so they were not checked separately.

**Semantics class.**
- PROVED: the translation and first-return lemmas the inventor cites (`LeanBwt/BWT.lean:140`;
  `LeanBwt/FirstReturn.lean:116, :161, :180`).
- Argued, not Lean-proved: acyclicity under single-cycle LF with m > 0, for both forests. The same LF^k(D) = D
  argument covers a kid cycle.
- Checked exhaustively: band values on every input where neither forest has a cycle.
- Required repair: detect cycles in R5b as well as R3; cap W*; add a spiral rule.

## 3. STOPs it repeats (map/stops-*.md)

- **L167** (stops-b.md:489): delimiter returns from an eager containment forest or an on-demand parent-rank memo.
  Binding **CONSTRUCTION** (resolver memo plus rank containment). FCLW2 is an eager containment forest with rank
  containment and memoised composed jumps, applied to strips. Its construction is priced, and it is exactly where the
  saving goes: setup 11.7 plus bookkeeping 12.4 ms checked, against arena 9.8. The binding cost is not removed.
- **L282 / #4010** (stops-c.md:374), binding **MISP**. FCLW2's walk control is about 0.33 mispredicts a locate (one
  at each segment end, one at each split). That is fewer than the 2.57x of nested composition. But the static passes
  add data-dependent branches off the chain that the inventor did not charge:
  - classification (19% / 24% minority outcome);
  - literal or entry (41% / 47%);
  - kid kind (44% / 49%);
  - kid containment (19% / 21%).

  Their minority outcomes total about 0.72M x1 (143k + 289k + 228k + 55k), which is 2.6 ms if every one
  mispredicts. Section 4 charges half: 1.31 ms (R2 0.26, R4 0.53, R5 0.42, R5b 0.10). They can be predicated, and
  stops-c lesson 2 says predication pays off-chain, so this is a priced cost rather than a binding one.
- **L246** ("the stores are the cost", arena-free <= 2.2 ms). FCLW2 writes more setup state than the arena: cells,
  28 MB x1 of global rank lines, forest state, kids, kid forest and J slots. Consistent with L246.
- **stops-c lessons 5 and 7** (construction exceeds the work deleted; work moves). Static relation of the domain
  order to the image order (R2 + R3 + R5 + R5b, 13.96 ms checked) plus the walk (10.06) is 24.0 ms, against the 21.4
  mid eliminate it replaces.
- L4 (step floor; typed operations about 3.0M x1, more than the shipped steps), L13 (random accesses <= m: satisfied),
  L16 (no joins), and theory C3 strip towers (FCLW2's first level generalises it) are consistent and not violated.

## 4. Charges (PRICED; `fclw2_adv_price.py`)

Units are x1 CPU ms, 10t_direct, 0.5.35. The replaced total, arena 9.819 + eliminate 18.2 / 21.4 / 24.6 + seal
10.766, is 38.79 / 41.99 / 45.19. Arena and seal are stale VM shares of the i9 induction bracket (open.rs:1123).
Image order is outside that bracket (open.rs:1046-1121, credited to pass1), so FCLW2 pays nothing extra for
consuming it. Prices: `rand_hop_mlp_open_l2` 1.33, `branch_miss` 3.65 and `word_copy_le32_avx2` 0.72 come from the
atlas; every other unit price is the inventor's stated assumption unless marked.

| item | inventor floor / realistic | checker realistic | checker addition (derivation) |
|---|---:|---:|---|
| R1 cells, global rank, bases | 1.33 / 3.49 | 3.49 | none |
| R2 image classification | 2.01 / 2.64 | 3.51 | instructions beyond the 2 hops 755k x 0.8; minority outcome 143k x 3.65 x 0.5 |
| R3 ForestState | 1.38 / 4.09 | 4.43 | half a 32 B fw copy and the cycle mark: 755k x 0.46 |
| R4 J pieces + entry start | 2.28 / 3.49 | 4.59 | L2 share past 256 KiB 713k x 0.8; literal or entry 713k x 0.406 x 3.65 x 0.5 |
| R5 RootLocal kids + local rank | 0.76 / 2.27 | 2.68 | kid kind 524k x 0.435 x 3.65 x 0.5 |
| R5b KidForest | 1.33 / 3.08 | 3.34 | containment branch 55k x 3.65 x 0.5; half a W* copy, cycle mark 296k x 0.51 |
| R6 walk iterations | 3.85 / 5.50 | 6.22 | 4.3 ns an iteration (judgment: memory-held lane state 0.4-0.7 ns a hop, L275) |
| R7 walk control | 1.20 / 3.12 | 3.54 | lane-interleave mispredicts 373k x 0.2 x 3.65; split-piece kind 195k x 0.4 x 3.65 x 0.5 |
| R8 lane drain | 0 / 0.30 | 0.30 | none |
| R9 emission (seal content) | 3.34 / 10.08 | **9.00** | **in FCLW2's favour.** The seal share holds two list walks over the 816,102 final nodes, both after the elimination bracket (`stats.steps = steps` :683). The inventor credits one, `assign_bottom`'s bottom-list walk (:702-705, :1444). The checker also credits the seal loop's top-list chase (`id = L::next(live, id, 0)`, :860; 816,102 x 1.33 = -1.09), which R10's k-order index replaces and pays for |
| R10 k-order index | 0.40 / 1.22 | 1.96 | interleave of 424k literal bands with 404k walked bands, per J slot: 713k x (1 + 0.2 x 3.65) x 0.6 |
| R11 ret_start (master) | 0 / 0.10 | 0.10 | none |
| guards | none | 0.20 | m = 0; R3 and R5b cycle marks; W* cap; lane-buffer bound; widest > 32,768 (755k x 0.27) |
| **total** | **17.87 / 39.39** | **43.36** | +3.97 |

- **Ceiling** (floors, high replaced price). The inventor's 27.31 reproduces, and the checker's is 27.26. It includes
  a seal rewrite at a 3.0 ns-a-band floor that the shipped path could adopt equally. With R9 at the shipped seal's
  content the ceiling is 21.6. Either way it is above the bar.
- **Realistic saving, x1.** Inventor -0.60 / **+2.60** / +5.80; checker -4.58 / **-1.38** / +1.82.
- **Held-out per strip.** Shipped at mid is 13.0 + 4.527 x 8.0 + 1.694 x 13.0 = 71.2 ns. The inventor's x1
  terms at the checker's held-out counts give 68.7 ns (+2.5 ns, +3.6%, +1.92 ms x1-equivalent). With the inventor's
  separate first-hop term (0.9 ns, entries x 1.33) it is 69.6 ns; the inventor wrote 69.3 ns (+1.9 ns, +1.4 ms). The
  checker's terms give 75.4 ns, counting entry starts inside R4 as the x1 charge does: **-4.2 ns, -5.9%, -3.16 ms
  x1-equivalent**. The held-out ceiling is 46.2 ns a strip (34.9 ms x1-equivalent).
- **Where the money is.** Setup (R1 + R2 + R4 + R11) 11.69, bookkeeping (R3 + R5 + R5b + R10) 12.41, walk
  (R6 + R7 + R8) 10.06, emission 9.00, guards 0.20. With a free walk the body costs 33.30: a saving of 8.69 at mid and
  11.89 at high. The novel part, the compressed walk, cannot carry the bar alone at mid. To clear it, setup plus
  bookkeeping would need to fall from 24.1 to 12-15 ms.
- **#3940 head (3e28f5db).** If its construction change takes the arena to about 5.5 ms, as the inventor assumes
  (unverified here), the checked saving there is about -5.7.
- **Hold note.** R11 recomputes `ret_start` on master. To respect the live hold, take it from 3e28f5db, or keep the
  shipped loop unchanged; it should not be a new producer.

## 5. Novelty, duplicate, plausibility, refinement

- **recombination: false.** RootLocal (a first-return translation-piece table to the root images) and KidForest (a
  second static compression) are new representations, defined from reference artefacts and registered in types.md.
  But the lineage is close:
  - level 1 is #4010's nested composition (L282) made static;
  - the containment forest with rank containment and memoised jumps is L167's mechanism.

  The cost fact it names (0.542x / 0.507x locate-iterations against shipped steps) is real and reproduced. It does not
  make the body cheaper, because the static setup costs what the walk saves.
- **duplicate_of: none.** The pool's b1-b5 are a traffic bound, a rope join, a FoldedStream merge, Huffman
  co-scheduling and MTF co-scheduling. `synth/RANK.md` does not exist; the other instance's bands cell (INV1/bands.md)
  does not reopen nested composition.
- **Plausibility 0.03.** That is the probability that a body of this shape saves at least 10.58 ms on x1 AND
  held-out. It needs R1-R10 at or below 31.4 ms (mid), 28% under the checked 43.4, while the seal content stays at
  its shipped price. The held-out regime is worse. **Uncertainty 0.4**: about +-6 ms on the realistic saving, whose
  sign is uncertain, but no reading reaches the bar except floors throughout at the high eliminate price.
- **refine_hint.** Do not build R3-R8 natively; the walk is not the lever. If FCLW2 is revisited, attack the static
  setup:
  - one branch-free merge of the strips in from order against `image_order` and the F-bucket starts, emitting
    classification, roots, J pieces and kid cuts with no global rank structure (28 MB x1 of lines);
  - price it build-free on the captures (merge events and branch outcomes);
  - keep FCLW2 only if setup plus bookkeeping (checked 24.1 ms) comes to 12-15 ms or less.
- **Next action (cheapest raise-or-kill).** Count the events of that fused merge on the 16 captures and charge them
  at a branch-free merge price (2.5-3.5 ns an event). If that alone exceeds about 6 ms x1, FCLW2 is dead for good. In
  any revisit, repair the fallback (cycle marks in R5b, W* cap, spiral rule) before reuse.

## 6. Holds

No live hold covers arena, eliminate or seal. FCLW2 reads Strips and `image_order` and draws no budget from Pass 1 or
the run records. On master, R11 recomputes `ret_start`; per the program-retained-ranks hold (map/live.md:434) it should
draw on 3e28f5db or keep the shipped loop rather than add a producer.

## 7. Witness and reproduction

Run from `synth/C/scripts/` (Python 3 + numpy; captures per `../../../captures/MANIFEST.json`; decoder pin
`10ffe9de12b6`).

| command | run time | writes | key output |
|---|---:|---|---|
| `python3 fclw2_adv.py captures` | 3.1 s | out/fclw2_adv_captures.{json,txt} | x1: locates 45,807, jumps 48,343, segments 12,259, splits 2,638, bands 27,235 = production, inline 9,609 = 9,609, LONG 3,687 = 3,687; dev: locates 56,147, jumps 60,104; `exact rows True same band bounds as shipped replay True` (x1 and dev) |
| `python3 fclw2_adv.py small` | 0.7 s | out/fclw2_adv_small.{json,txt} | `blocks 4476, ok 2708, mismatch 0, cyc_strip 1582, cyc_kid 186, cyc_kid_without_strip 186, multi_cycle_ok 2001`; first kid-only cycle `bin_n4_p0_l1` |
| `python3 fclw2_adv_hang.py 8` | 8 s (watchdog) | - | inventor's `rlc_fclw2.run`: `still running after 8 s ... line 65; len(path) = 34141348, x = 1, p2 = [-2, 1]` |
| `python3 fclw2_adv.py synth` | 0.4 s | out/fclw2_adv_synth.txt | `ab` x 4000 and `abc` x 3000: kid-forest cycle; RLE1-like locates 4,001 against shipped steps 2,009; all non-cyclic cases exact |
| `python3 fclw2_adv_wstar.py` | 7.3 s | out/fclw2_adv_wstar.txt | P = 2000, R = 100: W* 218,564 B (115.9 a strip), max 2,000 B, kid depth 212, exact |
| `python3 fclw2_adv_price.py` | <1 s | out/fclw2_adv_price.json | inventor 17.87 / 39.39, ceiling 27.31, saving +2.60; checker 17.93 / 43.36, ceiling 27.26 (21.6 without the R9 floor), saving -4.58 / -1.38 / +1.82; held-out -4.2 ns a strip, -3.16 ms x1-equivalent |

Search effort, separate from charged CPU: about 21 s of script time in total. The corruption control
(1,491 mismatches) was run inline and its output is not kept; rerun `small` after any such test, because it rewrites
`out/fclw2_adv_small.json`. Nothing was compiled, no wall time was taken, and no frontier command was run.
