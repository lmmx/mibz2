# W2 worker: the retained-set frontier as a function of the cell price

Angle: map every exact retained set X between Open's R (thin rows retained, no cells in thin regions) and the
separator class X_c (cells everywhere), price each with the frozen MODEL and W1's consumer terms, and find the
break-even cell price c* at which the net reaches the 9.80 ms x1 bar. Deliver the frontier and the (set, c) targets
the two SPI kernels must beat. Flag any set with c* >= 2.0 ns (the measured gather-free K-T16 floor).

**Result.** No retained set reaches c* >= 2.0 ns at W1's central consumer. The frontier is flat and peaks at the
separator classes: X = {',', '['} + p has c*_allin = **1.867 ns** a forward cell [0.68, 2.63], ',' alone 1.805
[0.66, 2.52], on full TRAIN (117 blocks). "All-in" means the cell price must also pay for the trie and the
dictionary. Every move toward Open's R loses: hybrids (separator rows plus some of Open's thin rows) give up at
least 2.07 ns of budget for each forward event they save, and per-block class choice is worth at most +0.10 ms x1
for c <= 2.0.
The composition variant (keep Open's constructor and induce Psi_X from Psi_R) crosses the bar at 0.94 ns with its
exact event count and no dictionary, and at <= 0.35 ns with any dictionary. Run heads, depth caps and the other
byte, multi-byte and string classes (37 families censused) are all dominated. Two numbers clear 2.0 only conditionally:
- the frontier optimum when the consumer is 30% cheaper than W1's (2.14-2.22 all-in);
- a hypothetical constructor with one event per prefix-trie node instead of per cell (2.69-2.74 all-in, 2.09 with
  the dictionary priced separately). No exact operation with that property is known.

Three invariants explain the shape:
- **N1.** For every X, the forward constructor's events are at least r. The floor sits on the psi pieces, not on the
  rows that are traversed.
- **N2.** The forward cell tree is a forest of chains. It branches only 0.086-0.126 r times for every family on
  TRAIN (0.097-0.131 r on DEV), and that count is bounded by an X-independent 0.219 r.
- **N3.** The exchange rate above: at least 2.07 ns of budget lost per event saved by retaining thin rows.

Evidence: E0 throughout, exact counts on the captures. T, sa and lcp are used as oracles to count the events of a
defined run-only constructor. That constructor (`gen_fwd.py`) rebuilds T exactly on 468/468 TRAIN block-family runs (4
families x 117 blocks) and matches every count. No timing was taken. HELD was never read. DEV (12 distinct blocks, ord % 50 == 0) is used only for the
regime note in s8. The s7 bodies are priced
in s9's FROZEN forecast: one sub-bar body (RSF-1, the frontier optimum) and five STOPs.

## 1. Inputs read and the exact assumptions of the rows touched

Read: `README.md` (rules 1-9), `model/MODEL.md` (frozen s0-s7 plus the Corrections: removed-visit credit 1.956 with
links wired, L3 4.45 ns already MLP-inclusive, LZ77 K units), `model/CLOSURES.md`, `waves/W1/RANKING.md` (S1, the
completeness critique), `waves/W1/interval-maps.md` and its scripts (`ivm.py`, `spi_build.py`, `fwd_build.py`,
`pricing.py`, outputs), `map/open-route.md` s0, `model/inputs/pic-vocab_prices.md` (word-copy prices). From the
prior campaign (ref `ph`): `principal/notes.md` P9.3, P10, P10.2, P11.1, P12, and `rounds/R3/adaptive-retained-set.md`.

| row / STOP | exact assumption | binding | what this angle does with it |
|---|---|---|---|
| SPI by induction (CLOSURES W1) | single-byte classes; events priced at P9.3 2.85-3.5 ns; dictionary by trie walk 1.1 ns/B or by segments | events >= max(r, N_frag); Lambda 5x Open's | prices the whole class frontier (17 classes, greedy byte search, per-block choice) as a function of c, and gives the break-even per family. Not reopened: no set clears 2.0 at W1's consumer |
| X subset of R / composition (CLOSURES W1; principal's 1.15 ns) | Psi_X induced from Psi_R jumping thick regions with Open's bands; event count = N_frag_R = 15.53 M x1 (a lower bound); no dictionary term | >= 0.942 fragments per thin run | exact induction count (1.310 per thin run, 19.36 M x1), the missing dictionary, and X not a subset of R (97.1% of comma rows are in thick runs). Closed (s7 RSF-2) |
| adaptive retained set (R3) | subsets of R, by eliminating thin runs | +2.84 bands and +26 steps per removed width-1 run | the frontier here runs in the other direction: supersets of X_c toward R. Same lesson: removing or keeping thin runs never pays |
| retained-set width / per-block LIMIT (CLOSURES W1) | Open's construction, LIMIT varied per block | oracle <= +2.22 ms x1 | per-block choice of separator class is the analogue for SPI: <= +0.3 ms x1 (N4) |
| P8 forward band simulation / P10 prefix reuse / K-T16 (s6; P10, P11.1) | lookups that simulate bands over Open's R | P10 native 1.32-1.40x Open's replaced stages; per-band handling 25-40 VM ns; K-T16 floor 1.99-2.08 ns/lookup (VM); reopen below 2 ns/lookup or below 0.411 x P8 lookups | the Open end of the frontier is this family. My cell count for Open's R (6.90 M x1) sits above P10's 4.96 M own lookups, so it reopens nothing. Every lookup-class price used below is at or above K-T16 |
| front C-blindness (CLOSURES W1) | the front decides only L-order and bucket facts | 0.024% of literal links decidable early | all frontier sets need F-side facts (prefixes), so none can be emitted by the front |

## 2. Objects, definitions, scripts, witnesses

Everything is under `waves/W2/retained-set-frontier/`. Outputs are in `out/`.

| script | what it does |
|---|---|
| `frontier.py SSET 'SPEC ...' ID...` | census of one family per block (JSONL): V, p_self, p_G, p_Q, D, Lambda, word-length classes, E_fwd and its parts, prefix-trie nodes, E_bwd, N_frag, r; for comp: E_comp at R' level; for cap: the depth-pass count |
| `gen_fwd.py SSET SPEC ID...` | **exact run-only forward constructor for any X that is a union of whole L runs**. It is W1's `fwd_build.py` with three changes: start pieces are X runs, a cell is final when its landing run is in X, and X-ranks count X runs. It spells T and compares every count with `frontier.py` |
| `price.py JSONL...` | MODEL pricing of every family (formulas in its docstring and in s5) |
| `envelope.py JSONL...` | net(c) per family, the envelope, exchange rates against SPI(','), per-block oracle class choice |
| `greedy.py HEX ROUNDS ID...` | greedy add/remove over the top-40 bytes, maximising c*_allin |
| `causes.py`, `blr.py` | first-fail decomposition of cell heads; the X-independent branching bound B_LR |
| `bodies.py PRICEJSON JSONL...` | the s7 body arithmetic (constructor, consumer, removed, net and range) -> `out/bodies.txt` |
| `run_train.sh`, `run_gen.sh` | full TRAIN census (4 chunks, 2 processes, about 8 min a chunk pair on the loaded VM); the TRAIN exactness witness |

**Definitions.**
- X always contains p. X-rank is the rank in row order.
- psi pieces are the r F-side intervals [lfst_j, lfst_j + len_j) on which psi translates into L run j.
- A **forward cell** is a maximal run of row-adjacent rows y with:
  - equal step k (steps since the origin X row);
  - equal prefix (the k bytes read since the origin);
  - consecutive origin X-ranks;
  - the same psi piece;
  - the same X-membership of psi(y).

  Every row lies in exactly one cell, at exactly one step. This is precisely the event that `fwd_build.py` counts
  (cut at lfst, translate, extend the prefix trie, final on landing in X).
- E_fwd is the number of cells. E_lit counts the step-0 cells whose image lands in X: one-byte words, which the
  front's queue order and the literal-band merge provide in Open, so they are not charged. E_ch = E_fwd - E_lit.
- nodes are the distinct prefixes (prefix-trie nodes).
- E_bwd counts backward origin-tracked cells (W1's `spi_build.py` count). N_frag counts backward fragments.
- Scale: x1 = TRAIN totals x 26,567,581 / TRAIN Open visits = 2.0371. r x1 = 15.549 M.

**Families.**
- `open`: Open's LIMIT-16 R.
- `sep:C`: {L in C} + p (17 classes; greedy byte search).
- `hyb:,/rule`: comma rows plus Open's thin runs selected by a rule: all, width >= 2/4/8, width <= 1/2, L byte
  digits or '-', L byte A-Z, F-bucket digits.
- `heads`: run heads (toehold rows).
- `sepheads:,`: comma rows plus every run head.
- `cap:C/K`: separator rows plus rows at depth K, 2K, ... after the last separator (K = 8 to 96).
- `str:,"`: the two-byte string separator.
- `comp:C`: composition, Psi_X induced from Psi_R' with R' = R u X.

**Witness commands** (from `waves/W2/retained-set-frontier/`, UC_DATA as in `tools/blocks.py`):

```
python3 frontier.py x1 'sep:, open comp:,' 0     # sep:, E_fwd 93348 nodes 63118 E_bwd 186294 N_frag 102500 V 31118 p_self 5253 D 2895
./run_train.sh && python3 price.py out/train-c*.jsonl > out/train.price.txt   # s5 table; JSON written as out/train-c0.jsonl.price.json, kept as out/train.price.json
python3 envelope.py out/train-c*.jsonl                           # out/train.envelope.txt (N3, N4)
./run_gen.sh                                                     # out/gen-train.jsonl, 468/468 exact, 0 count mismatches
python3 blr.py $(seq 0 116) ; python3 causes.py x1 'sep:,' 0 37 90   # N2
python3 greedy.py 2c 4 $(seq 0 10 110)                           # out/greedy-comma.jsonl (N4); 3a for ':' -> greedy-colon
python3 bodies.py out/train.price.json out/train-c*.jsonl        # out/bodies.txt (s7, s9)
python3 frontier.py distinct @fams-dev.txt 0 500 1000 1500 2000 2500   # and 250 ... 2750: DEV regime
```

## 3. Exactness of the counts

- **Census against W1's constructors.** On block 0, `frontier.py` reproduces W1's `fwd_build.py` and `spi_build.py`
  for ',' exactly: E_fwd 93,348, nodes 63,118, finals 5,308 (= raw pieces), E_bwd 186,294, N_frag 102,500,
  V 31,118, p_self 5,253, D 2,895, Lambda 120,673. Pooled over TRAIN, ',' reproduces W1:
  - V/m 0.2723, pieces/m 0.0585 (6,515.8/blk), D 3,619/blk, Lambda 153.1 KiB/blk, LONG 0.840, links 119 KiB;
  - E_fwd/r 1.838, nodes/r 1.235, E_bwd/r 3.500, N_frag/r 2.038;
  - consumer 31.50, fixed 34.22, budget 51.60.
- **Generalised run-only constructor.** `gen_fwd.py` builds Psi_X from (runs, p, X-run flags) only. It spells T
  exactly, and its forward events, trie nodes, V, maximal pieces and words equal `frontier.py`'s:

  | family | TRAIN blocks exact | count mismatches | non-jumped/r |
  |---|---:|---:|---:|
  | `open` | 117/117 | 0 | 1.110 |
  | `sep:,[` | 117/117 | 0 | 0.577 |
  | `hyb:,/w>=8` | 117/117 | 0 | 0.573 |
  | `hyb:,/all` | 117/117 | 0 | 1.023 |

  Single psi pieces are 0.9075 r. W1 already showed exactness on 351/351 forward runs for ',', ':' and ',:'.
- **Families that are not a union of runs** are counted by the oracle formula only: heads, cap, str, sepheads. I
  state their event counts as **lower bounds for a constructor that knows X**. For cap, a one-pass constructor
  cannot know X-rank continuity across cap rows, and the depth pass that finds X costs 77,792 events against the
  main pass's 92,026 on block 0. None of these families is near the frontier.

## 4. New invariants (TRAIN, exact)

**N1. The event floor sits on the psi pieces and does not depend on X.** Every psi piece holds at least one cell, so
E_fwd(X) >= r for every retained set X.
- Retaining rows cannot push events below r. It changes events only through chain lengths (s N2) and by turning
  step-0 cells into literal finals.
- Measured E_fwd/r on TRAIN:
  - hyb:,/all 1.092;
  - open 1.299;
  - sep:,: 1.631; sep:,{[ 1.684; sep:,[ 1.755; cap:,/64 1.810; sep:, 1.838; sep:: 2.299;
  - heads 5.673 (12 blocks: sep:] 8.77).
- Chargeable events E_ch = E_fwd - E_lit fall below r only when most retained rows are literal: Open 0.443 r,
  S u R 0.236 r. That is the P8/P10 regime, whose cost moves to per-band handling (P10).

**N2. The forward cell tree is a forest of chains, and its branching does not depend on X.**
- Roots are the step-0 cells and leaves are the finals. Each non-final cell's image lies in one L run and is cut
  only at the psi-piece boundaries inside that run.
- If cells never merge, E_fwd = roots + parents + branchings, where branchings = finals - roots.
  - `causes.py` confirms that merges are negligible. On block 0, the 'piece' cuts for ',' are 5,040 against
    finals - roots 5,021, and the first-fail causes are depth 63,348, node 24,960, origin 0, piece 5,040.
- Branchings are bounded by B_LR, the number of psi-piece boundaries strictly inside L runs. B_LR is a property of
  the BWT, not of X: **B_LR/r = 0.2188** pooled over TRAIN (0.180-0.255 per block; `out/blr-train.jsonl`).
- Measured branchings/r:

  | family | TRAIN branchings/r | children per parent |
  |---|---:|---:|
  | sep:, | 0.096 | 1.055 |
  | sep:,[ | 0.096 | 1.058 |
  | sep:,{[ | 0.100 | 1.064 |
  | sep:: | 0.093 | 1.043 |
  | sep:,: | 0.101 | 1.067 |
  | hyb:,/w>=8 | 0.090 | 1.058 |
  | cap:,/64 | 0.096 | 1.056 |
  | sep:" | 0.096 | 1.069 |
  | hyb:,/w<=2 | 0.126 | 1.262 |
  | hyb:,/all (S u R) | 0.091 | 1.686 |
  | open | 0.086 | 1.251 |
  | heads | 0.095 | 1.020 |

  Children per parent is (E_fwd - roots) / (E_fwd - finals). It exceeds 1.07 only for the sets dominated by step-0
  literal cells (Open, S u R, w<=2), whose chains are short. On DEV the branchings/r are 0.097-0.131.
- **Consequence.** For every separator class, about 94% of events are single-child chain steps. A
  "sequential continuation into the next psi piece" (no search) can absorb only the branchings, about 0.1 r or 5%
  of events. The other events are chain steps, each needing its landing run's first psi piece. That is a
  run-id-direct record read (`first_piece[landing run]`, stored with the piece record) plus a scan over the 0.22
  boundaries a run holds on average. It is not a search, but it is one dependent load of an r x 16 B record table
  (about 1 MiB a block, beyond L2) per event. That is the operation the cell kernel has to price.
- **Why the prefix-trie floor is out of reach.** A cell head is a row whose row-adjacent predecessor fails one of
  the five cell conditions. For ',' on block 0 (`causes.py`), the first failing condition is depth for 63,348 heads
  (67.9%), prefix node for 24,960 (26.7%), psi piece for 5,040 (5.4%), origin 0 and landing 0. So the rows of one
  trie node at one depth are interleaved in row order with rows at other depths and nodes. Per-node processing would
  need a set operation (a gather or a sort by node), not an interval cut, and that is the priced scatter class. The forest (run-level path compression) is the only
  known way to skip chain steps; W1 reports non-jumped events of 0.601 r for ',', and here 0.577 r for ',['.

**N3. The exchange rate: retaining thin rows costs at least 2.07 ns of budget per forward event saved.** Against
SPI(','), on TRAIN, with full recomputation:

| family | dV/m | dE_ch M x1 | dB ms x1 | rate, ns lost per event saved |
|---|---:|---:|---:|---:|
| hyb:,/all (S u R) | +0.992 | -24.91 | -51.46 | **2.07** |
| hyb:,/w<=2 | +0.542 | -18.53 | -67.10 | 3.62 |
| sep:,{[ | +0.155 | -2.41 | -7.29 | 3.02 |
| sep:,: | +0.390 | -3.22 | -27.60 | 8.56 |
| hyb:,/w>=8 | +0.247 | -2.40 | -31.12 | 12.94 |
| sep:" | +0.947 | -4.98 | -63.03 | 12.65 |

On 12 blocks the other rules are worse still:

| rule (12 blocks) | rate, ns per event saved |
|---|---:|
| width <= 1 | 8.8 |
| width >= 4 | 16.0 |
| F-bucket digits | 16.7 |
| width >= 2 | 19.2 |
| L byte digits | 15.5 |
| L byte A-Z | 44.8 |
| sepheads | 15.8 |

The mechanism is N1 and N2 together.
- A retained thin run keeps its landing cell. Retention removes only downstream chain steps.
- Each retained row costs at least wire_row 0.214 + hop 0.85-1.20 + spelling 0.61 + tape 0.15, about 1.8-2.2 ns.
- A retained thin run in self coordinates adds about one piece (Q' becomes random), and a piece costs 25.15 ns
  (seal 13.0 + sort 3.5 + wire 8.65).
- Every family's net at c >= 2.07 is below the bar except the P8/P10 control (N7), so hybrid retention never lifts
  the frontier to the bar.

**N4. The byte-class frontier is flat near ','.**
- The greedy search over the top-40 bytes, maximising c*_allin on 12 blocks, starts at ',' (1.706) and stops at
  **',['** (1.761). Its next moves were all worse: -'[' 1.706, +']' 1.677, +'w' 1.677. On full TRAIN, ',[' gives
  1.867 against ',' 1.805.
- Started from ':' (1.181), the greedy stays there.
- The per-block oracle choice among the 7 TRAIN separator classes (sep:, ,[ ,{[ : ,: ,:{}[] ") adds at most
  +0.10 ms x1 for c <= 2.0 and at most +0.44 for c <= 4.0. It picks ',[' on 117/117 blocks for c in [1.5, 2.0]. On
  12 DEV blocks it adds at most +0.01.
- So class choice is not a lever, and neither per-block selection nor multi-byte search moves c* by more than
  +0.06 ns.

**N5. Depth caps gain only through the >64 B spelling class.**
- cap:,/64 against ',': -0.44 M events and +0.97 ms of budget, entirely because 0.386 M x1 visits leave the 9.6 ns
  >64 B class.
- A chunked spelling format captures that gain without changing X.
- The cap itself needs either a depth pass (0.85 x E_fwd on block 0) or coalescing that is blind to X-rank. Charged
  with the depth pass, c* falls to about 52.56 / (28.15 x 1.85) = 1.0.
- Shorter caps are worse: K = 48 gives 1.44, K = 32 1.29, K = 16 -0.10, K = 8 -2.11 (12 blocks).

**N6. The composition's exact event count, and its missing terms.** Psi_R' for R' = R u X_c has 1.003 self pieces
per thin run (Q is random). Forward induction over those pieces takes **E_comp = 1.310 events per thin run =
19.36 M x1**, which is 1.25x the I5 lower bound (N_frag_R 15.53 M).

| reading | break-even c (ns per event) |
|---|---:|
| principal's arithmetic, (85.12 - 31.50 - 25.62 - 9.80) / 15.53 | 1.172 ("~1.15" is a rounding; W1's -26.4 at 3.5 ns reproduces as -26.36) |
| exact count, no dictionary | **0.940** |
| exact count, copy-on-branch dictionary (11.47 ms) | 0.347 |
| exact count, W1 segments dictionary (14.66 ms) | 0.183 |
| exact count, W1 trie-walk dictionary (60.3 ms) | -2.18 |

Further terms the arithmetic omitted:
- X_c is not a subset of R: 97.1% of comma rows lie in thick runs. Open's constructor must run on R', which
  changes its arena (sign unknown).
- Each induction event needs a band lookup and a queue/run lookup, about 2 x K-T16.
- Dictionary-free spelling (concatenating Open's codes) leaves Open's per-event spelling unremoved: removed
  85.12 - 31.5 = 53.62, consumer 31.50 - 9.28 = 22.22, fixed 25.62, so B = -4.02 and the net is below the bar at
  every c >= 0.

**N7. A spelling-regime credit hidden in the consumer terms.** W1's per-class spelling prices (17-32 B words at
0.79 ns, 33-64 B at 1.03 ns) applied to Open's own R give 22.52 ms against Open's measured 31.51. Open pays its
LONG path (9.6 ns) for every word over 16 B.
- That **8.99 ms x1 credit (TRAIN; 10.15 x1-eq on DEV)** is a slot-price change applied to Open's own words, not a
  retained-set effect. If Open may adopt the wide slots, removed spelling falls from 31.5 to 22.52 and every
  family's B falls by the same 8.99 (TRAIN).
- It alone lifts the Open/P8-control row to c* 2.73. Without the credit the row reads 1.43 (TRAIN) and 1.80 (DEV),
  inside the closed P8/P10 family.
- If the checked SPI consumer treats wide-slot spelling as something Open could have too, every SPI budget loses
  8.99. For ',', c* falls by 0.31 to 1.49.

## 5. The frontier (TRAIN, 117 blocks, x1 ms, MODEL prices + W1 consumer terms)

**Pricing** (`price.py`). Removed is the full lane, 127.12 [106.22, 131.32]: arena 9.8, eliminate 21.4, seal 10.8,
wiring 20.42, tape 4, chase 29.2, spelling per event 31.5 [14.8, 31.5].

Consumer:
- wiring = min(self-iota: V x 0.214 + p_self x 8.65; Open-style: V x 0.501 + p_G x KB x 8.65). KB = 1.433 = Open
  bands / Open p_G. 0.501 = 0.214 + 7.63/26.57 (cold-link stall).
- chase = V x 0.85 [0.65, 1.10] when links <= 256 KiB/blk, 1.10 [0.98, 1.20] up to 512 KiB, else 1.20 [1.10, 1.40].
- tape = 4.0 [3, 5] x V/m.
- spelling = <= 16 B 0.61, 17-32 B 0.79, 33-64 B 1.03, > 64 B 9.6 (lo 0.48/0.66/0.90/8.6, hi 0.61/1.29/1.53/14.11).

Fixed:
- index 8.6 [5, 12] (none for comp);
- piece sort P x 3.5 [2.85, 4.1];
- piece seal P x 13.0 [8.65, 13.0], with P = p_self (self form) or p_G x KB (G form).

Break-even quantities:
- B = removed - consumer - fixed - 9.80.
- c*_allin = B / E_ch. This price must cover cells, trie and dictionary.
- c*_dictW1 = (B - nodes x 1.0 - Lambda x 1.1) / E_ch, at W1's B1 dictionary prices.
- c*_lb = B / max(r, nodes): a hypothetical constructor with one event per prefix-trie node.
- Consumer +-30% moves B by -/+ 0.3 x consumer.
- net(c) = B + 9.80 - E_ch x c.

| family | V/m | p_self/m | pieces M x1 (form) | D/blk | Lambda KiB/blk | LONG | links KiB/blk | E_fwd/r | E_ch M x1 | nodes/r | E_bwd/r | N_frag/r | consumer | fixed | B [lo, hi] | **c*_allin** [lo, hi] | c* at consumer -30% / +30% | c*_dictW1 | c*_lb | net at c = 0.5 / 1.0 / 1.5 / 2.0 / 2.85 / 3.5 |
|---|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---|---:|---:|---|
| open (P8/P10 control; N7) | 1.0000 | 0.5552 | 0.828 (G) | 839 | 30.6 | 0.064 | 435 | 1.299 | 6.90 | 0.193 | 5.822 | 0.567 | 76.22 | 22.26 | 18.84 [-16.24, 42.64] | 2.731 [-2.35, 6.18]; **1.43 without N7 credit** | 6.05 / -0.58 | 1.10 | 1.21 | 25.2 / 21.7 / 18.3 / 14.8 / 9.0 / 4.5 |
| cap:,/64 (X-known bound) | 0.2897 | 0.0606 | 1.610 (self) | 3,814 | 143.2 | 0.818 | 126 | 1.810 | 28.15 | 1.212 | 3.099 | 1.936 | 29.59 | 35.16 | 52.56 [21.02, 73.32] | **1.868** [0.75, 2.60] | 2.18 / 1.55 | -0.17 | 2.79 | 48.3 / 34.2 / 20.1 / 6.1 / -17.9 / -36.1 |
| **sep:,[** | 0.3133 | 0.0590 | 1.566 (self) | 3,616 | 149.1 | 0.739 | 136 | 1.755 | 27.29 | 1.197 | 3.422 | 2.014 | 31.93 | 34.45 | 50.94 [18.53, 71.85] | **1.867** [0.68, 2.63] | 2.22 / 1.52 | -0.28 | 2.74 | 47.1 / 33.5 / 19.8 / 6.2 / -17.0 / -34.8 |
| **sep:,** | 0.2723 | 0.0585 | 1.553 (self) | 3,619 | 153.1 | 0.840 | 119 | 1.838 | 28.58 | 1.235 | 3.500 | 2.038 | 31.50 | 34.22 | 51.60 [18.82, 72.15] | **1.805** [0.66, 2.52] | 2.14 / 1.47 | -0.30 | 2.69 | 47.1 / 32.8 / 18.5 / 4.2 / -20.1 / -38.6 |
| sep:,{[ | 0.4274 | 0.0611 | 1.624 (self) | 3,692 | 138.8 | 0.495 | 186 | 1.684 | 26.17 | 1.171 | 3.138 | 1.851 | 37.62 | 35.39 | 44.30 [11.28, 66.76] | 1.693 [0.43, 2.55] | 2.12 / 1.26 | -0.43 | 2.43 | 41.0 / 27.9 / 14.8 / 1.8 / -20.5 / -37.5 |
| sep:: | 0.3905 | 0.0634 | 1.684 (self) | 3,768 | 143.0 | 0.533 | 170 | 2.299 | 35.74 | 1.513 | 2.446 | 1.561 | 36.14 | 36.39 | 44.79 [12.13, 67.20] | 1.253 [0.34, 1.88] | 1.56 / 0.95 | -0.48 | 1.90 | 36.7 / 18.8 / 1.0 / -16.9 / -47.3 / -70.5 |
| sep:,: | 0.6628 | 0.0696 | 1.849 (self) | 3,670 | 108.5 | 0.106 | 289 | 1.631 | 25.36 | 1.104 | 2.373 | 1.406 | 54.21 | 39.11 | 24.00 [-6.35, 48.86] | 0.946 [-0.25, 1.93] | 1.59 / 0.30 | -0.88 | 1.40 | 21.1 / 8.4 / -4.2 / -16.9 / -38.5 / -55.0 |
| comp:, (RSF-2) | 0.2723 | 0.0585 | 1.553 (self) | 3,619 | 153.1 | 0.840 | 119 | (E_comp 1.310/thin run) | 19.36 | 1.235 | - | - | 31.50 | 25.62 | 18.20 [-7.98, 31.95] (removed 85.12) | 0.940 [-0.41, 1.65] | 1.43 / 0.45 | -2.18 | 0.95 | 18.3 / 8.6 / -1.0 / -10.7 / -27.2 / -39.8 |
| hyb:,/w>=8 | 0.5192 | 0.0893 | 2.374 (self) | 4,708 | 118.1 | 0.425 | 226 | 1.708 | 26.18 | 1.057 | 2.667 | 1.642 | 49.07 | 47.77 | 20.48 [-14.38, 48.55] | 0.782 [-0.55, 1.85] | 1.34 / 0.22 | -1.06 | 1.25 | 17.2 / 4.1 / -9.0 / -22.1 / -44.3 / -61.3 |
| sep:,:{}[] | 0.9730 | 0.0724 | 1.924 (self) | 3,594 | 105.3 | 0.059 | 424 | 1.534 | 23.66 | 1.085 | 2.354 | 1.374 | 71.87 | 40.34 | 5.11 [-26.28, 33.04] | 0.216 [-1.11, 1.40] | 1.13 / -0.70 | -1.69 | 0.30 | 3.1 / -8.7 / -20.6 / -32.4 / -52.5 / -67.9 |
| hyb:,/all (S u R) | 1.2643 | 0.5582 | 0.911 (G) | 893 | 11.4 | 0.152 | 551 | 1.092 | 3.67 | 0.080 | 2.319 | 0.238 | 93.54 | 23.63 | 0.14 [-39.91, 26.11] | 0.039 [-10.88, 7.12] | 7.69 / -7.61 | -1.14 | 0.01 | 8.1 / 6.3 / 4.4 / 2.6 / -0.5 / -2.9 |
| sep:" | 1.2190 | 0.0719 | 1.910 (self) | 3,321 | 100.9 | 0.048 | 531 | 1.518 | 23.60 | 1.062 | 2.363 | 1.337 | 88.64 | 40.11 | -11.43 [-47.00, 17.85] | -0.484 [-1.99, 0.76] | 0.64 / -1.61 | -2.33 | -0.69 | -13.4 / -25.2 / -37.0 / -48.8 / -68.9 / -84.2 |
| heads (toehold, RSF-5) | 0.5853 | 0.5853 | 6.900 (G) | 3,940 | 284.9 | 0.080 | 255 | 5.673 | 76.07 | 1.948 | 13.795 | 7.541 | 98.55 | 122.46 | -103.68 [-145.29, -45.59] | -1.363 [-1.91, -0.60] | -0.97 / -1.75 | -2.77 | -3.42 | -131.9 / -169.9 / -208.0 / -246.0 / -310.7 / -360.1 |
| hyb:,/w<=2 | 0.8144 | 0.4937 | 2.735 (G) | 2,041 | 40.5 | 0.254 | 355 | 1.340 | 10.06 | 0.270 | 3.096 | 0.902 | 79.09 | 53.73 | -15.50 [-52.25, 17.83] | -1.541 [-5.20, 1.77] | 0.82 / -3.90 | -3.04 | -1.00 | -10.7 / -15.8 / -20.8 / -25.8 / -34.4 / -40.9 |

The 12-block exploration (TRAIN ords 0, 10, ..., 110; `out/explore.price.txt`) covers the remaining families. All
are dominated. Their c*_allin values:

| group | family: c*_allin (12 blocks) |
|---|---|
| single-byte classes | `e` 0.84, `{` 0.97, `}` 0.83, `[` 0.85, `]` 0.64 |
| multi-byte classes | `,{}[]` 1.32, `",:` -2.26, `",:{}[]` -3.08 |
| depth caps | `cap:,/48` 1.44, `cap:,/32` 1.29, `cap:,/24` 0.83, `cap:,/16` -0.09, `cap::,/16` -0.20, `cap:,/8` -2.11 |
| hybrids | `hyb w>=4` -0.51, `hyb w>=2` -3.99, `hyb w<=1` -4.86, L byte digits -8.09, F-bucket digits -4.36, A-Z -0.89 |
| others | `sepheads:,` -8.36, `comp::` 0.53, `comp:,:` -0.54 |

The string separator `str:,"` on block 0 has E_fwd 102,369 against 93,348 for ',', with V 30,582 and Lambda
123,197, so it is dominated by ','.

**Envelope** (`out/train.envelope.txt`; the best family at each c, excluding the Open/P8 control):

| c (ns) | best family | net (ms x1) |
|---:|---|---:|
| 1.50 | cap:,/64 | 20.15 |
| 1.75 | cap:,/64 | 13.11 |
| 2.00 | sep:,[ | 6.17 |
| 2.25 | hyb:,/all | 1.69 |
| 2.85 | hyb:,/all | -0.5 |

- The envelope is at or above the bar up to **c = 1.87 ns all-in** (sep:,[ / cap:,/64).
- Above about 2.07 the best family is S u R. That is Open's end of the frontier (N3), where B is about 0.

## 6. Targets the two SPI kernels must beat

Kernel prices are E1 per-event all-in prices at i9 ten-worker residency, compared with the per-event column.
Budgets come from W1's consumer. The consumer is being re-checked; read the +-30% columns.

| kernel and set | events (x1) | budget B (ms x1) | per-event target, all-in incl. trie + dictionary | target with the dictionary separate (copy-on-branch) | at consumer -30% / +30% (all-in) |
|---|---|---:|---:|---:|---:|
| cell kernel, X = ',[' (frontier optimum) | 27.29 M forward cells | 50.94 | **<= 1.867** | <= 1.459 (dictionary 11.13) | 2.22 / 1.52 |
| cell kernel, X = ',' | 28.58 M | 51.60 | <= 1.805 | <= 1.404 (dictionary 11.47) | 2.14 / 1.47 |
| forest kernel, X = ',', uniform price per op (forest targets r + path compression 0.9075 r + non-jumped 0.601 r) | 39.00 M ops | 51.60 | <= 1.323 | - | - |
| forest kernel, X = ',', forest at 0.9 ns/run + 1.0 ns/compression | 9.35 M non-jumped events | 51.60 - 28.1 | non-jumped events <= 2.51 all-in | <= 1.29 | - |
| forest kernel, X = ',[' (non-jumped 0.577 r) | 38.63 M ops | 50.94 | <= 1.319 per op; non-jumped <= 2.55 with the forest at 0.9 + 1.0 | <= 1.31 | - |
| hypothetical per-prefix-node constructor, X = ',' | 19.21 M nodes | 51.60 | 2.69 | 2.09 | - |

The copy-on-branch dictionary is this angle's stated price (not measured): nodes x 0.5 [0.3, 1.0] ns plus
Lambda x 0.05 [0.03, 1.1] ns/B. Each trie node gets one byte appended, and the prefix is copied only at branches.

**Flags (rule: c* >= 2.0 ns).**
- None at W1's central consumer.
- Conditional flag 1: if the checked consumer is <= 0.7 x W1's, the frontier optimum's **all-in** c* is 2.14-2.22
  (',' to ',['). With a copy-on-branch dictionary charged separately the cell price falls to 1.74-1.81, again
  below the floor.
- Conditional flag 2: a constructor with one event per prefix-trie node would reach 2.69-2.74 all-in. No exact
  operation with that property is known (N2).
- The Open/P8 control reads 2.73 only through the N7 spelling credit; without it, 1.43. It is not a flag.

## 7. Bodies (MODEL s7 form, constructor first; x1 ms; central [lo, hi])

Price basis for every body:
- per-event central 2.85 ns (P9.3 realised AVX2 gather floor), lo 2.0 (K-T16 floor, VM), hi 3.5;
- copy-on-branch dictionary as in s6;
- MODEL s3.2's 1.3x margin on the constructor at the low end;
- lo = removed_lo - consumer_hi - 1.3 x constructor_hi; hi = removed_hi - consumer_lo - constructor_lo;
- every body's arithmetic is reproduced by `python3 bodies.py out/train.price.json out/train-c*.jsonl` (`out/bodies.txt`).

### RSF-1 SPI at the frontier optimum, X = {',', '['} + p, forward cell constructor (verdict: sub-bar; the open question belongs to the cell-kernel E1)

1. **Signature.** Front run records plus p -> forward cells (cut at psi pieces; a run-id-direct child piece from a
   16 B piece record {lfst start, L start, byte, first psi piece of the landing run}) -> pieces (domain X-rank,
   image X-rank, width, word id) plus a copy-on-branch dictionary -> iota links per piece -> 12-lane chase over V
   links -> one word spelled per visit -> RLE1/CRC unchanged. It replaces arena, eliminate, seal, wiring,
   edited_length/tape, chase and per-event spelling.
2. **Constructor (first):**
   - row->run index 8.6 [5, 12];
   - cells 27.29 M x 2.85 [2.0, 3.5] = 77.76 [54.58, 95.52];
   - dictionary: nodes 18.61 M x 0.5 + Lambda 36.40 MB x 0.05 = 11.13 [6.68, 58.65];
   - piece sort 1.566 M x 3.5 = 5.48 [4.46, 6.42];
   - piece seal 1.566 M x 13.0 = 20.36 [13.55, 20.36].

   **Total 123.34 [84.26, 192.94].**
3. **Consumer:** wiring 15.33 [13.29, 16.22] + chase 7.08 [5.41, 9.16] (136 KiB of links, L2) + tape 1.25 + spelling
   8.27 [7.02, 12.15] = **31.93 [26.66, 39.10]**.
4. **Removed 127.12 [106.22, 131.32]. Net = -28.15 [-183.70, +20.40].** Break-even per cell 1.867 all-in. At the
   K-T16 floor (2.0 ns, central everything else) the net is -4.96. Gap share: none at central; the free-constructor
   ceiling is the same +61 class as W1's.
5. **Traffic** (estimate from record sizes; index, tape and work as in W1 B1).

   | structure | KiB per block |
   |---|---:|
   | run records (8 B x r) | 510 |
   | row->run index | 220 |
   | piece records (16 B x r) | 1,020 |
   | prefix trie (5 B x node) | 381 |
   | dictionary (Lambda) | 149 |
   | links | 136 |
   | tape | 68 |
   | pieces (16 B x p_self) | 103 |
   | work | 100 |
   | **total** | **about 2.6 MiB** |

   With 0.88 MiB of output this exceeds 2 MiB, so no credit. W1's scaling estimate is about +1.3 to +2 B/B, not
   counted toward the bar.
6. **Exactness and malformed input.** `gen_fwd.py` is exact on 117/117 TRAIN blocks for ',['. Malformed input
   follows W1 B1:
   - refuse and fall back to Open when the covered rows do not sum to n, the tour does not close after V steps, or
     the block is degenerate (V < n/64, depth > 4,096, Lambda > 512 KiB, events > 6 r);
   - no TRAIN block trips: for ',[' the maxima are depth 849, Lambda 283 KiB and events 2.01 r, and the minimum V/n
     is 0.034 (against 1/64 = 0.016);
   - all tables are sized from n, r and byte counts before construction;
   - 64 B of dictionary and output slack for the wild copies.
7. **Closure rows.** This is the W1 SPI row at its best X. It does not meet that row's reopen condition (per-run
   events at sequential prices <= 0.9-1.8 ns all-in), because at least 94% of its events are chain steps with a
   dependent record load (N2).
8. **Witness:** `./run_train.sh && python3 price.py out/train-c*.jsonl` (row `sep:,[`), and `./run_gen.sh 'sep:,['`.

### RSF-2 Composition: keep Open's constructor and induce Psi_X from Psi_R' (STOP)

1. **Signature.** Open's front, arena, eliminate and seal on R' = R u X_c -> forward induction over Psi_R' (bands
   plus queue map; one band lookup and one queue/run lookup per event) -> X pieces plus dictionary -> SPI consumer.
   It replaces wiring, tape, chase and per-event spelling.
2. **Constructor (first):**
   - Open's kept stages: 0 change. Leaving the thick comma strips out of the arena has an unknown sign and is small.
   - induction 19.36 M x 2.85 [2.0, 5.7, the hi being two lookups] = 55.17 [38.72, 110.35];
   - dictionary 11.47 [6.88, 60.30];
   - sort 5.44 and seal 20.19.

   **Total 92.27 [63.46, 197.20].**
3. **Consumer 31.50 [26.51, 39.05].**
4. **Removed 85.12 [67.42, 86.12]. Net = -38.65 [-227.99, -3.85].** Break-even per event: 0.94 with no
   dictionary, 0.35 with copy-on-branch (N6). At the K-T16 floor the net is -22.19.
5. **Traffic.** Open's working set plus Psi_X pieces, links and a 153 KiB dictionary: above Open's, no credit.
6. **Exactness.** Rests on the induction count (oracle) and on Open's exact Psi_R. Malformed input: Open's checks,
   plus the V-step tour check.
7. **Closure rows.** The W1 "X subset of R / composition" row. Its reopen condition (<= 1.15 ns all-in by the
   principal's arithmetic) is replaced by **<= 0.94 ns per event before any dictionary**, below the K-T16 floor.
   STOP.
8. **Witness:** `python3 frontier.py x1 'comp:,' ID...`; the `comp:,` row in `out/train.price.txt`.

### RSF-3 Hybrid sets S u (R restricted to Z) (STOP)

1. **Signature.** As RSF-1, with Open's thin runs in Z retained. Self or Open-style wiring, whichever is cheaper.
2. **Constructor (first).** Best hybrid, hyb:,/w>=8: index 8.6 + cells 26.18 M x 2.85 = 74.61 + dictionary 9.65 +
   sort and seal 2.374 M x 16.5 = 39.17. **Total 132.03 [90.45, 192.34].**
3. **Consumer 49.07 [40.67, 58.21].**
4. **Removed 127.12. Net = -53.98 [-202.03, +0.20].** Break-even 0.78. The Open end, S u R, prices at -1.28
   [-60.69, +28.11] (+1.84 at 2.0 ns). It holds that value only through the N7 spelling credit; without it,
   -10.3.
5. **Traffic:** links 226 KiB, otherwise as RSF-1; no credit.
6. **Exactness and malformed input:** `gen_fwd.py` exact on 117/117 for w>=8 and for S u R; malformed input as RSF-1.
7. **Closure rows:** R3 adaptive retained set, from the other side. The N3 exchange rate (>= 2.07 ns per saved
   event) closes the family at every c where any family clears the bar.
8. **Witness:** `python3 envelope.py out/train-c*.jsonl`, section 2.

### RSF-4 Depth-capped separator classes (STOP)

The best cap is cap:,/64. Under the X-known bound its constructor is index 8.6 + 28.15 M x 2.85 (80.21) +
dictionary 11.17 + sort and seal 1.610 M x 16.5 (26.57) = 126.54 [86.50, 195.32]. With consumer 29.59 the net is
-29.02 [-183.57, +20.13], c* 1.868 against ',' 1.805. The whole gain is N5: the >64 B spelling class, which a
spelling format can capture with X unchanged. Charging the depth pass that determines X (0.85 x events) gives
c* of about 1.0. STOP.

### RSF-5 Run heads (toehold rows) (STOP)

V = r = 0.585 m, but every word passes through runs whose heads are not adjacent. E_fwd is 5.67 r (76.07 M x1),
E_bwd 13.8 r, pieces 0.585 m in either coordinate, and Lambda 285 KiB/blk. The constructor at 2.85 costs 216.8 plus
fixed 122.5 plus dictionary 18.6: 357.86 [247.66, 502.99]. **Net -329.29 [-659.38, -199.10]** (-264.6 at 2.0),
c* -1.36. STOP.

### RSF-6 Per-block class choice (STOP)

An oracle per-block choice among the 7 separator classes adds at most +0.10 ms x1 for c <= 2.0 (+0.44 at
c = 4.0) on TRAIN, and at most +0.01 on DEV. The selection would also need a predictor. STOP.

## 8. Counterevidence, risks and regime

- **Cell prices realised in the closest native priors.**
  - P10.2's serial walk measured about 6 ns (VM) per own lookup. It is latency-bound: one dependent 32-byte load
    plus three compares. Each band start added 15-20 ns of control.
  - P10's per-band handling was 25-40 ns (VM). Its scalar realisations came to 1.32-1.40x Open's replaced stages,
    and that family is a STOP.
  - A cell kernel at <= 1.87 ns all-in must therefore be about 3x cheaper than the P10.2 serial lookup. It must also
    sit about 7% below the gather-free K-T16 floor (1.99-2.08 ns, VM). N2 says each chain step is one dependent
    record read, so it needs an operation that is not a lookup, or chain compression (the s6 forest).
- **Seal per piece.** The model charges 16.5 ns a piece (13.0 seal + 3.5 sort). Suppose SPI pieces cost like P10's
  per-band handling, 25-40 ns (VM, unconverted). Then the fixed term rises by 1.566 M x (8.5 to 23.5) =
  13.3-36.8 ms, and c* for ',[' falls by 0.49-1.35 ns.
- **Spelling credit (N7).** 8.99 ms of the SPI advantage could be available to Open. This needs the spi-consumer
  check.
- **Oracle counts.** E_fwd for families that are not a union of runs (cap, heads, str, sepheads) is a lower bound
  for a constructor that knows X. None is near the frontier.
- **Low end.** At the PMU spelling bound (removed spelling 14.8), every SPI budget falls by 16.7 ms and c* by about
  0.58 for ','. That is what drives the lo column.
- **Distinct regime** (DEV, 12 blocks: 0, 250, ..., 2750; `out/dev.price.txt`; units are x1-equivalent at Open's
  visit count, ratios only).
  - Open m/n is 0.219 and r is 116.3 K a block.
  - The SPI classes fall: ',' c* 1.538 (V/m 0.154, E_fwd/r 2.204, Lambda 274 KiB); ',[' 1.621; ',{[' 1.544;
    cap:,/64 1.519; ':' 1.177.
  - The Open end rises: the P8 control reads 3.63, or 1.80 after the 10.15 N7 deduction. S u R reads 3.07, or 0.50
    after the deduction.
  - Branchings/r are 0.097-0.131 and children per parent 1.04-1.06 for the classes.
  - So the regime moves the frontier's best point toward Open's R, which is the closed P8/P10 family. This repeats
    W1's regime inversion; no retained-set choice reverses it. The per-block oracle adds at most +0.01.

## 9. Forecast (FROZEN, 2026-12-26, before any HELD read; this inventor did not read HELD)

| key | body | constructor x1 | consumer x1 | removed x1 | net central | net [lo, hi] | break-even c (all-in) | WS KiB/blk | traffic | verdict |
|---|---|---:|---:|---:|---:|---|---:|---:|---|---|
| RSF-1 | SPI(',['), forward cells at measured floors | 123.34 | 31.93 | 127.12 | **-28.15** | [-183.70, +20.40] | 1.867 [0.68, 2.63] | ~2,690 | no credit, ~+1.3-2 B/B | sub-bar (E1 open: <= 1.867 all-in / <= 1.459 cells) |
| RSF-2 | composition Psi_X from Psi_R' | 92.27 | 31.50 | 85.12 | **-38.65** | [-227.99, -3.85] | 0.94 (no dictionary) | > Open's | no credit | stop |
| RSF-3 | hybrid S u R_Z (best: w>=8) | 132.03 | 49.07 | 127.12 | **-53.98** | [-202.03, +0.20] | 0.78 | ~2,700 | no credit | stop |
| RSF-4 | depth cap ',' / 64 | 126.54 | 29.59 | 127.12 | **-29.02** | [-183.57, +20.13] | 1.868 X-known; ~1.0 with the depth pass | ~2,600 | no credit | stop |
| RSF-5 | run heads (toehold) | 357.86 | 98.55 | 127.12 | **-329.29** | [-659.38, -199.10] | -1.36 | > 3,000 | no credit | stop |
| RSF-6 | per-block class choice | - | - | - | <= +0.10 over the best single class | - | - | - | - | stop |

HELD predictions for a checker (read HELD only after reproducing TRAIN). On x1 HELD:
- sep:, c*_allin 1.80 +- 0.15 and sep:,[ 1.87 +- 0.15;
- E_fwd/r 1.84 +- 0.09 (',');
- branchings/r 0.08-0.11 and B_LR/r 0.18-0.26;
- every hybrid exchange rate >= 1.9 ns/event;
- per-block oracle <= +0.5 ms x1;
- E_comp per thin run 1.31 +- 0.05;
- no family with central c*_allin >= 2.0.

On distinct HELD: sep:, c*_allin 1.54 +- 0.2, and branchings/r 0.09-0.14.

## 10. Decisions

- **The frontier is mapped and does not reach the flag.** The best exact retained set is a separator class (',['),
  with an all-in break-even of 1.87 ns per forward cell. Hybrids, composition, depth caps, toeholds, string
  separators, greedy multi-byte classes and per-block choice are closed by N1-N6.
- Targets handed to the SPI kernels (s6):
  - cell kernel <= 1.867 ns all-in per forward cell on ',[' (<= 1.46 with the dictionary separate);
  - forest kernel <= 1.32 ns per op uniform, or non-jumped events <= 2.5 ns all-in if the forest costs 0.9 + 1.0 ns
    a run.
- Closure-atlas rows proposed for model/CLOSURES.md (inventor-only):
  - "Retained-set frontier between X_c and R (hybrids, run heads, depth caps, string separators, per-block class
    choice)". Binding: N1 floor E_fwd >= r for every X; N2 branchings <= B_LR = 0.219 r (measured about 0.1 r), so
    events are chain steps; N3 exchange rate >= 2.07 ns per saved event (TRAIN; 1.94 on the 12-block subset); class
    choice <= +0.10 ms for c <= 2.0. Reopen only with
    an exact constructor whose events are per prefix-trie node, or by chain compression at <= 1.3 ns per op.
  - "Composition (Psi_X from Psi_R')": amend the W1 row's reopen from <= 1.15 to **<= 0.94 ns per event before any
    dictionary** (exact count 1.310 per thin run).
- N7 goes to the spi-consumer check: the wide-slot spelling credit (8.99 ms x1) must be attributed or removed from
  the SPI budgets.

## 11. Next questions

1. **Cell kernel (E1).** What is the all-in price of a run-id-direct chain step? That is one dependent 16 B
   piece-record load per event, about 1 MiB a block, beyond L2, with 12-16 independent chains for MLP. Is it below
   1.867 ns with the dictionary inside, or below 1.46 with it outside? N2 says 94% of events are such steps, so
   sequential continuation cannot carry the kernel.
2. **Forest kernel.** The forest is X-independent apart from its stops: targets r and compression 0.9075 r. Can it
   be built in the front's sequential per-byte pass at <= 0.9 + 1.0 ns a run? If so, the remaining 0.58-0.60 r
   non-jumped events must cost <= 2.5 ns all-in.
3. **Per-node construction.** Is there an exact operation whose work is per prefix-trie node (1.20-1.24 r) rather
   than per cell (1.76-1.84 r)? It would need to handle the non-contiguous rows of a node as a set. That is the only
   route here to a break-even above 2.0 at W1's consumer (2.09 with the dictionary separate).
4. **Consumer attribution (N7).** Does the SPI consumer's 17-64 B spelling (le32/le64 slots) need anything Open
   cannot have? If not, SPI budgets shrink by 8.99 and every target above falls by about 0.31 ns.
5. **Distinct regime.** The frontier's best point moves toward the closed P8/P10 end (on DEV, S u R reads 3.07 before the
   N7 deduction and 0.50 after it). Does a distinct-specific P10 measurement exist that would settle whether that end is still closed at
   the distinct per-band price?
