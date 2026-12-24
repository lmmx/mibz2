# Check: R2 cut-orbit-bands (adversarial, independent)

Status: FINAL (2026-12-24). Checker's scripts and raw outputs: `rounds/R2/checks/cut-orbit-bands/`.

**Verdict: CONDITIONAL is confirmed, with a much thinner margin.**
- **Exactness holds.** No counterexample was found on 838,662 exhaustive (L, p, LIMIT) cases or on 15 captured
  blocks, and the band partition equals Open's sealed bands in every case, malformed L included.
- **The counts reproduce exactly.**
- **Corrected Tier B: central 38.6 ms x1 pf, range 32.8-42.7**, against Strips->Bands pf 39.79 (direct 42.67;
  prices.md:52, holes-output.txt:196). The margin is 0.45-1.95 ms at the central body cost, not 5.93.
- **A malformed-input hang** was found in the nested-chain precompute. The stated guard cannot catch it; the fix
  costs about 0 ms.

## Question

The candidate is a backward Kakutani-Rokhlin tower over R, built from J = LF(R):
- roots are the maximal J blocks inside one F bucket;
- a DFS over the components (R-blocks and strips) in row order emits bands as (D, I, width, word);
- nested strips are compressed into chains, and searches are 16-ary over the cut lists of non-nested images.

It claims to be exact, with Tier B 33.86 ms x1 pf under A1-A4 against Strips->Bands pf 39.79.

The checker tried to refute three things:
1. exactness;
2. the counts;
3. the charging, on runs + primary row only, with prices from map/prices.md rows.

## 1. Exactness

### Proof review

- **Law 1 (the tower is the first-return map).** It is sound. A root row y = LF(x0) with x0 in R is followed
  through LF translations inside strips until the path reaches the first R row x1 = Psi_R(x0). A band is the set of
  rows of one piece that fall in one R-block. Within a band, D (rank in R) and I (rank in J) are both contiguous
  and the word is constant.
- **Law 2 (bands = R-blocks + landed traces of break sources).** This was checked rather than re-proved. On every
  exhaustive case the checker's tower produces exactly the D-break set of Open's sealed bands. Open's bands were
  rebuilt with dsl.py's arena, the checker's replay of the right-end elimination, and the seal intersected with
  the I-buckets.
- **Termination is stronger than claimed.** The candidate argues: after Q1, T is primitive, so LF is a single
  n-cycle. That premise holds only for valid L. Termination does not need it: each root's orbit returns to its own
  preimage x0, which is in R, so the walk terminates for every L, malformed L included.
- **The stated guard is vacuous.** The guard is "abort if the sum of floor widths would exceed n - m". Every
  non-R row lies on at most one first-return path, so the sum of floor widths is at most n - m for every L. It
  equals n - m on all 233 valid blocks (the candidate's own flag `floor_width_eq_n_minus_m`). The guard therefore
  never fires.
- **New defect: the chain precompute can hang on malformed L.**
  - The nested-chain precompute (cob_cost.py:67-75, a memo walk from S to the strip that contains LF(S)) does not
    terminate when nested strips form a cycle.
  - A cycle is an LF-closed set of thick rows with no R row. It is impossible for valid L, but it occurs on
    multi-cycle L. In the exhaustive set it occurs on **262,515 of 838,662 cases**, none of them single-cycle.
  - Minimal case (`malformed.py`): L = a^17 b, p = 17. The run gcd is 1, so Q1 does not reduce it. The tower gives
    one literal band and decodes to b^18, which is exactly bzip2's walk. The candidate's chain loop is still
    running after 100,000 iterations.
  - Fix: during the memo walk, use visited marks or bound the chain length by the number of strips. On a cycle,
    either mark those strips dead (no root reaches them) or fall back. The cost is about 0.
  - The checker's guarded A4 walk takes the fallback on exactly the 262,515 cases and is identical to the plain
    tower on the other 576,147.
- **Width guards are required (corpus facts, not bounds).**
  - The u16 fields (component index, cut offset, chain-string offset) fit the corpus: at most 9,162 components
    and at most about 23 K chain bytes per block.
  - They are not bounds. Nothing keeps them below 2^16: a 900 K block can have up to n/17, about 53 K, strips and
    so up to about 106 K components.
  - A per-block width check is needed, falling back or switching to u32 records.
  - The 1,024-entry LONG hash holds at most 885 LONG bands and 535 distinct words per block on the corpus.
    Adversarial blocks need a capacity policy.
  - The total word bytes in a block are at most (n - m) + m = n. LONG tape overflow falls back, as stated.
- **Primary row, Q1, RLE1, CRC.**
  - The exhaustive runs cover every p, including p inside a thick run, which splits that run.
  - All 13,332 cases with g > 1 decode exactly through the Q1 reduction, emitting W''^inf cut at n.
  - RLE1 seams and CRC are downstream and unchanged, because the bands and words are identical to Open's.
- **Stitching.** Nothing needs stitching. Bands carry D and I, and wiring is done by D, so emission order is free.
  The checker's DFS also emits in I order, by pushing items in reverse row order.

### Exhaustive results (`exh.py`; checker's own tower from runs + p)

| alphabet, n, LIMIT | cases | single-cycle | with strips | g > 1 (Q1 ok) | nested-chain cycle | A4 == tower | secs |
|---|---:|---:|---:|---:|---:|---:|---:|
| ab, n <= 12, 0-4 | 450,570 | 40,160 | 326,184 | 7,920 (7,920) | 144,894 | 305,676 | 46.6 |
| abc, n <= 8, 0-3 | 295,248 | 38,820 | 182,307 | 3,732 (3,732) | 86,285 | 208,963 | 28.0 |
| abcd, n <= 6, 0-2 | 92,844 | 16,068 | 59,716 | 1,680 (1,680) | 31,336 | 61,508 | 8.5 |
| **total** | **838,662** | **95,048** | **568,207** | **13,332 (all)** | **262,515 (0 single)** | **576,147 (rest fall back)** | 83 |

Every case passed every check:
- the oracle: each band is a constant-translation, constant-word piece of the direct first-return map;
- tiling;
- emission in I order;
- decode under closure semantics equals bzip2's n-step reference walk;
- the partition equals Open's sealed bands.

The failure lists are empty.

### Captured blocks (`recount.py`)

The 15 blocks are 47, 120, 194, 359, 367, 387, 5, 85, 41, 305, 321, 399, 268, 54 and 377. Block 54 has p inside a
thick run, and blocks 54 and 377 are the two deepest.

All 15 pass three checks:
- the words agree with T (sa oracle, first and last row of each band);
- a full decode (links from the bands plus thin queues, tour from the mark) equals T;
- emission is in I order.

This run used 15 blocks, more than the suggested 8. Each block takes 0.1-0.3 s.

## 2. Counts (independently recomputed; the setup uses runs + p only)

- My recount and the candidate's all233 jsonl agree on **22 fields x 15 blocks with 0 mismatches**. Chain length
  differs only by convention (+1).
- The candidate's totals re-add exactly:
  - E = roots 517,936 + non-root searches 3,256,117 + jumps 2,266,087 = 6,040,140;
  - root + search events RS = 3,774,053.

| block | roots | non-root searches | jumps | E | 16-ary levels | binary levels | floors | bands (long) | max depth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 47 | 925 | 11,419 | 8,110 | 20,454 | 13,683 | 30,508 | 33,574 | 1,314 (130) | 905 |
| 120 | 2,307 | 15,641 | 11,398 | 29,346 | 20,808 | 50,496 | 43,936 | 3,464 (514) | 587 |
| 359 | 2,244 | 16,748 | 12,156 | 31,148 | 22,684 | 54,899 | 47,750 | 3,210 (468) | 626 |
| 387 | 2,120 | 10,552 | 7,044 | 19,716 | 14,307 | 37,766 | 28,484 | 4,219 (568) | 556 |
| 54 | 2,784 | 16,723 | 12,139 | 31,646 | 25,129 | 69,110 | 46,986 | 4,338 (572) | 8,692 |
| 377 | 3,125 | 22,871 | 15,990 | 41,986 | 33,746 | 92,100 | 63,406 | 4,593 (550) | 7,172 |

The candidate's values are identical.

**Cut-list convention.** There are 479,859 stored cut-list entries x1: the strip span sum minus the nested strips.
The candidate's 352,916 counts only the interior cuts (span - 1 per non-nested image). The structure is the same;
only the convention differs.

**Search levels.** Searches of span 1 are 1.0% (6-block sample). The 16-ary level identity, levels = (searches -
span-1 searches) + (span > 16) + (span > 256), leaves about 47 K third-level searches x1.

## 3. Charging

`price_check.py` -> `price_check.txt`. It reproduces the candidate's Tier B exactly: 12.21 + 20.19 + 1.45 = 33.86.

| # | correction | ms x1 | basis |
|---|---|---:|---|
| C1 | A4 contradicts the jump count; see below | **-2.50** (fused) / +1.83 (separate) | rand_hop_mlp_open_l2 1.33 (i9p:4961); word_copy_le16 0.52 (i9p:4975) |
| C2 | data-dependent exits outside A4's three; see below | **+0.94 .. +2.44** | branch_miss 3.65 (i9p:5146) |
| C3 | lane drain with 8 contiguous root ranges; see below | **+0.51** | rounds at max(3.91, k x 1.33): i9p:4912 / i9p:4961 |
| C4 | event body not charged; see below | **+5.03** (CONDITIONAL) | prices.md s3 floor basis (i9f:162), 10T clock 4.881 GHz |
| — | not charged, negligible | <= 0.06 | LONG hash initialisation (8 KiB per block); chain-cycle guard; u16 width check |

Each correction in turn:
- **C1: jumps under A4.** A4 makes every floor uniform: each strip has a chain record (tot, clen, N), with a
  trivial chain for non-nested strips.
  - If the record is fused into the 16 B component record (start u32, tot i32, first(N) u16, span(N) u16, clen
    u8, string offset u16, type u8), a jump is not a separate dependent load: -2,266,087 x 1.33.
  - If the chain table is separate, A4 needs a hop on every top-level floor, 3,256,117 of them, not 2,266,087.
  - Either way, uniform floors push a string on all 3,256,117 floors: +0.51.
- **C2: mispredicts.**
  - Low end: LONG entry 106,866 + LONG hash-loop exit 106,866 + dedup outcome 42,588.
  - High end adds the DFS root boundary (at most 0.5 per root, unless made branchless), loop exits of pieces with
    3 or more overlaps (at most 105,901) and about 47 K third-level search exits.
- **C3: lane drain.**
  - The event-weighted factor is 1.102; per block it ranges 1.02-1.21.
  - In equal-count lanes, the busiest lane carries 1.36-2.32 x the mean load.
  - One root subtree holds 16.3% of block 54's events, so even an oracle-balanced split reaches 1.86.
- **C4: the event body.**
  - The candidate prices each event as a bare 8-lane gather (6.5 cycles). Each root/search event actually runs
    about 50 uops: state spill 12, 16-ary level 7, record 6, overlap 8, select/emit/child 10, string push 3,
    loop 3.
  - Central estimate: an event core at the elimination step's own body floor of 13 cycles, plus the levels and
    pushes already charged.

| tier | ms x1 pf | vs pf 39.79 | vs direct 42.67 |
|---|---:|---:|---:|
| candidate Tier B (reproduced) | 33.86 | +5.93 | +8.81 |
| C1 (fused) + C2 + C3: the candidate's own convention, counts corrected | 32.81 .. 34.31 | +5.48 .. +6.98 | |
| C1 with a separate chain table + C2 + C3 | 37.14 .. 38.64 | +1.15 .. +2.65 | |
| **fused + C4 (central)** | **37.84 .. 39.34 (mid 38.59)** | **+0.45 .. +1.95** | +3.33 .. +4.83 |
| each root/search event = one measured L2 elimination step, elim_step_l2_v6 4.5 ns (i9p:5019), band-end mispredicts dropped | 41.24 .. 42.74 | fails | -0.07 .. +1.43 |
| Open's replaced span at its floors (prices.md s2/s3) | 25.01 | | the tower loses by 7.8-17.7 |

The candidate's own charges amount to only 12.7 non-mispredict cycles per root/search event in a fused A4 design.
For about 50 uops, that needs an IPC of about 3.9.

**Sensitivity: the cycle budget per event.**
- Each extra cycle per root/search event adds 0.77 ms.
- The pf budget is met while non-mispredict work is at most 19.8-21.8 cycles per root/search event, which means
  about 50 uops at IPC >= 2.3-2.5:
  - at IPC 3.0, Tier B is 35.8-37.3;
  - at IPC 2.4, it is 39.1-40.6;
  - at IPC 2.0, it is 42.3-43.8.

**Working set (A1).** From the candidate's per-block fields (`ws233.py`):
- the walk tables take 30-228 KiB per block (median 125) and fit in L2 on all 233 blocks;
- the tables plus streaming band and word output exceed 256 KiB on 61 blocks, which carry 29.3% of events.

A1 therefore also needs bounded or non-temporal output buffers. This is not priced and is a risk, not a charge.

**Nothing found uncharged** among:
- free ranks: D-starts are charged with the component records, and root I-starts in the merge;
- anchors: the mark D(p) is trivial;
- oracle metadata: none is used;
- RLE1 and CRC: downstream;
- stitching: none is needed.

A2 (the merge at 2.9 ns per piece) and A3 (16-ary L1 levels) are unchanged. They remain decisive, as the candidate
states.

### Reject-side proxy (P9, VM; it can only reject)

**Measured references.**
- P8's `fsim` costs 7.1-7.9 ns per step on the VM. Its step is about 20 uops with 2 dependent loads.
- Its branchless floor2 variant still takes about 17 VM cycles per step.

**The VM bar.** The tower must come in at no more than 0.832 x Open's replaced share, which is 171-250 µs per block.

**Where the tower stands against it.**
- **Uncompressed** (one fsim step per piece, 298-331 µs per block): it is rejected outright.
- **Compressed:** 3,774,053 root/search events come to 16.2 K per block. At one fsim step each, the walk alone
  takes 115-128 µs per block, which leaves 43-135 µs for setup, bands and mispredicts.
  - Each event has at least 2 dependent loads and about 2.5 x fsim's uops.
  - If it costs more than about 1.3-2.2 fsim steps, the walk alone exceeds the bar.

This is not a reject, but it is a live risk.

## Verdict for the principal

**CONDITIONAL (confirmed, thinner).**
- Exact: proof sound, plus 838,662 exhaustive cases and 15 blocks decoded to T.
- Counts: exact.
- Cost: central 38.6 ms x1 (32.8 at the candidate's convention, up to 42.7) against pf 39.79.

Required design constraints for the native A/B:
- fused 16 B records, so there is no chain hop;
- uniform floors;
- branchless band/child select and root refill;
- a chain-cycle guard;
- u16 width checks;
- bounded output buffers.

Acceptance (10T x1 pf): setup <= 12.2, and walk + bands <= 27.6 ms. That is <= 7.3 ns, or 35.7 cycles, per
root/search event all-in, of which 2.3-2.8 ns is mispredicts. The walk must also beat fsim measured x 11,244,755.

Even if it passes, it does not beat Open at Open's floors (25.01).

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R2/checks/cut-orbit-bands
python3 exh.py ab 12 0,1,2,3,4 > exh_ab12.json      # 47 s
python3 exh.py abc 8 0,1,2,3 > exh_abc8.json        # 28 s
python3 exh.py abcd 6 0,1,2 > exh_abcd6.json        # 9 s
python3 recount.py 47 > recount47.jsonl
python3 recount.py 120 194 359 367 387 5 85 41 305 321 399 268 54 377 > recount14.jsonl
python3 compare.py                                   # 0 mismatches; writes cand_totals_readd.json
python3 ws233.py > ws233.txt; python3 malformed.py > malformed.txt; python3 price_check.py > price_check.txt
```
