# C/b seed-words-rankcut-level-composition: branch-free level-batched nested composition with rank cuts

Inventor worker of `explore--paid-inversion-climb` (climb instance b, seed pick from
`synth/W00/seed-seed-words.md` pick 2a). Root **Strips->Bands** (budget 42.67 x1 ms, 10t_direct, 0.5.35;
replaces arena 9.819 + eliminate 32.666 + seal 10.766 = 53.251). Build-free: Python 3 + numpy on the shared
captures only. Pins: decoder origin/master `10ffe9de12b6`, captures per `../../captures/MANIFEST.json`.

Status: **skeleton, in progress**.

## 0. Pick, budgets, holds

- Root `Strips->Bands`, budget 42.67 (`T.budget`), replacing arena 9.819 + eliminate 32.666 + seal 10.766 = 53.251.
  Narrower root `Strips->Induced` 31.90 (replaces arena + eliminate = 42.485).
- The seed (W00 pick 2a): process the container forest level-synchronously from roots (images in thin rows, or
  straddling); a strip's pieces = its container's pieces cut to the image by two rank queries on a global piece-start
  bitvector plus a bulk translated copy, stream-compacted; words as suffix references, distinct LONG band words
  flattened at seal; exact-chain fold pre-pass. Seed lb 15.2 / est ~48, unc 1.0, p 0.03. Seed kill test: simulate the
  level schedule; STOP if the level-synchronous work exceeds about 3x #4010's compositions.
- Holds (map/live.md): no live hold covers arena, eliminate or seal; `elim-order-expensive-steps` expired 16:11:45Z and
  is STOP. This body reads the shipped Strips only: it does not draw on Pass 1, the run records or `ret_start`, and
  builds no second producer of them. The exact-chain fold is the sibling task `seed-words-chainfold-nodebuild`; it is
  not re-priced here.

## 1. STOPs and records that bind this pick

- **L282 / #4010 nested strip composition** (stops-c.md:374): exact 233/233, 863,799 nodes against 1,802,974,
  1,052,020 compositions + 446,349 hops against 2,668,970 steps, but **1.971x** shipped build+elimination+seal (v2
  rescue 2.103x); callgrind 1.52x instructions, **2.57x** simulated mispredicts. Binding **MISP** ("where an image is cut
  depends on the data"). Rescue: cut work without adding data-dependent branches; price mispredictions beside steps.
- **L192 / L224** (stops-c.md:291, 306): branchless selection inside the elimination turns control dependence into data
  dependence on the next-node chain: 45% fewer mispredicts, 46-49% slower (BM1-BM6 1.05-1.34x). Binding **CHAIN**.
  Batching helps only where the elements of a batch are independent.
- **L16** (stops-a.md:306): 50% of step time is `join()`; 8 B SLP rules cut steps 33.7% and lost (dictionary 0.203 ->
  0.385 ns/row). Rule creation is the cost, not latency.
- **L246** (stops-c.md:325): per-strip fixed work 33 ns x 755,021; an arena-free producer saves <= about 2.2 ms.
- **L13** (stops-a.md:281): any replacement must keep random accesses <= m and the working set within Open's L2.
- Currency law (map/theory-structure.md section 2.7): one dependent access a level (1.33 ns L2 MLP, 4.45 L3) plus 8.65 ns a
  new band, plus detection.

## 2. The level schedule on the captures (the seed's kill test)

Script `scripts/rlc_census.py` (exact on the captures; x1 band counts equal production's `bands` on 8/8 blocks,
27,235 = 27,235). Per strip, x1 captures (8 blocks, 21,957 strips) / dev (8 blocks, 24,469 strips):

| quantity | x1 total | x1 per strip | dev per strip |
|---|---:|---:|---:|
| images inside one domain (container exists) | 17,791 | 0.810 | 0.760 |
| images in thin rows only | 1,050 | 0.048 | 0.072 |
| straddling images | 3,116 | 0.142 | 0.168 |
| strips in a strip-level dependency cycle (SCC of s -> every domain overlapping I_s) | 16,186 | **0.737** | 0.573 |
| flat pieces of all domains (the seed's piece-start bitvector content) | 162,067 | **7.381** | 6.890 |
| thin runs (the other global cells) | 16,638 | 0.758 | 0.889 |
| #4010 nested: nodes | 25,502 | 1.161 | 1.214 |
| #4010 nested: compositions | 30,650 | 1.396 | 1.330 |
| #4010 nested: entry hops | 15,770 | 0.718 | 1.088 |
| #4010 nested: kids | 67,982 | 3.096 | 3.166 |
| shipped elimination steps (production) | 84,488 | 3.848 | |
| shipped initial nodes (production) | 53,584 | 2.440 | |
| bands (= production) | 27,235 | 1.240 | 1.694 |

- Flat pieces / compositions = **5.29 (x1), 5.18 (dev)**: above the seed's 3x kill line before any discovery,
  ordering or word work is charged. Flat pieces / (compositions + hops) = 3.49 / 2.85.
- Piece levels (LF distance to the first thin row = word length): mean 36-148 a block, max 128-1,606; 44% of x1 pieces
  are at level >= 64. A level-synchronous fill by word length has hundreds to 1,606 levels a block.
- The container forest is not a schedule: 73.7% of x1 strips (57.3% dev) sit in one giant strongly connected
  component of the strip dependency graph (largest SCC 2,867 of 3,448 strips on x1-b1). Every cycle passes through a
  straddler (the inside-only subgraph is a forest of depth <= 42). A straddler's pieces need its overlapped domains'
  pieces, which need its own. The seed's "roots first" order exists only at sub-strip granularity.

## 3. Candidates

(pending)

## 4. Conclusion

(pending)

## 5. Witness and reproduction

(pending)
