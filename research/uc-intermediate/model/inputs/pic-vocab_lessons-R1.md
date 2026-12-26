# Round 1 lessons (vocabulary for round 2)

Written by the principal at 2026-12-24T19:15Z from synth/MANIFEST.md (45 candidates: 39 pruned, 2 live above
the bar, 4 sub-bar) and the checks under synth/C/ and synth/INV1/. Every round-2 worker reads this beside
vocab/prices.md (whose correction sections supersede older lines). x1 ms = charged decoder CPU over the 233 Open
blocks, route 10t_direct, release 0.5.35; bar 10.58.

## What won (patterns to generalise, not to copy)

1. **Test-free uniform pass plus an exact deferred fill** (S1 class-split page spelling, synth/INV1/spelling.md:
   inventor 16.05 / 10.93, now in the native lane). A per-item class test in a hot loop did two kinds of damage:
   its own mispredicts and the extra work it forced on every common item. The new representation (a sign-coded,
   class-ordered tape with true advances) lets one branch-free pass treat every item alike; the rare class leaves
   an exact hole whose start a sparse checkpoint (1 in 4) recovers, and a second pass fills only the holes.
   Structural fact that made it pay: the rare item's effect on the common pass is a known advance, so the common
   pass never needs its content.
2. **Schedule-only live-set reduction** (OM1 role-affine job order, synth/INV1/output-memory.md: 12.73 / 8.27,
   in check). No job changes; the order and the worker roles decide how many scratch sets are live in the shared
   20 MiB L3 and how much never-reread output passes between two uses of a scratch line (shipped: about 24.6 MB
   live against 21 MB). Traffic bodies are priced in B/B with the in-situ coupling; their benefit cannot be seen
   on this VM (504 MiB reported L3) and needs an i9 measurement after the rounds.

## Why the rest died (each is a check every round-2 body must pass before it is priced)

- **Stale state in branch-free rewrites** (PES-W, refuted): predication changed when a cached head is reloaded;
  on an eq step with x == prev(y,1) the cached head was stale. Exactness must be checked at the state level
  (every register or cache the rewrite keeps), not only by counts.
- **Fallback liveness** (W2 aliased Links, refuted): a buffer is not dead while any fallback or refusal path can
  still read it (capture can refuse after wiring, so Runs stay live). Map every fallback path before aliasing or
  deleting an intermediate.
- **Equal-length replacement** (rope/join-log V4, STOP): a "removed" copy was replaced by a 30-37 instruction
  every-step sequence against the shipped 32.79. Count the replaced section's instructions from the shipped code,
  never assume the removed work is free of a substitute.
- **New side arrays dirty lines** (chain fold, STOP at 8.62-10.64 after an exact -20% steps): a never-cleared
  u16 n/16 tile directory dirtied about 213k lines x1 (RFO plus writeback, 0.93 ms), and select-skips needed a
  guard on every strip (+0.591 mispredicts a strip). Charge every dirtied line and every guard.
- **Termination and cycle fallbacks** (FCLW2 forest-compressed walk, STOP at 27.26 / -1.38): kid-forest cycles
  appear on acyclic strip forests in 186 of 4,476 small blocks and on exactly periodic LIMIT-16 blocks. Prove
  termination on the exhaustive small suite before pricing.
- **Unpriced credits** (E1 EvictOutput, STOP): a credit built from a route excess times two UNKNOWN factors is not a
  price; the one in-situ cell that changed L3 pressure contradicted the cache model (predicted -2/3, measured +1/3).
  A traffic credit needs a measured in-situ price (1.8-9.0 ms x1 per B/B) or an oracle measurement.
- **Recombination at stale prices** (W2 stack, refuted): six of its bodies used pre-check values. Read every
  number from the latest check, never from the inventor's file.
- **Family floors** (MTF AVX2 slot floor 8.53; Huffman 2.03 symbols a lookup, single bodies 2.7; induction 8.69;
  format 8.28; cross-block 4.94; algebra 7.16; held-out-specific none): do not spend round-2 tasks inside these
  families unless a body changes what the family computes (deletes its intermediate or moves its binding resource).

## Pricing errors found (now corrected in vocab/prices.md)

- Stale stage prices: eliminate 18.2-24.6 (not 32.666); wiring 20.42 measured (not the 13.312 paper discount);
  chase about 29.2; scan+huffman 37.9-39.2; magic scan 3.60.
- Whole-process wall read as the call: #3940 realised 1.16-1.29x its checked price on the call, not 0.67x.
- One-build composition factors: c robust ~0.88, central 0.7-0.8 for 4-9-body stacks; super-additive pairs exist
  (1.22-1.44) only where two bodies relieve one shared resource.
- Held-out call underpriced: x1.652-1.672 the x4 call a byte.
- First touch: output pages ~55.0 of the 70.2 in situ.

## Where the remaining money is (round-1 ceilings, for round-2 planning)

| family | best checked or inventor ceiling | status |
|---|---|---|
| spelling in-loop (31.5 ms of in-loop work) | CSP 16.05; one-store-per-code cap ~23 | native lane |
| schedule / shared-L3 live set | OM1 12.73; induced-traffic removal oracle 4.9 / 11.0 / 24.4 | in check |
| construction fold (exact count cuts) | free fold 9.06-9.79 | below the bar unless a body is near free |
| first touch of fresh output (55 output pages) | owner levers only: page size 27.9-47.9, SMT helpers 42.0-53.5 | Louis |
| visit structure | free oracle 42.9 (38.1 net) | no exact body near it |
| everything else | at its family floor | STOP |

The route to 10 GB/s at ten workers on 10t_direct with fresh output is STOPped (verified); the bar stays the
materiality test because each body still moves the call toward the 8.2 GB/s DRAM cap (E2).

## Native screen correction (class-split page spelling, 2026-12-24T20:55Z)

- **Chase-side cost of a finish body.** CSP's per-hop class-table load and capture-time class tables were priced at
  0.72 ms x1 (pi band 0-1.36) and measured at +1.9-2.0 VM ms a pass on x1, +6.6-7.3 held-out (chase ratio
  1.045-1.071 x1, 1.133-1.148 held-out): they took back 42-48% of the finish saving on x1. Price any table a
  finish body needs at chase or capture time with its own measured cost, never as a fraction of a hop.
- **Finish-side realisation.** The finish was 3.7-4.7% faster on x1 (5.9 / 4.7 model ms at full transfer), below
  the check's spelling-side 9.97 before tax. A checked "realistic" figure (7.7) remained about 2-7x optimistic
  against the projected whole-tier saving (1.0-3.6 at the recorded transfers).
