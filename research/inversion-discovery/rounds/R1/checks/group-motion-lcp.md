# R1 check / group-motion-lcp — independent adversarial check

Status: RUNNING (checkpoint 2, D-space simulation on 13 blocks) 2026-12-24. Build-free. Checker scripts/outputs:
`rounds/R1/checks/group-motion-lcp-check/`. Candidate: `rounds/R1/group-motion-lcp.md` (FINAL, CONDITIONAL
for V5-D direct under A1: +12.39 ms all-located / +12.72 UB vs bar 10.58 -> margin +1.81 / +2.14 ms).

## Question
Refute or confirm the CONDITIONAL verdict and the STOP verdicts. (1) exactness: laws G1-G7, the V5-D band
certification lemma, the locatability recurrence, the COPY-link resume, primary row, periodic blocks, RLE1, CRC;
small exhaustive binary/ternary blocks with every origPtr. (2) charging: list uncharged operations; recompute the
decisive counts on >= 3 captured blocks; recompute cost and saving against the right budget.

## Plan
1. Exhaustive small blocks (all binary/ternary strings to n ~ 10-12, every rotation = every origPtr, periodic
   included; LIMIT 1-2 so thick runs exist): G4 iff, brk <= lcp+1, G6, G7, band-certification lemma with bands
   from a copy of map/open-structure/verify.py (arena + right-end elimination + seal).
2. Executable D-space simulation of V5-D on real captured blocks (bands from the verify.py mirror, links =
   Psi_R in D coordinates, A1 parse from oracle): pre-pass piece motion with band-bitmap + link-difference
   certification, location by offset, COPY rewrite, then the main chase; check output == T and count every
   link read, piece-step, split (by cause: band boundary vs row break) and split probe.
3. Independent recomputation of greedy4 counts on >= 3 blocks (own LZ77 / group / selection code).
4. Re-price with the added charges; sensitivity of the direct margin.

## Design-level findings so far (to be quantified)
- D1 (exactness, law statement): G4's "iff" is only proven for J <= lcp[x+1] (same F-bucket); at J = lcp+1 two
  rows in adjacent buckets can stay adjacent while psi^J(x+1) is a head (last c of L directly followed by first
  c'). Irrelevant to V5-D (sp is capped at l <= lcp) but the law as stated is false; to be shown on small blocks.
- D2 (uncharged, value): the candidate prices piece-steps/splits by ROW rigidity; in D-space the band test also
  fails at band boundaries that are not translation breaks (map: final nodes are 1.42x the minimal pieces).
  Every such boundary inside a rigid piece forces an extra split, extra head link reads and lost chase saving.
  Unmeasured by the candidate ("Not replayed").
- D3 (uncharged, cost): per piece-step the pre-pass must advance the piece's text level by the band's word
  length (lens[code]; LONG codes need the slot) and test the phrase end; per piece one loop-exit mispredict;
  per member one location event.
- D4 (design obligation): Open's chase has 96 sentinel anchors at fixed D-ranks and accepts only taken == m
  and one 96-cycle; COPY jumps skip visits, so anchors must avoid skipped visits and the count must add the
  skipped visits. Solvable cheaply (anchor at COPY rows), but not in the candidate.
- D5 (pricing risk): piece-step priced at h + 0.67 (plain chase hop + L1 bit test). The analogous per-step
  bookkeeping in the twin screen (#283) measured 3.213x the plain chase on the VM.

## Checkpoint 2: executable D-space mechanism (v5d.py) on 13 real blocks
- `openmirror.py` builds R, arena, elimination, seal, links = Q o tau from (L, p) only (adapted from
  map/open-structure/verify.py); its tour reproduces T on blocks 1, 47, 218 (t_mirror.py).
- `v5d.py` = own A1 parse (own LPF/greedy/groups/selection; sp by explicit isa differences, NOT brk) + the V5-D
  pre-pass in D-space (head/tail link reads, band bitmap + link-difference certification, bisection splits,
  location by offset at A1 level f_i, leader dictionary, y_last reads) + COPY main chase.
- Block 1 and S12 (47 120 194 85 5 41 359 367 305 321 399 387): parse counts == greedy4 on all 13 keys,
  0 mismatches; output == T on 13/13; tracked D-ranks == oracle at every step (0 mismatches).
- S12 counts (sim vs candidate model): piece-steps 88,714 vs 88,626 (+0.1%); pair splits 5,071 vs 5,061, of
  which only 2 are spurious band-boundary splits (D2 refuted as a material effect); split events 2,775
  (band 288, diff 2,487) vs 5,061 charged mispredicts; split reads 4,892 vs 10,122 charged; total link reads
  saved 138,230 vs model 126,858 (model conservative by 9%); spells saved 263,268 vs model 265,234 (model
  over-counts 1 partial y_last spell per leader: 1,966 = leaders).
- First-draft bug of mine (recorded as a design obligation): the final step must also apply the band test;
  a newly located member can have a different word length from the head at the phrase end.
