# R6 check: hybrid-regions (adversarial)

Status: **FINAL**, 2026-12-24. Verdict: **STOP upheld (scoped, price-conditional)**. Scripts and outputs are in
`rounds/R6/checks/hybrid-regions/`: `recount.py`, `textseam.py`, `recount8.json` and `recount_alt4.json`.

## Question

Is the STOP for run-level hybrid routing sound? That means checking four things: the decisive counts, the
bound's rigour within its scope, whether the model is broad enough for the claim, and whether some changed
premise escapes it.

## Independent recounts (own code; sa used only as an oracle for time order)

On blocks 15, 198, 89, 155, 335, 344, 391 and 266, every class figure reproduces exactly:

- n 7,200,000; m 899,956; r 515,426.
- Runs, visits, literal visits and bytes spelled per class (I / N1 / N2 / T):
  - runs 374,349 / 66,521 / 48,612 / 25,944;
  - visits 606,514 / 66,521 / 226,921 / 0;
  - literal visits 595,918 / 24,574 / 122,621;
  - bytes spelled 800,981 / 2,785,200 / 3,613,819, summing to n.
- Tour seams: 161,819 thin-class changes, of which I<->N is 113,662 and N1<->N2 is 48,157.
- Text-order thin<->thick seams: 313,686.

The Open replay was spot-checked on block 15 against block-costs.tsv. It matches:

- m 88,519, strips 3,493, init 7,978, final 3,263, steps 11,426, bands 3,311.
- gg steps = literal-only steps = empty final nodes = 1,903, consistent with law L1.

`Seams.lean` checks under lean v4.37.1, with no sorry, axiom or admit.

I did not re-replay the arena deletion. The 56/56 function-view equality and the exclusive-attribution masks
(L2, L3) are taken from `excl.py`/`compress.py`. They do not decide the verdict, because every routed
alternative is already negative in the realised scenario.

**Representativeness.** Four other blocks (69, 148, 255, 384, fit and held-out) give:

- I share of visits 0.630 against 0.674;
- seams 0.211 per visit against 0.180;
- I<->N seams 0.148 per visit against 0.126.

So the 8-block x1 scaling is, if anything, optimistic for routing.

## Arithmetic

- Corner: D5 opt +6.42 plus class-free D2 at R1G-ratio removal with segscan merge (+2.11) gives **+8.53**.
- Merge break-even: (2.83 - 1.63) / 1.03M = 1.165 ns/item.
- Refill break-even: 0.10 + 0.48 / 26.57M hops = 0.118 ns/hop.
- At A2's own 5-uop count the corner is +4.38.

All of these are correct. D5's R2 line items contain no elimination or seal removal, so D5 + D2 does not
double-count. Realised scenario: D5 meas -9.59, D2 real -1.23, D3 real < 0, D1 << 0, and D4 is rejected on
the VM, which is allowed because the VM is used only to reject. The best assignment is therefore all Open,
**0.00**.

If D3 and D2 shared one overlay merge, their combination would not escape either:

- at segscan, at most +0.72 more, giving 4.68;
- realised, -4.53.

## Missing charges (none decisive)

- In the +8.53 corner, D5 and D2 compatibility is unproven. D2 changes Open's band set (literal bands become
  overlay pieces), and D5 charges a per-band F-bucket offset and stitches on Open's bands. Small.
- The corner also inherits A1, the LRU hop model. Without A1, identifier-core's opt is -2.55, and the corner
  becomes negative. This is listed under C1, but it is not stated as a third clearance condition. Stating it
  would strengthen the STOP.
- D1's seams are priced at an L1 hop (0.67), not at P10.2 control prices. This does not matter, since D1 is
  already at -56 ms or worse.

## Scope objection (strongest)

The bound net(S) <= removable_S - cost_S - seams_S is a **menu bound**: rigorous only over the six priced
decoders. It is not an impossibility for routing.

- L3 limits only the Open construction work that routing can remove: steps, bands and strips.
- It does not limit the chase, wiring and spelling of the routed visits, which a hypothetical better
  I-decoder could also remove.
- identifier-core's own ceiling for I is 7.19-15.88 ms at le16 (Links->Output up to Runs->Output). That is
  above the 8.05 bar, so a future identifier decoder routed by the I class is not excluded.

The "why routing cannot pay" paragraph should be read as "no decoder on the menu pays". Any reopening goes
through identifier-core's conditions, plus the merge price that also governs the R1G rescue. There is no
new routing premise.

λ dependence is inherited, not new:

- With D2 realised, clearance needs D5 opt >= 8.05, which is identifier-core's λ >= 0.563 condition.
- With D2 opt, the corner needs C2 and C3 at any λ >= 0.48.

## Verdict

The STOP is upheld as scoped:

- the decisive counts are right;
- the arithmetic is right;
- the realisation rule is applied in the right places;
- the corner is correctly identified as two STOPped class-free or identifier mechanisms, not a routing effect.

Two corrections to the wording, neither of which changes the verdict:

- add A1 as a third corner condition;
- label the impossibility as menu-scoped.
