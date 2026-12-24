# Paid inversion climb: which missing exact operation makes fresh `decode_parallel` materially cheaper?

Investigation `explore--paid-inversion-climb` (lease session 3c4e87b80f87, acquired 2026-12-24 14:50Z at
origin/master 10ffe9de). Draws on `explore--synth-operation-holes` (#4010, the typed-hole pricer),
`research/cost-map/plan.py` (0.5.35 release profile) and `research/lean-bwt/LeanBwt`.

**Status: running.** This file is the campaign contract; the append-only round record is [LEDGER.md](LEDGER.md).

## Objective and scale

Fresh `decode_parallel` on Wikidata x4 (838.8 MB decoded), i9-10900K, ten threads, the `direct` route
(`10t_direct` in the cost map): about 6.1 GB/s measured (135.9 ms in the #3906 in-situ call), 5.71 GB/s
modelled at the 0.5.35 profile (146.8 ms). 10 GB/s is 83.9 ms. In the pricer's units (x1 CPU ms, 233 Open
blocks, `direct` route) the whole call is **352.7 ms**; the materiality bar is **3% = 10.58 ms x1**.

| stage (x1 CPU ms, `direct`, 0.5.35) | ms | share |
|---|---:|---:|
| scan + Huffman | 41.6 | 11.8% |
| MTF + RLE2 | 32.5 | 9.2% |
| Pass 1 | 34.5 | 9.8% |
| arena | 9.8 | 2.8% |
| eliminate | 32.7 | 9.3% |
| seal | 10.8 | 3.1% |
| wire | 13.3 | 3.8% |
| chase | 42.6 | 12.1% |
| spell + check (first touch 41.3, CRC 10.1, stores 3.6 included) | 127.8 | 36.2% |

## Rules of the campaign (frozen before round 1; owner amendment of 2026-12-24 folded in)

1. **A round starts from a missing operation**, a typed hole or an alternative representation, with an
   optimistic whole-call ceiling justified from counts and prices (the hole pricer, `plan.py`, or a stated
   oracle). Floors that every body must pay (first touch on fresh output, CRC, byte stores, RLE1) are charged
   first. A hole whose optimistic ceiling is below the bar is not entered.
2. **Prior records first.** `dead-ends.tsv`, `frontier.py evidence`, live holds and recent deltas (digested
   in [map/](map/)) are read before a mechanism is invested in. A terminal verdict's mechanism is not retried
   unchanged; a rescue must change the mechanism that consumed the gain.
3. **Two levels.**
   - **Wide pricing, build-free.** Up to 16 independent workers, each with a different mathematical
     mechanism (not constants), derive a charged ceiling from shared immutable inputs only: the captures in
     [captures/](captures/) (pinned dev blocks with production intermediates, built once), the Lean laws,
     measured primitive prices ([vocab/prices.md](vocab/prices.md)), the hole pricer and `plan.py`. They
     compile no decoder, rebuild no corpus and implement no candidate. Each returns a compact specification
     (mechanism; exactness argument and proof obligations; counted work at prices, with acquisition,
     construction, allocation, branches and mispredictions, instructions, memory traffic, downstream work,
     fallback, RLE1, CRC and first touch charged; ceiling; uncertainty; cheapest falsifier) or a STOP with its
     reason. Unaffordable ideas die here, before code. No intermediate is free; a forecast is a hypothesis.
   - **Review.** Independent reviewers attack the best bounds (hidden or free intermediates, exactness
     counterexamples, prior STOPs, live holds) and rank survivors by plausible whole-call saving, paid
     construction cost and uncertainty.
   - **Narrow native lane.** Only the top one or two genuinely viable mechanisms enter. A minimal standalone
     constructor/replay harness on the captures, built incrementally, must earn integration (exact on the
     captures, constructor inside its budget at measured cost) before the body is staged into the decoder for
     the serial whole-call screen. The wide search keeps running while the lane builds or tests: the compiler
     is a serial resource, not every branch's critical path.
4. **Inner loop.** Every speculative iteration is PRICE, minimal edit, targeted test or reference replay,
   verdict. Only the smallest relevant test or proof target runs; no `cargo check`, clippy, formatting,
   all-features builds, Miri, full suite or CI after edits. A timing build is the candidate harness alone, in
   release, reusing pinned corpora, captures, the toolchain and compiled unchanged dependencies. A failed
   candidate gets the minimum reproducible evidence (its command and number, one ledger line) and the
   campaign moves on; discarded candidates get no archives or charts. The comprehensive correctness,
   formatting, lint, build, B5 safety and integration checks run once, on the final immutable candidate
   intended for review, with every repository gate intact.
5. **Timing is serial and matched** ([harness/README.md](harness/README.md), frozen): one timing at a time on
   this VM with nothing else running, paired and rotated against the best current implementation, on
   Wikidata x4 and held-out `wikidata-distinct` blocks, in the default and JCC-32B layouts, fresh output in
   both arms. VM ratios are forecasts for the i9, labelled so, and decide only whether a handoff is prepared.
6. **Learning.** Each round records winners, failures and pricing errors (forecast against measurement) in
   [vocab/](vocab/), so the next round's vocabulary and prices improve. A mechanism whose paid upper bound is
   already below the bar is not refined further.
7. **Scope.** Local scratch trees only (`/home/user/scratch/pic/`); durable source and evidence here,
   committed locally. No push, PR update, workflow dispatch or i9 request during rounds. Workflow agents are
   internal workers of this one lease, not repository swarm peers. A qualifying prototype is preserved as an
   exact reviewable handoff (`handoffs/`) for the normal exploratory and adoption gates; the campaign does not
   wait for CI.

## Layout

- `map/`: the foundation map (prior STOPs by operation, live investigations, price vocabulary, code seams,
  oracles, harnesses).
- `rounds/Rnn/`: each round's hole, ceiling, candidates, screens, bodies, timings and verdicts.
- `captures/`: the shared immutable inputs for build-free pricing (built once; manifest with checksums).
- `vocab/`: the operation vocabulary, measured primitive prices and price corrections learnt from measurement.
- `bundles/`: raw timing records and commands for screens that reached a verdict.
- `harness/`: staging, the one-call timer, the paired screen.
- `handoffs/`: exact reviewable handoffs for qualifying prototypes.
