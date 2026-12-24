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
   committed locally. No PR or PR update, workflow dispatch, i9 request or push to any other branch during
   rounds. The one remote checkpoint mechanism is a push of the dev branch `claude/kind-davinci-g6kqat`
   (every CI push trigger is master-only, so it runs no CI), verified by `ls-remote` and a fresh fetch. Workflow agents are
   internal workers of this one lease, not repository swarm peers. A qualifying prototype is preserved as an
   exact reviewable handoff (`handoffs/`) for the normal exploratory and adoption gates; the campaign does not
   wait for CI.
8. **Calibrated screen before any native build** (owner, 2026-12-24). The price screen must first pass a
   blind calibration on known controls ([synth/CAL/](synth/CAL/)): it must reject #4010's twin copies, which
   the first pricer passed at 19.0 ms while rank logging, reverse scatter and neighbour probes cost 71.7 ms
   against 17.6 allowed, and must price that bookkeeping within a factor of two of the measurement. It must
   also not reject #3940 (front ranks, measured SMALL GAIN), and it must reject #3993's ordered phrase column
   (constructor 8.77 ns a run against 2.82 allowed). Until it passes, finalists are held and no lane builds.
   Any change to the scoring rules reruns the calibration. Every body that skips, copies, reorders or
   batches work charges the state that keeps it exact on the whole set, not only where it saves.
9. **Three quantities, never mixed** (owner, 2026-12-24): search effort (agents, expansions, checks; it
   steers allocation and is never charged to the decoder), charged decoder CPU (x1 ms from counts and
   measured prices) and measured whole-call wall time (serial matched screens only). Callgrind counts are a
   shared screening aid for per-unit work ratios, never a substitute for measured performance.
10. **Novel operations, immediate checkpoints** (owner, 2026-12-24). Roots must yield genuinely new typed
   operations or representations; recombining the old catalogue (#4010's enumerator found -0.10% at best) is
   labelled and deprioritised. Each completed hypothesis is committed locally at once with its reproducible
   witness (command, inputs, pins, key numbers) and its next action; wave checkpoints go remote by rule 7.

## Layout

- `map/`: the foundation map (prior STOPs by operation, live investigations, price vocabulary, code seams,
  oracles, harnesses).
- `rounds/Rnn/`: each round's hole, ceiling, candidates, screens, bodies, timings and verdicts.
- `captures/`: the shared immutable inputs for build-free pricing (built once; manifest with checksums).
- `vocab/`: the operation vocabulary, measured primitive prices and price corrections learnt from measurement.
- `bundles/`: raw timing records and commands for screens that reached a verdict.
- `harness/`: staging, the one-call timer, the paired screen.
- `handoffs/`: exact reviewable handoffs for qualifying prototypes.

**Rule 8 status (2026-12-24T18:15Z):** the blind calibration passed at the checked stage (synth/CAL/VERDICT.md). Native implementation and serial timing are open for candidates the climb shortlists; a single unchecked price never admits a body.

## Pending owner decisions and i9 handoffs (recorded during the rounds; nothing requested)

- **Reuse lane (owner/API decision).** The composition cell (synth/C/w-feed-w-composition.md) finds that on
  10t_direct at ten workers the fresh-output path is about 120 model ms x1 (37% of the call) and untouched by any
  inversion body; contended first touch alone is 70.2 ms x1 in situ (218,452 faults x 5,308 cycles, kernel 59.2).
  Its route STOP reopens through decoding into reused output memory, which changes the "fresh" objective. That is
  Louis's decision, not the campaign's. Verified 2026-12-24T19:00Z by three independent lenses (accounting,
  mechanism space, composition factor and held-out): the STOP **stands**, with corrections recorded in
  vocab/prices.md (synth/C/w-route-stop--verify-*.md).
- **First-touch owner levers (owner decision, added by the verification).** Within fresh-output semantics the
  fresh output's page size (16-64 KiB folios PRICED 27.9-47.9 ms x1; 2 MiB owned 17.9-34.9; the i9 runs mTHP
  never under the 4 KiB contract #3906) and first-touch helpers on the ten idle SMT siblings (PRICED 42.0-53.5
  ms x1, a thread-budget and CPU-gate decision). Neither reopens 10 GB/s alone; with every family at its ceiling
  they lower the needed stack factor to c >= 0.72-0.96 (synth/C/w-route-stop--verify-mechanisms.md).
- **i9 measurements (barred during the rounds; recipes only):** (1) EvictOutput x #3940 2x2 with the IMC and
  cycles groups of the contended-first-touch harness, which measures E1, Pass-1 interference on its recovered term,
  the DRAM-rate coupling of the fault cost and a direct-route stack factor c in one run; (2) the output-residency
  oracle (Finish spells each block into a 64 KiB per-worker ring keeping the CRC fold, discarding output:
  non-exact, measurement only) with its kill condition: if mtf, pass1, induction, wiring and chase fall by less
  than about 207 M cycles x4 plus the flush cost, no output-residency body can clear the bar
  (synth/C/b-seed-sys-output-l3-evict--1--check.md s7).
