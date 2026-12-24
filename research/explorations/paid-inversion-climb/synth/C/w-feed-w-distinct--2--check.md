# feed-w-distinct candidate 2 (`heldout-leg-closer`): adversarial check

Checker for candidate K2 of [w-feed-w-distinct.md](w-feed-w-distinct.md) (its section 2). The candidate is #3940 at
3e28f5db with Cap'(m, r, n) = m <= 0.30 n && m <= 2 x records in try_front's end check
(`src/runs/ranks.rs:80-81`), with MAX_LITERALS moved too and build-once for declined captures.

- **BUILD-FREE.** Python 3 and numpy on the 16 shared captures and recorded tables only. Source was read with
  `git show 3e28f5db:...`.
- **Pins.** #3940 head 3e28f5db; captures per `captures/MANIFEST.json`; decoder 10ffe9de12b6.
- **Units.** x1 CPU ms over the 233 Open blocks. "x1-eq" is the inventor's conversion of a held-out share of
  the call (call factor 1.672, so the held-out call is about 590 ms x1-eq).
- **Separation.** Search effort is not decoder cost, and no body here has a wall time. Every timing below is a
  recorded VM one-worker time on v0.5.35 unless it says otherwise.

## Verdict: STOP

- **The x1 ceiling is at most 0.42 ms (0.04 of the 10.58 bar); about 0.1 is realistic.**
  - Cap' changes no x1 block: all 233 are under 0.27 n.
  - The only x1 effect is the moved MAX_LITERALS gate. It can send at most 3 of x1's 5 dense blocks onto
    #3940's front-ranks path, worth at most 0.42 ms at #3940's measured 0.865 ns a record.
- **It reopens an arm the owner closed, and three closed STOPs.**
  - The owner's decision of 24 December 2026 (`docs/journal/decisions.md:968-977`): "No cap widening on the
    evidence from #3973 ... keep the current STOPs closed". Decisions (3), "Open's 0.27 n cap is not widened",
    and (4), "Existing STOPs stay closed", apply to `open-build-once`'s cap arm and to #3935's cap commit
    (`frontier/claims/open-build-once.toml:17`).
  - Cap' is the same widening, to the same 0.30 n, for the same refused blocks. It brings no new evidence on how
    common those blocks are. Reopening it is the owner's decision (`needs_louis`), not a climb candidate.
  - It repeats L79, L261 and L267 without removing their binding costs (section 3).
- **The held-out gain comes from the start of the dump (COVER).**
  - It reproduces on distinct-1200: about 17 ms x1-eq with the gate at 17%, and about 12 ms if the gate stays at
    16% (10.2 ms, plus the double front removed) (section 1).
  - Over a whole dump it is at most 0.042% of block time, 0.20 ms x1-eq. In 288 windows (9,849 full blocks), no
    block is over 0.27 n (L267). The first 60 MiB has 20 of 703 over the cap, at a mean of 0.224 n, against
    0.123 n for the windows (`research/composition-probes/difficult-block-fallback/README.md:9-13`).
  - "Closing #3940's held-out leg" this way passes a guard on a corpus that "is not a sample of Wikidata"
    (same README:55). It says nothing about #3940's own class transfer (T 0.33).
- **Exactness: no counterexample.**
  - The body is a choice between two byte-exact, CRC-checked routes.
  - The admission inputs, computed by try_front's rules, equal the capture meta on all 16 blocks.
  - The queues cannot run out below 0.49 max_len (section 2).
- **Classes.**
  - Counts and admission-input equality: PROVED by exhaustive count on the 16 captures and the recorded tables.
  - Savings: PRICED. They are recorded VM one-worker block times, an upper estimate on the i9 share.
  - `runs`, capture declines on the #3940 path, and the transfer from VM to i9: UNKNOWN.

## 1. Reproduction of counts and savings

| quantity | inventor | this check | source |
|---|---|---|---|
| distinct-1200 big blocks on the fallback | 21 of 948, 2.22% of bytes, 112.8 of 1,527.7 plan ms | same, 7.38% of plan ms | `shared-cache-residual/results/census.txt` |
| d.tsv (3,532 blocks) | 32 of 2,968; 177.4 of 6,221.4 ms | same. Under R the refused part falls 177.4 -> 76.4, saving 101.0 = 1.62% of block time | `unit-price-drift/results/stage-prices-and-arms.txt` |
| c00 | 19 of 361; 106.9 of 855.0 | same. 58.7 saved = 6.87% | same |
| x1 / x4 | 0 of 233 | same (census: 233 program, 0 rleplan; i_x1 refused 0) | same |
| Open / walk on admitted blocks | 0.40-0.53 | round 1, 21 blocks: 123.6 -> 49.2 ms (0.398), all captured (`rleplan->program`). The d rows sum to 0.425-0.432 | `round1-refused.txt`, `newly-admitted-blocks.txt` |
| held-out saving, distinct-1200 | 3.0-3.4% of the call, 17.7-20.1 ms x1-eq | gate 16: 13/21 admitted, 2.14% of block time (10.2 ms x1-eq) + 0.44-0.49% double front removed, ~12 ms. Gate 17: 19/21, 3.15% + the same, ~3.6%, ~17 ms. Gate 18: 20/21, 3.33% + the same, ~18 ms | section C, C2 |
| held-out saving, d.tsv | 1.62%, 9.6 ms x1-eq | 1.62% of block time = 1.31% of the call = 7.8 ms x1-eq. The inventor dropped its own 0.81 plan factor here | section A |
| held-out saving, whole dump | not priced | <= 0.042% of block time, 0.20 ms x1-eq | section F, L267 |
| x1 ceiling / realistic | 0 / 0 | <= 0.42 / about 0.1, from the gate move only | section F |

**The gate decides most of it.**

- MAX_LITERALS compares literal symbols with max_len: `literals * 100 > max_len * 16` declines
  (`ranks.rs:192-195`). Literal symbols per record are 0.9647 pooled over the 8 dev captures (0.949-0.970).
- At 16%, as #3940 ships, 13 of the 21 refused blocks are already attempted by the front (12-17 over the proxy's
  0.949-0.970 range). They are refused at its end check and decoded again by the shipped front, `within_cap` and the
  walk: #3940's double front, 0.44-0.49% of block time (C2). The other 8 are declined at the bitmaps.
- The candidate's stated range "r/n 0.156-0.177" needs a gate of at least 17.08% literal share (block 20; 16.8-17.2%
  over the proxy range).

## 2. Exactness search

- **No new artefact.** The body only changes which of two existing exact routes produces Output, so `T.possible`
  has nothing to test.
- **Admission inputs.** `front_counts()` replays the rules of try_front's `emit!`, `strip!` and `queue!`:
  - thin runs are those of at most `LIMIT` = 16 rows;
  - the strip run holding p is cut into a strip, the kept row p and a strip;
  - records = r - strip runs + the sum of ceil(w / 127) (`src/runs.rs:30`, `CAP` = 127).

  On 16/16 captures, front m == meta m == thin rows, and front strips == meta strips. That includes the split at
  the primary row and the LIMIT cut. The m/records of the dev captures, 1.51-1.73, pass `m <= 2 x records`.
- **Block edges.** try_front needs `max_len >= 65,536`, and `try_program_ranks` needs n >= 65,536
  (`src/placed/contiguous.rs:146-149`). Cap' is a compare of exact integers, and `m <= 2 x records` needs no
  rounding.
- **Queue capacity at 0.30 n.**
  - `in_out` = (max_len + 16 + SPARE) / (2 x STRIDE) = 695 chunks (CHUNK 1008, STRIDE 1024, SPARE 256 chunks).
  - At most 256 chunks are part-filled, so a block cannot run out below m = 442,512 = 0.4917 max_len. 0.30 n is
    270,000. The captures use 147-300 chunks.
  - Running out returns `None`, a decline, so even beyond that point it costs time, not exactness. EPOCHS = 14
    covers m < 917,504.
- **More than 2^18 rows.** Two d blocks keep 263,194 and 271,707 rows, so their links may need the wide endpoint
  (the tests' `force_wide` path). They were byte-exact on v0.5.35 (shared-cache-residual README, "bytes exact").
  They have not been run on #3940's path.
- **Periodic blocks** (r/n < 1/64) never reach the band. **RLE1** is a cost here, not an exactness question (section
  4, item 2).

Semantics: checked. That rests on a route choice between exact routes, verified inputs and the capacity
arithmetic; no Lean law is involved.

## 3. STOPs and records it repeats

- **L79, `unit-price-drift--rows-per-record-admission` (`map/stops-a.md:248`).**
  - It is the same bound: up to 0.31 n while m <= 2 x records. The candidate's "m/r guard" is L79's mechanism.
  - The binding cost is the settle on `runs`: 1.405 [1.358, 1.452] at 4 threads in CI, and 11.2 -> 60.9 ms
    (5.44x) at one worker (`unit-price-drift/results/runs-and-counting-pass.txt`).
  - The candidate adds no bound on RLE1. L79's rescue ("an admission test that also bounds RLE1 expansion") is
    not attempted.
- **L261, shared-cache-residual cap (`map/stops-c.md:747`).** It left 0.30 n undecided. The owner's 24 December
  decision has since closed it.
- **L267, difficult-block-fallback (`map/stops-c.md:757`).** "STOP, by the frozen rule, for any Wikidata mechanism
  that acts only on refused blocks" (README:16). On Wikidata the candidate acts only on refused blocks.
- **The reconciliation of 23 December** (`frontier/deltas/2026-12-23-open-admission-reconciliation.md`):
  - line 21: "Do not merge C without D" (D is the settle's early decline, #3935 c797168f3e);
  - line 21: "#3928's bound stays withdrawn ... reopening it needs its own registered test with D in the base";
  - lines 27-28: "Do not add the gains ... one prize". The candidate is that prize again, on #3940's path.
- **L80, the counted admission (`map/stops-a.md:257`).** Its mechanism is not used: #3940's front already gives
  exact m. PR #3928, which carried both L79's bound and L80's counting pass, is closed.

## 4. Charges the candidate missed

**State bookkeeping.** The decision reads the front's exact m, strips and records, which #3940 already produces.
The compare costs about 0 ms a block. When a block is refused at the end check, the front's pass 2 is thrown away
and the shipped path runs. That pass is charged below wherever the moved gate creates it.

1. **Refused front-ranks passes added by the moved gate (PRICED, VM unit prices).**
   - A block whose literal share lies in (16%, gate] and fails Cap' now pays pass 2 (the two-cycle MTF, split and
     queue stores), then the whole shipped path.
   - The price is 4.92-5.44 VM ns a record: MTF 2.342-2.861 ns a record, plus the inventor's fitted queue work of
     2.58 ns.
   - On the newly-admitted table, at a gate of 17 or 18:

     | corpus | blocks | added | share of corpus total |
     |---|--:|--:|--:|
     | Rust source `g_rs` | 2 | 1.61-1.78 ms on 9.98 ms of walk | +1.09-1.20% (147.8 ms) |
     | `g_text` | 1 | 0.92-1.02 on 5.05 | +0.63-0.70% |
     | lexeme Turtle x9 | 3 | 2.21-2.45 on 13.13 | +0.46-0.51% |
     | x8 | 1 | | +0.21-0.23% |
     | entity Turtle x4 | 1 | | +0.18-0.20% |
     | d block at 0.302 n (still refused) | 1 | | +12-13% of its own time |

   - Rust source above 1.01 fails the guard form these records registered (unit-price-drift Confirmation C).
2. **`runs`, the guard MAX_LITERALS was chosen on (UNKNOWN).**
   - `ranks.rs:24` reads: "Chosen on `runs`, whose one large block has 17.7%".
   - The highest refused d block, block 20, has a literal share of 0.1708 (0.168-0.172 over the proxy range). A gate
     that admits block 20 also admits `runs`, unless it sits inside a gap of 0.005-0.009. A gate of 17 declines both;
     a gate of 18 admits both.
   - Once attempted, Cap' admits `runs` unless its m/n is above 0.30. The records bracket m/n to [0.278, 0.31]:
     records >= literals, 1.57 rows a record, and R admitted it. A model with about 0.005 n of 127-row record
     splits gives about 0.285.
   - Admitted without D, `runs` costs 5.44x at one worker under R's bound, or 1.51x at 4 threads for a 0.33 n cap
     without D. With B, C and D at 0.30 n it is "3.0% slower with 14% more memory" (difficult-block-fallback
     README:51).
   - The candidate names only B, build-once.
3. **No build-once on the #3940 path (UNKNOWN for guards, 0 on Wikidata d).**
   - 3e28f5db does not contain #3935: there is no `Intact` or `Spent`.
   - A capture declined in `try_program_ranks` falls through (`contiguous.rs:147-209`) to `front_compact`, then
     `try_program`, then `invert_and_unrle_runs`. That is `within_cap` twice and then the walk, so front-ranks,
     `construct_ranks` and the capture attempt are wasted.
   - That is the "built up to three times" cost #3935 removes, now on a new path. The candidate's "declined blocks
     keep the shipped path with #3935 build-once" does not hold there: a build-once for `try_program_ranks` would be
     new code inside the #3940 hold.
   - All 21 Wikidata blocks captured on v0.5.35, so the cost is 0 on them. For guard data it is unknown: in rounds
     2-3 forced Open captured only 1 of 8 and 1 of 4 non-Wikidata blocks at 0.28-0.30 n.
4. **Losers the m/r bound still admits (PRICED, recorded).** Entity Turtle x4 (0.281 n, m/r 1.85, open/seg 1.072)
   and `g_data` (0.286 n, 1.70, 1.031). Summed over their corpora they stay below 1 (x4 0.783, `g_data` 0.968), so
   the guard claim holds for corpus totals but not block by block.
5. **#3940's double front, removed (a credit, PRICED).** Admitting the 13 blocks it attempts today saves 0.44-0.49%
   of block time on distinct-1200. It is included in section 1.
6. **In the candidate's favour, unpriced (UNKNOWN, small, held-out only).** Fewer workers on a fresh call allocate
   Segmented's 7.03 + 4.14 MiB of scratch (L44). One or two blocks stay refused at 0.30 n, so the allocation does not
   vanish.
7. **Transfer from VM one-worker shares to the i9 ten-worker call (UNKNOWN; the inventor says so).** The cache
   model's 799,000 L2 misses for a refused block suggest the i9 share is larger. The sign of the conclusion does not
   depend on it, because x1 has no refused block.

## 5. Novelty and duplication

- **Recombination: true.** Cap' is #3935's C (0.30 n) intersected with #3928's withdrawn bound (two rows a record).
  It re-parameterises #3940's end check and MAX_LITERALS, and adds #3935's B. There is no new typed operation,
  artefact type or representation.
- **Not a duplicate of pool item w1,** which is the inventor's K1 bound. It is the same prize as #3928, #3932 and
  #3935, which the reconciliation says not to count twice.

## 6. Plausibility and next action

- **Plausibility 0.003** that a body of this shape clears the bar on x1 and on held-out data: x1 has no refused
  block and the x1 ceiling is 0.42 ms.
- **Uncertainty 0.05.** The conclusion is structural.
- **Refine hint: none for the climb.** If #3940's held-out guard needs work, the lever the owner's decision leaves
  open is #3940's own late refusal: 13 of the 21 refused distinct-1200 blocks are attempted and refused at the end
  today. A refusal that does not redo the front belongs to the #3940 hold.
- Re-read #3940's held-out leg on `difficult-block-fallback/results/windows.tsv`, because distinct-1200 overweights
  dense blocks.
- **Next action: none, STOP.** If the owner ever reopens cap widening, the cheapest kill test is CI's `runs` at 4
  threads with the moved gate.

## Witness: commands and outputs

```
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/heldout_leg_closer_check.py
python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/heldout_screen.py   # inventor, reruns unchanged
```

Both scripts run in under 0.5 s. The checker writes `scripts/out/heldout_leg_closer_check.json`.

**Inputs.**

- 16 captures (`captures/load.py`).
- `git show 3e28f5db:{src/runs/ranks.rs, src/open/outq.rs, src/open.rs}`.
- `research/composition-probes/shared-cache-residual/results/{census,round1-refused}.txt`.
- `research/composition-probes/unit-price-drift/results/{stage-prices-and-arms,newly-admitted-blocks,runs-and-counting-pass}.txt`.

**Key output lines.**

```
source 3e28f5db: MIN_SHARE 25, MAX_LITERALS 16, CHUNK 1008, STRIDE 1024, DENSE_M 256_000, DENSE_M_RATIO (27, 100)
A. distinct-1200: fallback big 21 of 948, 2.22% of bytes, 112.8 of 1527.7 plan ms = 7.38%
   d.tsv big 2968 refused 32: refused 177.4 of 6221.4 ms (2.85%); arm 1 refused part -> 76.4, saving 101.0 = 1.62%
   i_c00.tsv big 361 refused 19: refused 106.9 of 855.0 ms (12.50%); saving 58.7 = 6.87%; i_x1 refused 0
B. all 16: front m == meta m == thin rows, front strips == meta strips: True
   dev literal symbols / records: pooled 0.9647 (min 0.9493, max 0.9699)
   queue capacity: in_out 695 chunks; cannot run out below m = 442512 = 0.4917 max_len (0.30 n = 270000)
C. 21 blocks, all 'rleplan->program'; shipped 123.6 -> open 49.2 ms of 2106.8 block ms (3.53% if all admitted)
   gate 16: admitted 13/21 {'gate': 8}; 45.0 VM ms = 2.14% of block, 1.73% of call, 10.2 ms x1-eq
   gate 17: admitted 19/21 {'m/n': 1, 'gate': 1}; 66.4 VM ms = 3.15%, 2.55% of call, 15.0 ms x1-eq
   gate 18: admitted 20/21 {'m/n': 1}; 70.2 VM ms = 3.33%, 2.70% of call, 15.9 ms x1-eq
   proxy lits/records 0.9493 / 0.9647 / 0.9699: attempted at gate 16 17 / 13 / 12 of 21; top refused block
   literal share 0.1680 / 0.1708 / 0.1717, gap to runs' 0.177 0.0090 / 0.0062 / 0.0053
C2. #3940's double front on the 13 refused blocks it attempts today: 9.3-10.2 VM ms = 0.44-0.49% of block time
D. gate 0.17: wikidata-d 30/32 admitted (summed open/seg 0.432); g_data 3/5 (0.968, loser 1.031);
   x4 RDF 6/8 (0.783, loser 1.072); g_rs 0/5 and g_text 0/14 admitted
D2. refused pass 2 at 4.92-5.44 VM ns a record: g_rs +1.09-1.20%, g_text +0.63-0.70%, x9 +0.46-0.51%,
   x8 +0.21-0.23%, x4 +0.18-0.20% of corpus totals
E. runs: m/n in [0.2779, 0.31], ~0.285 modelled; gap between block 20 (0.1708) and runs (0.177) is 0.0062;
   recorded R arm on g_runs: 11.2 -> 60.9 ms (5.4389)
F. whole dump: refused fraction <= 0.030% -> saving <= 0.042% of block time = 0.20 ms x1-eq
   x1: <= 3 dense blocks flip at 0.865 ns a record -> <= 0.42 ms x1 (0.040 of the bar)
```
