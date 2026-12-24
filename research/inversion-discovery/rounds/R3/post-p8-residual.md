# R3 post-p8-residual: where the Runs->Output time remains after P8, and the next structure

Status: FINAL (2026-12-24 ~17:35Z). Build-free (Python 3 + numpy on captures; sa/isa/T as counting oracles only).
Scripts and raw outputs: `research/inversion-discovery/rounds/R3/post-p8-residual/`.
Verdict: **PROMISING** for row-order prefix reuse in band construction (one cached band path). The literal residual,
the largest by class, has no acquisition or pass mechanism left that escapes its bounds (section 2).

## Question
Assume P8 replaces arena, elimination and seal. Which part of Runs->Output is left (Pass 1, P8 construction, wiring,
chase, spell/settle, split by visit class), how far is it from the 10 GB/s cap (Runs->Output 119.16 ms) and from the
R1 floors? Which exact mechanism reduces paid row acquisitions or removes a pass for the largest residual?

## 1. Ledger (x1 ms pf; `ledger.py ledger24.jsonl` -> `ledger.out`, steps updated to the exact native count)
Prices (map/prices.md s3 = stage_table.out pf rows): pass1 2.0462 ns/record; wiring 0.2212 ns/row + 3.760 ns/band;
chase 1.4331 ns/visit; spell_settle 60.427 ms = 0.4935 m (1.1224 ns/visit) + 0.2665 long_spells (9.4305 ns) + 0.24
out_bytes (0.0692 ns/B); rle1+crc 0.159 ms. P8 as the principal priced it (CONDITIONAL): dependent steps x {1.33
rand_hop_mlp_open_l2 10T, i9p:4961; 1.4331 chase pf} + 5.9209 ns/band finish (seal floor) + 7.7853 ns/strip F-piece
table (strip floor). Class shares of records/bands/steps come from 24 blocks (thin-run record split 1/w over its rows;
band costs split by row share) and are normalised to x1 totals.

| class | visits | bytes | pass1 | P8 steps | P8 finish | F-pieces | wire rows | wire bands | chase | spell m | spell long | bytes+check | total | ns/visit |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| ident-lit (streaks >= 32) | 11,467,407 | 11.47M | 17.93 | 0 | 0.79 | - | 2.54 | 0.50 | 16.43 | 12.87 | 0 | 0.80 | 51.87 | 4.52 |
| other literal | 10,205,506 | 10.21M | 7.47 | 0 | 1.93 | - | 2.26 | 1.23 | 14.63 | 11.45 | 0 | 0.71 | 39.68 | 3.89 |
| inline (2..16 B) | 3,186,535 | 17.56M | 2.07 | 1.53-1.65 | 1.56 | - | 0.70 | 0.99 | 4.57 | 3.58 | 0 | 1.23 | 16.2-16.4 | 5.1-5.2 |
| long (> 16 B) | 1,708,133 | 170.46M | 1.97 | 13.43-14.47 | 0.61 | - | 0.38 | 0.39 | 2.45 | 1.92 | 16.11 | 11.92 | 49.2-50.2 | 28.8-29.4 |
| thick strips | - | - | 3.97 | - | - | 5.88 | - | - | - | - | - | - | 9.85 | - |
| **total** | 26,567,581 | 209.70M | 33.41 | 14.96-16.11 | 4.90 | 5.88 | 5.88 | 3.11 | 38.07 | 29.82 | 16.11 | 14.66 | **166.8-168.0** | |

- **10 GB/s gap after P8: 47.6-48.8 ms** (cap 119.16). P8 saves 20.9-22.1 ms of Open's 188.90 at its allowance.
- Shares: literal 91.6 ms (55%; ident 31%, other 24%), long 29.5%, inline 9.7%, strips 5.9%.
- Floors: D1 13.85 ms (stores 3.565 + CRC 10.086 + record reads 0.196); a tour over all m at chase + wiring + spelling
  floors costs 52.5 ms; with every kernel at its floor the post-P8 body is still about 119 ms, at the cap. Kernel tuning
  alone therefore cannot close the gap with margin. A1 (inline-only tours, V >= n/16) and B2 (gap filling >= 23.7 ms for
  any R containing S_A; it charges visits and bands, not construction steps) are respected by every row above.
- **P8 step count correction (now confirmed natively):** 24-block fit 11.00M (steps = 0.3343 x put_bytes, rel-rms
  7.6%); the principal's native count is 11,244,755 = 0.423 m, against the screen's 0.553 m. The ledger above uses the
  native count. The principal's lower price of 1.15 ns is the 1T figure; pf is 10T, 1.33.
- Literal floor (P6: one random acquisition per identifier byte): about 2.0-2.5 ns per visit (record at floor + one
  MLP-L2 gather 1.33 + byte/settle 0.07 + wiring floor 0.215), so the literal excess is about 43 ms. It is kernel
  overhead above the acquisition (pass1 records 0.79 per ident visit, one spell code per visit), not extra
  acquisitions.
- Sensitivity: the measured literal code cost (~0.52 ns per code, psi-closure-decay) against the planner's 1.12
  moves about 13 ms from literal to inline/long. Primitive pass1 prices (thin run 0.86, thick strip 12.1) would put
  about 11.7 ms of pass1 on ident, not 17.9.

## 2. Literal residual: the listed mechanisms are already covered (rejected quickly)
- **16-bit fenced links (TicketWire-style), so the chase table fits in L2.** A literal link still needs 17-18 bits
  (narrow-links KILL: 26-30 bits per link; only 1 of 233 blocks has m < 65,536). Re-encoding is a step function of the
  source row and costs +0.37-0.61 ns/hop at 3 B or +0.82 ns with an 18-bit popcount (wired-link-encoding STOP). R2's
  3 B entries give 3.5-4.7 ms. STOP.
- **Literal bands chased through the thin queues without wiring.** Even free, this saves at most the literal wiring,
  4.80 + 1.73 = 6.5 ms. It adds a dependent tau/queue lookup per hop: 21.67M x 0.67-1.33 = 14.5-28.8 ms. STOP at the
  cost bound.
- **Chase+spell fusion for literal visits, removing the code pass for literals.** The ceiling is the literal spell
  m-part, 24.3 ms at planner weight or about 11.3 ms at 0.52 ns per code. Precedents: neon A3 (full fusion, -0.2% walk
  memory time, KILL) and the R2-A1 branchless 16-code literal speller (-16..18% walk, about 5-6% of whole decode,
  killed standalone). It is a kernel restructure and does not reduce acquisitions. CONDITIONAL at best; not chosen.
- **Second-level retained set only inside long-word regions.** census-tour 4.1 applies (any composition over R/q
  ranks pays >= 14.35M pieces; Q is rigid only on thin runs), as do DE Open^2 STOP and adaptive-retained-set's scope.
  STOP.
- **Move-structure hybrid through literal regions.** It inherits the RP move-directory STOP: it needs <= 0.3661 ns per
  charged access, which is unmeasured.

So the literal acquisitions are at P6/C1, and every pass-removal for literals is covered. The largest residual that
still has an **acquisition excess** is band construction: 11.24M dependent F-piece steps, 90% of them in long bands.
The principal's native measurement has since VM-rejected the P8 body at 1.35-1.8x Open's replaced stages: about one
8 ns dependent lookup per band-word byte. Without a cheaper construction, the whole post-P8 ledger falls back to
Open's 188.90.

## Mechanism (exact): row-order prefix reuse ("one-band path cache")
Process bands in row order inside each lane, with lanes = contiguous row segments (8-16 per block). Each lane keeps the
path of its previous band B: for steps i = 1..w_B-1, the row P_i = psi^i(x_last(B)) and the margin
mu_i = min(end(L-run(P_i)), p-1 if p lies in that run after P_i) - P_i. P8's F-piece lookup already returns the
strip, so mu_i comes free; P8 also uses margins for band heights. For the next band B' with first row x' and shift
g = x' - x_last(B) (g = 1 for row-adjacent bands, larger across thick gaps):
1. j* = the first i >= 1 with mu_i < g, found by SIMD compare over the cached margins plus tzcnt.
   r = min(j*-1, w'-1, w_B-1).
2. Reused prefix: P'_i = P_i + g and mu'_i = mu_i - g for i = 1..r (a vector add). Word bytes 0..r-1 of B' are B's
   bytes 0..r-1 (copied). The F byte at position r is read directly from the known row P'_r.
3. Own steps: from P'_r, B' runs P8's ordinary kernel for steps r+1..w'-1, followed by P8's finish (the step to the
   retained end row, thin-queue rank). The cache becomes B''s path.
Dependent lookups: sum_B (w_B - 1 - r_B) instead of sum_B (w_B - 1). Everything else (bands, words, ends, wiring) is
P8's, bit for bit.

## Exactness
- **Lemma (rigid shift).** LF(r) = C[L[r]] + rank_{L[r]}(L, r), so LF(y+k) = LF(y) + k whenever rows y..y+k lie in one
  L run. If [P_{i+1}, P_{i+1}+g] has no L-run head, then LF maps it rigidly onto [P_i, P_i+g], so
  psi(P_i + k) = P_{i+1} + k for k <= g. All LF images of one run lie in bucket L[P_{i+1}], so F is constant on
  [P_i, P_i+g]. Induction from P_0 = x_last, P'_0 = x' gives P'_i = P_i + g and F[P'_i] = F[P_i] for i < j*. For
  i < j*, P'_i lies in P_i's (thick) run and is not p (margin cap), so B' cannot end inside the reused prefix. The
  cache covers i <= w_B - 1 (cap). Past B's end, rigid motion would force P'_{w_B} into B's thin end run, i.e. w' = w_B.
- **Checked explicitly** (`verify_prefix.py`, 24 blocks, about 720K reused steps): (a) rows equal, (b) word bytes
  equal, (c) no retained row inside the reused prefix: all true. Tightness 1.0: wherever r < cap, step r+1 really is
  not a rigid shift, so the count is exact, not optimistic.
- Primary row: margins are capped at p, so a path reaching p always goes through P8's own step/finish. Cyclic wrap:
  text positions are taken mod n; sa[p] = 0. Periodic blocks: the lemma holds for any L, including multi-cycle LF.
  Band lists and words are P8's, so the R1 periodicity contract (one period plus copies, routed as today), RLE1 seams
  and CRC are untouched. This is a construction-only change and the output bytes are identical.
- Lanes: the first band of each row segment has no cache. That is exact and costs <= 16 un-reused bands per block.

## Counts (block ids, commands, raw outputs)
- Ledger: fit 22 178 136 77 3 30 57 116 19 89 160 204; held-out 248 411 375 270 223 280 341 395 240 299 361 423 (none
  from the P8 screens, census S12 or R1). `ledger_counts.py` -> `ledger8.jsonl`, `ledger8b.jsonl`, `ledger8c.jsonl`
  (= `ledger24.jsonl`); records, m and strips equal block-costs.tsv; bands = Open within 1; long visits = long_spells
  except block 375 (+11, known).
- Prefix reuse (`prefix_reuse.py` -> `prefix24.jsonl`; `verify_prefix.py` -> `verify24.jsonl`), same 24 blocks:
  P8 steps 1,136,209 -> own 416,165, **ratio 0.3663** (fit 0.3687, held-out 0.3639; per block 0.186-0.474). Reused
  720,044 steps (82% between row-adjacent bands, 18% across thick gaps). 30.9% of bands reuse something, 13.1% fully.
  For long bands the ratio is 0.359; 53.6% of long bands reuse >= 75% of their word. **x1: own 4.12M, reused 7.13M.**
- Composition with rigid-chain precomposition (`combo.py` -> `combo24.jsonl`; my own fragment model:
  fragment = L-run ∩ F-piece, single-target if psi(fragment) lies in one single-run piece; rigid fraction 0.68-0.73):
  chain-compressed 0.2991, reuse 0.3663, **both 0.1144** (product 0.1096; fit 0.1150 / held-out 0.1137). The two are
  close to orthogonal: x1 both = 1.29M lookups. With forward-band-sim's coarser model (0.4495 -> 5.055M), both would
  be about 0.382 x 5.055M = 1.93M.
- This is outside forward-band-sim's suffix-sharing memo (18.4% perfect, 8.2% single-slot) and R2 cut-orbit-bands'
  backward suffix sharing (16%). It shares prefixes between row neighbours, not suffixes.

## Charged budget (x1 ms pf; conditional allowances labelled)
| item | count | price (row) | ms |
|---|---:|---|---:|
| own dependent steps | 4,118,954 | 1.33 rand_hop_mlp_open_l2 10T (i9p:4961) .. 1.4331 chase pf: **CONDITIONAL, as P8** | 5.48-5.90 |
| reused entries: margin compare + row/margin shift + word byte (7 B/entry) | 7,125,801 | 0.017 word_copy_chunk32_byte 10T (i9p:4989): **CONDITIONAL proxy for SIMD compare/add** | 0.85 |
| reuse-scan exit, one mispredict per band | 827,858 | 3.65 branch_miss 10T (i9p:5146) | 3.02 |
| band finish (unchanged) | 827,858 | 5.9209 seal floor 10T | 4.90 |
| F-piece table (unchanged) | 755K strips | 7.7853 strip floor 10T | 5.88 |
| **construction with prefix reuse** | | | **20.13-20.55** |

- Against P8 at the same allowance (25.74-26.90): **saves 5.6-6.3 ms**. Against Open's replaced Strips->Bands (47.84):
  27.3-27.7 ms. Post-P8 body 161.2-161.6 ms; **10 GB/s gap 42.0-42.5 ms**.
- Combined with chain precomposition (1.29-1.93M lookups): step part 5.6-6.6 ms, saving 8.5-10.4 ms against P8, body
  157.4-158.5 ms. The chain table is unpriced (forward-band-sim's scope): **CONDITIONAL**.
- VM screen (reject-only arithmetic, the principal's numbers): break-even is <= 2.7-3.6 ns per original step all-in.
  Prefix reuse alone with own steps at the measured 7.1-7.9 ns, reused entries at 0.25-0.5 ns and a 17.8-cycle
  mispredict per band gives **3.4-3.8 ns: borderline, at or just above break-even**. Combined with chain compression:
  **1.7-2.4 ns, under break-even by 1.1-2.1x**. No arithmetic rejects it, so a native measurement is the next step.

## Verdict
**PROMISING** (exact, counted on 24 blocks with stable fit/held-out ratios, explicitly verified). Prefix reuse escapes
the premise of the P8 VM STOP: per-band-start forward simulation with one dependent lookup per band-word byte
(>= 12.07M x1). It also falls in the region the principal left open, below ~5M word-byte lookups without node
splitting (4.12M alone, 1.3-1.9M combined). It exploits co-travel without intervals, an arena or splits: one cached
path and a margin compare. It does not touch P6/C1 (literal acquisitions) or B2 (bands and visits are unchanged). It
is not a remedy for the literal residual, which stays at about 43 ms above its floor, all of it kernel overhead.
Even with the best construction, the 10 GB/s gap stays at 38-42 ms. That remainder is the literal tour/spell (91.6 ms)
and long spelling (28 ms), where the bounds leave only kernel work.

**Single most informative next step:** in the principal's native harness (fsim, piece-index 8-lane kernel), add a
row-segment-lane prefix-reuse mode: cache = the previous band's per-step (row, margin); j* by a SIMD compare of
margin >= g; shift-copy of the prefix. Time B on the VM against Open's replaced stages (205-300 us/block). Reject if
B_reuse > ~174 us/block (3.6 ns x 48.3K original steps). If it is rejected alone, run the same with rigid-chain
precomposition. Exact counts to reproduce: own steps = 0.3663 x steps (x1 ~4.12M); with chains ~0.114 (my model).

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R3/post-p8-residual
python3 ledger_counts.py 22 178 136 77 248 411 375 270 > ledger8.jsonl      # also 3 30 57 116 223 280 341 395; 19 89 160 204 240 299 361 423
cat ledger8.jsonl ledger8b.jsonl ledger8c.jsonl > ledger24.jsonl; python3 ledger.py ledger24.jsonl | tee ledger.out
python3 prefix_reuse.py 22 178 136 77 248 411 375 270   # (x3 batches) > prefix24.jsonl
python3 verify_prefix.py 22 178 136 77 248 411 375 270  # (x3 batches) > verify24.jsonl   (checks a/b/c + tightness)
python3 combo.py 22 178 136 77 248 411 375 270          # (x3 batches) > combo24.jsonl    (reuse x chain compression)
```
Each batch of 8 blocks runs in < 2 s.
