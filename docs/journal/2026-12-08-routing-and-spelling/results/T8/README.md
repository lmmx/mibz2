# T8 — decoded heights: the change of tower heights and its peripheral class

Taken as `explore--decoded-heights-peripheral-class` (run 20261208T181813Z-ab99f2). Terminology follows 17:24Z and 18:12Z: decoding is a **change of tower heights** Pᵀ𝟙 → Pᵀe with λ and π unchanged; "Rel" is withdrawn. "Peripheral class" below means the class of ∂(e − λ𝟙) modulo span(∂𝟙), i.e. whether the change of heights is a uniform time change on the boundary.

**Question (journal 2026-12-08, swarm task T8, frozen at acquisition):** per Wikidata block, compute the decoded heights Pᵀe against Pᵀ𝟙, the boundary ∂(e − λ𝟙), and the peripheral class of that change of tower heights (the 16:52Z wording called it a "Rel component"). Is the class of the 103 of 233 full blocks whose change of heights is not a uniform time change on the boundary correlated with byte-10 counts or with long-run structure?

**Budget:** one session of development-host CPU, no workstation, queue or production change. **Decision rule (before data):** report the association. Count "explained" only if (a) an exact algebraic decomposition reproduces every block's ∂w, and (b) a null model built on that decomposition reproduces the class size within a few blocks. A raw correlation that disappears after stratifying is reported as confounded, not as an effect.

**Inputs:** the twelve `bench-data` windows `windows/wikidata-20261019/w00.bin`–`w11.bin`. Their SHA-256 sums match `docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/peripheral/manifest.json`. The 16:52Z bundle's `peripheral.cpp`, unmodified, reproduces `peripheral.csv` byte for byte (`cmp` clean) at master `04e37daf33`.

## Method

`tool/t8_heights.cpp` (paths below are relative to this directory) includes the bundle's `peripheral.cpp` unchanged and renames its `main` with a macro. It reuses `unpack`, `acquire` and `verify`, so every RLE1 count edge is again checked against a direct walk. For each block it emits one JSON line (`out/t8.jsonl.gz`) containing:

- the endpoint classes (the same τ construction as the bundle), `dw = ∂w`, `dt = ∂𝟙`, and `rel = dw − dw[lr]·dt` (dw modulo span(dt));
- for each count value c, the boundary of its count runs, the boundary of its whole letter column, its literal runs, and how many of its count runs straddle two classes;
- the endpoint class of every F-bucket join (the bottom cut before and after each occurring letter);
- a plain right-handed Rauzy induction of the integer LF exchange, from d = r bands down to 1, with the heights H₁ = Pᵀ𝟙 and H_w = Pᵀw (Pᵀe = H₁ + H_w). At each step the loser takes the winner's height. On a tie the two bands merge and d drops by one. At every halving of d the code checks the tower tilings Σλ·H₁ = n and Σλ·H_w = Σw, and records |H_w − μH₁| with μ = Σw/n.

Rebuild and rerun:

```sh
J=docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/peripheral
R=docs/journal/2026-12-08-routing-and-spelling/results/T8
c++ -O3 -std=c++17 -DPERIPHERAL_CPP="\"$PWD/$J/peripheral.cpp\"" $R/tool/t8_heights.cpp -o t8
./t8 stripe_census_sources/w*.bin > t8.jsonl        # 6.8 s, 233 lines; gunzip of out/t8.jsonl.gz is identical
for s in analyse joins heights strata; do python3 $R/tool/$s.py t8.jsonl; done
```

Cross-checks pass on all 233 blocks. dw, dt and Σw equal `peripheral.csv`. "rel = 0" equals its `dw_in_span_dt` column, giving 103 obstructed and 130 in span. dw = Σ_c (c − 1)·∂(count runs of c). Every letter column satisfies the join identity below. The bottom-cut identification and domain-end assertions hold.

## Results

1. **∂ of a letter column is a difference of two bucket joins.** For any letter c, ∂(column c) = [J_end(c)] − [J_start(c)], where J_start(c) and J_end(c) are the classes of the bottom (F) cuts that bound c's bucket.
   - Proof: the bottom slots of a column are contiguous. The bottom cut between slots j and j + 1 is identified with the right end of run dest_ids[j] and the left end of run dest_ids[j + 1]. So the band sum telescopes.
   - Verified on every letter of every block (0 violations). dt is the special case of the whole of F: [J_last] − [J_first].
2. **The weight is letter-constant except at byte 10, so the obstruction is a statement about bucket joins.**
   - The observed count values are 0–13, 15, 16 and 17. Every count letter except 10 has no literal occurrence in any block, so its weight c − 1 is constant on its whole column.
   - Byte 10 is mixed in all 37 blocks where it occurs as a count (newline literal runs alongside count runs). No original run is mixed, which is the bundle's precondition.
   - Hence ∂w = Σ_c (c − 1)([J_end(c)] − [J_start(c)]) plus the boundary of the byte-10 count runs. Summing by parts, each join between adjacent occurring letters a < b contributes (w_a − w_b)·[J_ab].
   - **A block is obstructed exactly when this join combination is not a multiple of [J_last] − [J_first].**
   - Example: in the 137 blocks whose only weighted count letter is 0 (w = −1), ∂w = −([J_0|next] − [J_first]). Such a block is obstructed iff the join after byte 0's bucket lies in neither the first nor the last class. Observed: 41 of 137.
3. **The class size is what random join placement predicts.** Keep the observed endpoint classes, the observed count letters and the observed byte-10 boundary. Redraw the class of every join touching a count letter, independently and with probability proportional to class size (interior marks, i.e. order + 1), using 400 draws per block with seed 20261208. The expected number of obstructed blocks is **101.1**, against **103** observed.
   - The largest class holds a median 61.6% of cut vertices.
   - The join after byte 0 lies in the first class in 121 blocks, the last class in 34 and elsewhere in 78.
4. **Byte-10 counts: a raw association that is confounded, and causal in one block.**
   - Raw association: 23 of 37 blocks with byte-10 counts are obstructed, against 80 of 196 without (Fisher two-sided p = 0.019).
   - Counterfactuals:
     - Removing the byte-10 count contribution leaves **102 of 103** blocks obstructed.
     - Only **one** block's obstruction needs byte 10.
     - In 11 further blocks the byte-10 part is obstructed on its own but redundant.
     - The pure (letter-constant) part alone is obstructed in 102 of 103.
     - No in-span block owes its span membership to cancellation between parts.
   - Confounder: blocks with byte-10 counts carry a median of 5 other weighted count letters, against 1 for the rest (means 4.54 against 1.45). Stratified by that number, the byte-10 blocks are not more obstructed:

     | other count letters | without byte 10 | with byte 10 |
     |---|---|---|
     | 1 | 41/137 | 1/1 |
     | 2 | 23/38 | 3/8 |
     | 3 | 11/15 | 1/5 |
     | 4+ | 5/6 | 18/23 |
5. **Long-run structure: correlated only through the number of distinct count values.**
   - The obstruction rate rises with the number of weighted count letters, from 30% with one to 78–83% with four or more. Each extra letter adds joins with nonzero coefficient that can fall outside the first and last classes.
   - Bulk run statistics barely separate the classes. As P(obstructed > unobstructed) (0.5 means no separation): n/r 0.40, longest BWT run 0.43, fraction of rows in BWT runs of length ≥ 4 0.40, count rows 0.55, Σw 0.58, κ 0.62.
   - Straddling weighted runs (0.73) restate the definition rather than explain it.
6. **Decoded heights along the induction do not separate the classes.**
   - Right-handed Rauzy with tie merges takes median 1.82 steps per run (obstructed) and 1.85 (in span), with exactly r − 1 ties.
   - |Pᵀw − μPᵀ𝟙| grows similarly in both classes. Median of row-weighted mean deviation, obstructed against in span:
     - at d ≤ r/2⁶: 0.040 against 0.037;
     - at d ≤ r/2⁹: 0.46 against 0.41;
     - at d ≤ r/2¹²: 2.23 against 2.09.
   - The maximum deviation is larger in obstructed blocks from the first step (median 3 against 1). That is the larger count values, not a path effect.
   - Deviations are measured from the mean drift μ. For in-span blocks, the λ that the boundary selects is generally not μ: mean-centred vanishing holds on only 67 blocks (bundle column). The checkpoints therefore do not test exact proportionality to a block's own λ.

## Answer

Whether the change of tower heights is a uniform time change on the boundary is **not** a byte-10 phenomenon: byte 10 is causal in 1 of 103 blocks, and its raw association disappears after stratifying. Nor is it a bulk long-run phenomenon. It is the **join class** of the count letters, ∂w = Σ_joins (w_left − w_right)[J]. Which endpoint cycle each F-bucket join between consecutive count bytes falls into decides it, and random placement in proportion to class size reproduces its frequency (101.1 against 103). Long-run structure enters only through which count values occur, that is, how many weighted joins exist.

**Operational consequence:** none for production. Under band constancy, ∂ is evaluated only at existing endpoints, so the obstruction never creates bands; this confirms 16:52Z. If a scalar drift is wanted for an RLE1 time change, it exists exactly when the count-letter joins sit in the first and last classes. That can be tested in O(q) from the run header with one class lookup per join, before any inversion.

**Not checked:** invariance of ∂ along the induction under re-identification of classes after ties (the tower tilings were checked at every halving, not the boundary). Whether the join-class placement is genuinely size-proportional, or only matches in aggregate, was tested by the count alone, not by a goodness-of-fit per class.

Findings rows: `research/explorations/decoded-heights-peripheral-class/findings.tsv`.

## Record (append-only)
- 2026-12-08: acquired, run and recorded in one session (`claude-code`, run 20261208T181813Z-ab99f2 preference T8).
