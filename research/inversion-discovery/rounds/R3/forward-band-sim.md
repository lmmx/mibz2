# R3 forward-band-sim: P8 formalised (Strips -> Bands by forward simulation of band-start paths)

Status: CHECKPOINT 2 (2026-12-24 ~17:20Z): exact on 40/40 blocks + 6,000 synthetic columns; x1 counts and kernel design done; pricing next. Build-free; Python+numpy on captures; oracles sa/isa/T for counting only.
Raw outputs and scripts: research/inversion-discovery/rounds/R3/forward-band-sim/.

## Question
Can Open's sealed bands (or a refinement Open's wiring accepts) be built from runs + p without the arena,
Rauzy elimination and seal, by simulating each band start's forward path through thick rows on a small
F-piece table, for less than Strips->Bands 39.79 ms pf (replaced 47.84 = arena 8.82 + elim 29.35 + seal 9.67)?

## Plan
1. Exact algorithm: data layout, step kernel, margin rule (j=0 / middle / last), successor I-rank, primary split,
   wrap-around, chunked lanes and their extra bands.
2. Exactness proof; explain per-block band differences vs Open (47: 1307 vs 1314; 194: 3229 vs 3230).
3. Independent recount on >= 6 other blocks (fit + held-out), projection to x1.
4. Variants: rigid-fragment chain compression, 2-level index for the scan tail, fused wiring, word dedup.
5. Charged budget vs 39.79 ms with step price as conditional allowance; break-even per-step price.

## Mechanism (exact)
(pending)

## Exactness
(in progress) fsim.py (independent of band_sim.py; consumes L and p only) reproduces Open's sealed band LIST
exactly -- identical (D-start, width, I-start, word bytes) multisets vs an exact replay of Open's arena +
right-end elimination + seal (copied from map/open-structure/verify.py) -- on 6/6 P8 blocks 47,120,194,305,359,367.
Band counts 1314/3464/3230/3504/3210/3578 = block-costs.tsv. P8's 1307 (47) / 3229 (194) / 3503 (305) were a
screen artefact (band_sim.py's merge test does not check the F-bucket at the last step); derivation below.
Rigid-chain precomposition cuts dependent steps from 0.44-0.71 m to 0.21-0.32 m on these blocks.

## Counts
(in progress; 40 blocks: P8's 6 + fresh fit 200,176,7,126,160,40,11,29,75,108,139,145,166,214 + held-out
339,254,289,309,375,268,221,263,274,303,365,379,407,421 + primary-in-thick-run 54,63,101,216,231,415)
- band lists equal Open's on 40/40; sum(w_B - 1) = 1,943,404 on n = 36.0M; x1 exact (R2 all-233 census) 11,244,755.
- rigid steps 55.85%; rigid-chain super-steps 0.4495 x steps -> 5.055M x1; branching scans 4.965M x1.
- scan from idx7 (n/128 entries, 14 KB) + one 8-wide compare: 99.971% resolved (>= 8: 0.029%); idx6: 100%.
- fragments 0.755M, rigid 76.6%; F-pieces 1.268M x1 (<= 8,802/block, u16 ok); segments 0.645M (literal 0.452M = literal bands).
- suffix sharing: perfect memo saves 18.4% of steps, single-slot memo 8.2% (not worth a per-step memo write).

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)
