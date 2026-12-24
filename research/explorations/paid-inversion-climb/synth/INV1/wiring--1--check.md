# Check 1 of cell `wiring`, W2 `AliasedLinks` (key `W2-aliased-links`)

This is an independent adversarial check of W2 in [wiring.md](wiring.md) (lines 105-200): the Links tail placed over
the Syms and Runs scratch, which the inventor takes to be dead. The check is build-free. It uses Python 3 and numpy
on the 16 shared captures, the pinned source read as text (shipped `10ffe9de12b6`, and #3940's head `3e28f5db` through
`git show`), `research/cost-map/results/{block-costs.tsv,i9-stage-counters.json}`, and E1's cache model, imported
unchanged. The checker's code imports nothing from the inventor's scripts.

## Verdict: STOP. The stated body is refuted: it is neither exact nor memory safe

| | inventor | checker |
|---|--:|--:|
| exactness | UNKNOWN (audit pending) | **REFUTED**: Runs are read after wiring on every Program-route refusal (section 2) |
| ceiling, ms x1 | 6.76 | **6.34**, from the best exact repair (V2, master). It reaches 10.2-11.9 only on an unsupported model reading (section 5). On #3940 it is 4.63, and ≤ 8.91 even on that reading |
| realistic, ms x1 | 2.32 | **2.15** for V2 on master, using the inventor's own factors; L194's in-situ price gives 2.10 for the same lines. On #3940 it is 1.59 |
| composed with M3 | 11.64 | **9.51** on the only stack that carries M3 (#3940 + #3925); master has no M3 |
| plausibility (x1 and held-out) | 0.15 (composed) | **0.02** |
| novelty | new representation | new representation, but from the known overlay family (A6b edges-overlay, OSF); not a recombination; no pool duplicate |

The counts reproduce exactly. The inventor's cov256 is 0.7552 (x1) and 0.7135 (distinct), and its ceiling and
realistic arithmetic (6.76 and 2.32) also reproduce. Three of its premises are wrong, however:

1. **Runs are refusal insurance through capture and chase, not dead after Pass 1.** On master, `try_program` builds
   the whole construction, wiring included, and only then captures. A capture refusal falls through to the record
   fallback, which reads `s.runs`. The inventor's claim that the Pass 1 refusal fallback "regenerates runs from
   symbols" is wrong at this pin: it reads the records, and so does the capture refusal.
2. **The stated body would feed Links words to the unchecked AVX2 fill.** It writes Links over the records behind
   the `Runs` API, so `trusted` stays set, and the trusted kernel would store out of bounds: by at least 0.7 MB to
   41.0 MB on 16 of 16 captures.
3. **On #3940 the dead region mostly does not exist.** There are no records, and the symbols are the ranks path's
   refusal insurance through wiring.

## Witness (from `research/explorations/paid-inversion-climb/synth/C/scripts/`; nothing built or fetched)

```sh
python3 wire_alias_check.py  > out/wire_alias_check.txt    # parts A-E, a few seconds; md5 d92fae87bc70266c8057c10505b43b97
python3 wire_alias_relief.py > out/wire_alias_relief.txt   # E1's L3 model, 3 policies x 3 seeds, about 3 minutes; md5 37b0bb2f2a14054ca48e75c170f1f02c
```

- **Inputs:**
  - the 16 captures through `captures/load.py` (MANIFEST pins)
  - `research/cost-map/results/block-costs.tsv`: 233 x1 Open blocks, asserted totals m 26,567,581, strips 755,021,
    syms 24,970,771, runs 16,320,934
  - `research/cost-map/results/i9-stage-counters.json` (default build, v0.5.33): the wiring stage on 10t_direct and
    10t_stream
  - `synth/C/scripts/out/l3evict_price.json`: E1's per-policy calibration
  - `synth/C/scripts/l3evict_sim.py`: E1's model, unchanged
  - the source at `/home/user/scratch/pic/base/src` (10ffe9de12b6) and `git show 3e28f5db:` (#3940)
- **Part A is 17 source guards.** Each is a regular expression over the pinned text, and a guard that fails stops
  the script. All 17 pass.

## 1. Reproduction (PRICED counts)

| quantity | inventor | checker | note |
|---|--:|--:|---|
| m, strips, init nodes, huff syms, mtf runs on the 8 x1 captures | | exact against block-costs.tsv on 8/8 | nsym is the capture's symbols less the implicit EOB |
| cov256, x1 / distinct | 0.7552 / 0.7135 | **0.7552 / 0.7135** | reproduced with the inventor's own hot formula |
| tail / Links, x1 / distinct | 0.5400 / 0.6303 | 0.5400 / 0.6303 as defined; **true 0.7309 / 0.7860** | see below |
| true tail, 233 x1 blocks | | **65.3 MB = 0.6148 of 106.3 MB Links**; Syms 25.0 MB, Runs 32.6 MB | |
| safe256 (strips below X) | 16/16 | 16/16 on the captures; max ns 5,264 on the 233 blocks, against X/12 = 21,845 | `Cap::NONE` has no strip cap (`open.rs:2230-2232`), so this is data, not a bound |
| wiring backend excess, direct - stream | +7.63 ms x1 | +7.63 ms x1 | the same counters |
| ceiling / realistic | 6.76 / 2.32 | 6.76 / 2.32 from the inventor's inputs | |

**The hot region is overstated.** The inventor's formula takes the tail to start at 4(4ns + 8(nodes+1)) bytes, so it
charges 8 u32 a node. On the OSF route a Narrow node is 4 u32 (`open/endpoint.rs:35`), and the arena starts right
after the 4ns-word header (`open/endpoint/out_scratch_flat.rs:513-519`). There is no rule region in edges. The true
hot region is therefore 16ns + 16(nodes + 1) bytes, and the tail that wiring first touches is larger than stated: 0.6148
of Links on the population, not 0.54.

## 2. Exactness: refuted (the counterexample)

**The readers after wiring, on master `10ffe9de12b6`.**
- `placed/contiguous.rs:150-156`: blocks with n ≥ 65,536 call `try_program(&s.runs, ...)`.
- `open.rs:3580-3612`: `try_program` runs `construct_capped`, which covers Pass 1, the refusal at `:729`,
  `finish` and wiring. Only after that does it call `plan.capture`.
- Capture can still refuse after wiring (`open/out_tail_tour/program.rs`):
  - `:60`, the test arm `witness::BYPASS`
  - `:63-73`, size bounds
  - `:76`, `edited_length` declines, including the 4,096-hit RLE1 limit (`open/interval_rle.rs:372,542,564,581`)
  - `:82`, `end > 2n`
  - `:84` and `:113-124`, record and `chase_pages` refusals, including multi-cycle and periodic blocks (oracles.md E3)
- Each of these returns `None`, and `plan()` falls through to `invert_and_unrle_runs(&s.runs, ...)`
  (`contiguous.rs:168`). That rebuilds from `r.records()` (`open.rs:2671-2694`). Its NotHandled arm,
  `invert_runs(&s.runs, ...)` (`:185`), reaches `runs::fill`.
- `runs.rs:1853`: when `r.trusted && n == r.len`, `fill` takes `fill_avx2_trusted` (`runs.rs:1967-1994`).
  - That kernel stores 8 lanes at `out.add(q)`, where `q` is the running sum of the records' `len` fields. Its
    only bound is the records' tiling of [0, n).
  - `trusted` is cleared only by mutation through the `Runs` API (`runs.rs:1855-1858`). Links stores through
    `edges` do not clear it.

**What the stated layout feeds that kernel.** Part E puts Runs at X + nsym, 64-B aligned. A record that wiring has
overwritten holds a 16-bit half of a Links word, `code << bits | succ`, with bits ≥ 17 on every block, so its low
byte is the record's `len`. On a low half that byte is exactly `succ & 0xff`. On a high half it is at least
`succ >> 16`, because OR-ing in the code bits can only raise it. That gives a lower bound on the store cursor.

| capture | records | overwritten by wiring | with len outside 1..127 (at least) | stores past `tt`'s n + 8 u32 |
|---|--:|--:|--:|--:|
| x1-b1 | 56,386 | 3,780 | 1,903 | ≥ 0.7 MB |
| x1-b51 | 117,560 | 117,560 | 46,844 | ≥ 26.5 MB |
| x1-b270 | 185,251 | 167,562 | 67,946 | ≥ 41.0 MB |
| x1, all 8 | | 77.2% of records | | 0.7 to 41.0 MB, 8/8 |
| distinct, all 8 | | 99.8% of records | | 21.3 to 31.9 MB, 8/8 |

**When it happens.**
- **In tests, always.** Under `witness::BYPASS` every Program-route block takes this path.
- **In production, rarely but surely.**
  - L267 (`map/stops-c.md:757-760`) counted 12 declined captures in 9,849 full blocks of a whole dump.
  - L269 (`:766-769`) names blocks with more than 4,096 RLE1 counts that capture refuses.
  - At L267's rate, a held-out set of 1,000 blocks expects 1.2 such refusals, so P(≥1) = 0.70. Each one is an
    out-of-bounds write or a rejected valid stream.
- **Not on small blocks.** Blocks with n < 65,536 never take the Program route, so exhaustive small blocks
  (`T.possible`) cannot exercise the alias. The counterexample class is n ≥ 65,536 with a refusal after wiring.

**The other arms named in the task.**
- The primary row is checked before construction (`contiguous.rs:146`).
- The LIMIT cut and the cap refusal at `open.rs:729` come before wiring, so the records are still intact there.

**Rust aliasing.** `records: &[u16]` is a live argument of `construct_capped` (`open.rs:698`) and of `finish`
(`:738`, `:880`) for the whole call, and wiring writes `edges` inside that call. Under Rust's aliasing protectors,
writing over memory a live shared argument covers is undefined behaviour, even if nothing reads it again. Any exact
repair must end the records borrow at Pass 1 (a signature change in `src/open.rs`) and needs B5.

**On #3940 (`3e28f5db`).**
- The ranks front writes no records (`src/runs/ranks.rs:6-7`).
- A `try_program_ranks` refusal re-runs `runs::front_compact(&b, ...)` on the symbols (`contiguous.rs:150, 169`),
  and "the shipped front and first pass decide from the untouched symbols" (`ranks.rs:10`).
- So on #3940 the Syms are live through wiring and capture, and the Runs region is not filled on accepted blocks.

## 3. Exact repairs and their prices

Coverage is the overlap with the true tail [16ns + 16(nodes + 1), 4m). X is the best fixed offset on the 233
blocks, searched from 0 to 1 MiB in 8 KiB steps. V0 keeps the stated X = 256 KiB. The prices use the inventor's
model:
- ceiling = (covered + arena share) x 7.63
- realistic = 0.5 x covered x 7.63 x 0.7

| variant | dead region placed in the tail | exact? | X | covered: 233 blocks / x1 caps / distinct | ceiling | realistic |
|---|---|---|--:|---|--:|--:|
| V0 (stated) | Syms + Runs | **no** (section 2) | 256K | 0.645 / 0.654 / 0.661 | (4.93) | (1.72) |
| V1, master | Syms, plus the lit/one bitmaps | yes, by liveness: Syms are dead after `front_compact` on master | 224K | 0.469 / 0.388 / 0.351 | 3.61 | 1.25 |
| V2, master | Syms + Runs, Runs consumed (`trusted` cleared), re-decode rescue on a refusal after wiring, strip bound for `Cap::NONE` | yes, if built so; B5 | 184K | 0.804 (+0.027 arena) / 0.716 / 0.653 | **6.34** | **2.15** |
| V3, #3940 as is | lit/one bitmaps + `ranks.strips` | yes | 248K | 0.232 / 0.159 / 0.126 | 1.78 | 0.62 |
| V4, #3940 | Syms + bitmaps + strips, with the same re-decode rescue | yes, if built so; B5 | 200K | 0.595 (+0.012) / 0.460 / 0.407 | 4.63 | 1.59 |

**Composition.** M3 (#3925, ≈4.88 ms x1) ships only inside #3940's composed stack (`map/live.md:347, 556`). That
stack is the baseline any candidate touching Pass 1 or wiring must be timed against. On it, W2 is V4: 4.63 + 4.88 =
9.51 < 10.58. M3 is already part of that baseline, so W2's own marginal there is 4.63. The inventor's 11.64 adds M3
to the stated master body, and no real stack carries that combination.

## 4. Costs the inventor did not charge

- **The re-decode rescue (V2, V4), PRICED.** A refusal after wiring must decode Huffman and MTF again into separate
  buffers. That costs about 0.32 ms x1 a refused block (scan+huffman 41.586/233 plus mtf 32.537/233). The expected
  cost is about 0.09 ms x1 on the 233 blocks and about 0.4 ms on a 1,000-block held-out set at L267's rate.
- **Clearing `trusted` and the `Cap::NONE` strip bound, PRICED.** One store a block, and one compare a strip that is
  always predicted. About 0.
- **Restructuring and B5, not CPU.** The work is:
  - typed u8 and u16 views inside a u32 allocation (L45: safe Rust cannot reinterpret)
  - the records borrow ended at Pass 1
  - edges never reallocated while aliased. Edges keeps its length (`open.rs:1304-1308`), and the one-time reserve
    must cover X + 900,001 + 2 R_max.
  - The files are `src/open.rs` and `src/placed/contiguous.rs`. These are the unheld open card
    `hot-loop-chain-wiring` and the #3940 hold's MTF → Pass 1 scratch, so a handoff must say so.
- **Attribution of the 7.63 ms, UNKNOWN.** This is the wiring stage's backend-bound difference between 10t_direct and
  10t_stream.
  - The two routes differ in structure: 10 decoders, against 8 workers plus a scanner and a feeder.
  - The direct route runs the AA-collecting kernel, which reads and pushes AA bands for `Program::capture`.
  - The E1 check found 4.84 ms x1 of extra retired instructions in the route excess, and E1 itself excluded wiring's
    route gap as a confound (`synth/C/b-seed-sys-output-l3-evict.md:208`;
    `b-seed-sys-output-l3-evict--1--check.md:22-26`).
  - Spread over the 1.02 M true-tail lines x1, the excess is 7.5 ns a line. That is consistent with DRAM RFO at
    10-13-way MLP, but no measurement separates the two.
- **Held-out, UNKNOWN stall.** On the distinct captures V2 covers 0.485 B a byte of output, 1.87x x1; V4 covers 1.58x.
  The held-out call also costs more per byte (m/n 0.2247 against 0.1267), and its wiring excess has never been
  measured. The relative saving may be similar to x1's. Neither variant is shown above 3% of a held-out call.
- **Realisation, the calibration rule.** For the one calibrated point (#3940), a checked estimate of 21.0 realised
  14.1 on x4 and 4.6 held out (`vocab/prices.md:160-161`).

## 5. The relief the inventor left uncredited (UNKNOWN, model and transfer)

The inventor listed a removed DRAM round trip of 0.413 B/B as uncredited. This check prices it in two independent
ways (`wire_alias_relief.py`).

- **E1's shared-L3 model.** A smaller distinct per-worker footprint (dW = the mean overlap a block) shortens every
  scratch line's reuse distance. In the model this removes about 1.9-2.5 KB of reads for each KB of footprint, an
  almost constant slope over 0-233 KB. The removed lines beyond the overlap ("cliff") are credited at the average
  non-wiring stall: E1's 17.50 ms x1 over 3.65 M lines = 4.80 ns a line.
- **L194 transfer.** This is the record's only in-situ price for capacity traffic, 1.8 / 4.05 / 9.0 ms x1 per B/B
  (low, geometric mean, high; E1 check section 4.4).

| variant | dW a block | overlap round trip | model removal (LRU / QLRU-A / SRRIP) | generous ceiling, direct + cliff | L194 on the model removal, low / mean / high |
|---|--:|--:|---|---|---|
| V1 master | 132.8 KB | 0.295 B/B | 0.53 / 0.71 / 0.59 B/B | 5.86 / 7.21 / 6.06 | ≤ 1.27 / 2.87 / 6.37 |
| **V2 master** | 233.1 KB | 0.518 B/B | 0.93 / 1.15 / 1.02 B/B | **10.21 / 11.91 / 10.66** | ≤ 2.08 / 4.68 / **10.39** |
| V3 #3940 | 65.4 KB | 0.145 B/B | 0.26 / 0.35 / 0.26 B/B | 2.94 / 3.50 / 2.75 | ≤ 0.62 / 1.40 / 3.11 |
| V4 #3940 | 170.0 KB | 0.378 B/B | 0.69 / 0.87 / 0.74 B/B | 7.60 / **8.91** / 7.71 | ≤ 1.56 / 3.52 / 7.82 |

Only V2 on master crosses the bar, and only on a reading where all of the following hold:

1. wiring's whole route excess is tail-line stall;
2. the model's slope is real;
3. every cliff line saves the average stall.

None of these is supported:

- **The slope.** It is the same property the E1 check found has no out-of-sample support. At 8 workers the model
  predicts induced traffic falling by two thirds, and the measurement rose by a third
  (`b-seed-sys-output-l3-evict--1--check.md:167-178`).
- **The independent price.** L194's in-situ price never clears the bar, even at its high end on the model's removal
  (10.39 < 10.58).
- **The landing stack.** On #3940, where W2 must also be priced and where it would land, the generous reading stays
  at or below 8.91.
- **Overlap with E1.** The relief is a footprint effect that every footprint cut shares. EvictOutput removes 82-87%
  of the same induced traffic in the same model, so W2 and E1 are strongly sub-additive.

## 6. STOP lookup (`map/stops-*.md`)

- **No wiring STOP is repeated.** The wiring-internal ceiling (≤ 1.8-1.9 ms wall, psi-closure-decay-2) concerns the
  kernel, and W2 leaves the kernel unchanged.
- **Footprint STOPs.** The family "added footprint becomes DRAM traffic" (`stops-b.md:1048-1051`) is the opposite
  direction. W2 applies that family's rescue, "scratch in memory the block already owns" (L175 → OSF,
  `stops-b.md:39`). The same overlay idea was A6b edges-overlay (L45, L83, L93; `stops-a.md:379-426`). Its binding
  costs were a small 8W share and the need for unsafe code. The unsafe part recurs here as B5.
- **L259 epoch-edge scratch ownership** (MOVE + SHARE, ≤ 2.5 ms x1) is a different mechanism: release timing, not
  placement.
- **E2 traffic bound.** The overlap alone leaves V2 at 4.121 - 0.518 = 3.60 B/B, which is still above 3.39.
- **Live hold #3940.** W2 places the records and symbols that #3940 changes, so it has to be priced on 3e28f5db.
  There it is V3/V4, below the bar.

## 7. Novelty, duplicate, plausibility, next action

- **Novelty.** A new representation: the placement of existing artefacts (`AliasedLinks`, `synth/types.md:40`). It
  does not reorder, fuse or re-parameterise a stage, so recombination is false. The idea comes from the known
  overlay family (A6b edges-overlay, OSF), applied to a new pair of artefacts.
- **Duplicate.** None. No pool entry (c1-c10) places memory.
- **Plausibility 0.02; uncertainty 0.4.** To reach 10.58 ms x1 on x1 and held out, four things must hold together:
  1. the master-only V2 repair;
  2. the unsupported model relief at the average stall;
  3. the held-out stall;
  4. #3940 not landing first. If it does, the best case is ≤ 8.91.
- **Refine hint.** Alias only scratch that is dead and is not refusal insurance. On master that is the Syms (V1:
  exact by liveness, no rescue, ceiling 3.61). Keep it for composition only.
- **Next action (cheapest step that raises or kills it).**
  - W2 needs no further build-free work.
  - If the principal keeps the footprint family, one native footprint-slope arm would price W2, V1, V2 and E1 at once:
    on the shipped decoder, touch 233 KB of extra per-worker scratch once a block. Values are unchanged, so it is
    exact by construction. Measure the 10T direct call and IMC B/B.
  - If the call rises by less than 10.58 ms x1, no repair of W2 can clear the bar.
