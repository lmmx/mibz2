# Operation-level synthesis search (paid-inversion-climb, rounds from R01)

A proof-and-cost-guided search for exact bodies of missing operations, inspired by bias-optimal program
search: effort is allocated to partial constructions in proportion to an explicit weight, and each
partial is pruned as soon as a justified bound exceeds its budget. It makes no claim of bias-optimality
and uses no token probabilities: the weights are reviewers' stated plausibilities, the bounds are counts
times measured prices, and the semantics are checked by #4010's enumerator, the exhaustive small-block
suite, the captures and the Lean library.

## Objects

- **Artefact types.** #4010's `RawRuns, Syms, Runs, ThinQ, Strips, Arena, Induced, Bands, Links, Tour,
  Output`, plus new types registered in [types.md](types.md). A new type is defined as a function of
  the reference artefacts of a block (so `tools.possible(..., extra={X: fn})` can test signatures through
  it), with a count unit and its x1 count (captures scaled by block-costs.tsv, or an x1 aggregate).
- **Missing operation (root).** A signature `reads -> writes` from #4010's 234-row table (`tools.HOLES`),
  with its paid budget (`budget_direct`, x1 CPU ms on `10t_direct`, already net of the 3% bar) and
  per-unit allowance. Impossible signatures (36, refuted on the exhaustive suite) are never roots.
- **Body.** A sequence of typed steps that writes the root's outputs from its inputs. A step is an
  *existing* stage (priced at its stage cost), a *library* sub-construction (by id), a *new* operation
  (with its own semantics and cost), or an *open* sub-hole (a signature still to be filled). A body with
  open steps is a **partial construction**.
- **Node.** One partial or complete body: `id, parent, root, signature, steps, lb_ms, est_ms,
  uncertainty, plausibility, status, proved[], priced[], unknown[], counterexamples[], falsifier, files[]`.
- **Library.** Verified sub-constructions (semantics checked, priced), reusable by id in any body.
- **Incumbent.** Per root, the cheapest complete body whose semantics are checked and whose cost is priced
  (or measured). The **ratchet**: the root's effective budget becomes `min(budget, incumbent - 0.5 ms)`.

## Evidence classes, never mixed

- **PROVED**: a Lean theorem cited by `file:line` (research/lean-bwt, zero sorry), or a finite claim
  checked exhaustively (the small-block suite; `possible` refutations are proofs of impossibility).
- **PRICED**: a count (captures, block-costs.tsv, x1 aggregates) times a measured price
  ([../vocab/prices.md](../vocab/prices.md)), with the derivation written down; or a lane measurement.
  A lower bound is PRICED only if each term is a floor (the work cannot be avoided by the body as stated).
- **UNKNOWN**: everything else, including cost-map forecasts used as estimates.

Three quantities are kept apart in `state.json`: `effort` (search spent on a node), `cpu` (charged decoder x1 ms) and `wall` (serial matched screens only; null until measured). Callgrind counts ([../captures/callgrind.md](../captures/callgrind.md)) screen per-unit work ratios; they are not measurements of time.

## The loop (one wave)

1. **Select.** Priority `= plausibility x max(0, budget_eff - lb) / (1 + uncertainty) / (1 + 0.5 x expansions)`: search effort spent on a node lowers its priority, never its charged cost. A recombination of known stages carries plausibility x 0.3. Expansion slots (at
   most 16 a wave) go to the highest-scoring open nodes, in proportion to score, at most 4 a node, each slot
   with a mathematical prior not yet applied to that node.
2. **Expand (build-free).** Each child must introduce a new typed operation, a new artefact type or a new representation of an existing artefact, and name the fact that makes it cheaper; a recombination is labelled so. A worker fills one open step of its node, or proposes an alternative
   decomposition of the root, under its prior. No decoder compile, no corpus rebuild, no implementation;
   Python on the captures, `tools`, Lean citations and prices only. It writes its file under `Wnn/` at first
   meaningful progress and keeps it current.
3. **Check (cheap, independent).** Checkers reproduce each child's counts and lower bound with their own
   code on the captures, test new signatures with `tools.possible`, run any Python reference body against
   the captures' ground truth (text, tour, words, rows), and look the mechanism up in the map's STOPs.
4. **Prune** a child when a PRICED lower bound exceeds `budget_eff`, when its semantics are refuted
   (`possible` false, a capture counterexample, a contradicted Lean law), or when it repeats a STOPped
   mechanism without removing the binding cost. The reason and the minimum evidence are recorded.
5. **Deduplicate.** Canonical key: sorted signature, canonical intermediate types, mechanism key. Equal keys,
   or equal outputs on the exhaustive suite and captures for the same signature, merge; the cheaper body is
   kept, the other is linked to it.
6. **Review.** Adversarial reviewers attack the top survivors (hidden or free intermediates, mispredicts,
   per-visit bookkeeping, first touch, RLE1, CRC, fallback) and restate plausibility and estimate.
7. **Reuse and ratchet.** Checked sub-constructions enter the library; incumbents ratchet budgets.
8. **Finalists** (complete, semantics checked, `lb <= budget_eff` and reviewed estimate `<= 0.8 x budget`) are held until the price screen passes its blind calibration (`CAL/`, contract rule 8); then at most two at a time go to the
   narrow lane: a minimal standalone constructor/replay harness in `/home/user/scratch/pic/lane/<id>/`,
   exact on all 16 captures, with callgrind instruction and mispredict counts as noise-free proxies while
   other agents run, and wall time only serially. Only a lane survivor is staged into the decoder for the
   whole-call screen ([../harness/README.md](../harness/README.md)).
9. **Checkpoint.** Each worker and checker commits its own hypothesis files locally as soon as a hypothesis is complete, with its witness (command, inputs, pins, key output) and next action, under `flock /home/user/scratch/pic/git.lock`. At the wave's end `state.json`, the round manifest and ledger lines are written, committed locally and
   pushed to the dev branch `claude/kind-davinci-g6kqat` (no PR; every CI push trigger is master-only),
   then verified by a fresh fetch.

## Asynchronous climb (from 2026-12-24, owner instruction; supersedes the wave loop)

`workflow/pic-climb.js` runs Invent -> Check -> Rank with no global barrier. Five lanes take tasks as they
free up: two lanes prefer refining the best checked survivor under a prior not yet applied to it, three
prefer exploration (the fourteen map cells first, then seed picks and principal feed drops). Every
candidate gets its own independent adversarial checker. A candidate is pruned when refuted, stopped or a
duplicate; kept for composition but not refined when its charged ceiling is below the bar; a survivor when
its ceiling clears the bar; shortlisted when its realistic saving clears the bar, its numbers were
reproduced and its semantics checked or proved. Inventors and checkers commit their own files locally as
soon as a candidate is complete; every four tasks a checkpoint appends `pool.jsonl`, rewrites `queue.json`
and `RANK.md`, adds ledger rows, commits and pushes the dev branch, and verifies it by a fresh fetch. A feed
watcher ingests the seed files (`W00/`) and anything dropped in `FEED/` while the climb runs. Native
implementation and timing of shortlisted bodies stay held until `CAL/` passes, and then use the single
kernel replay harness (`../map/harness-kit`, staged at `/home/user/scratch/pic/kernel/ref`).

## Files

- `state.json`: the frontier, library, incumbents and pruned set (resume input).
- `Wnn/`: each worker's, checker's and reviewer's durable file for wave nn.
- `types.md`: registered artefact types. `../rounds/R01/MANIFEST.md`: completed, running, rejected and
  untested mechanisms with source pins and replay commands.

## Resume

Read `state.json` and the latest `../rounds/Rnn/MANIFEST.md` on the dev branch, then relaunch the
synthesis workflow with `args.state` set to `state.json` and `args.wave_start` to the next wave.
Pins: decoder origin/master `10ffe9de12b6`; captures per [../captures/MANIFEST.json](../captures/MANIFEST.json).

## Round 2 (from 2026-12-24T19:20Z)

Round 1 (instances a, b, w; synth/MANIFEST.md) left two live bodies above the bar: class-split page spelling (native
lane, native/README.md) and role-affine job order (in check). Its lessons are vocab/lessons-R1.md. Round 2 is
synth/workflow/pic-round2.js (run wf_5a0d7185-71a): seven build-free planner lenses (generalise-winners,
invert-failures, delete-intermediates, theory, microarch, whole-call, literature) write synth/R02/plan-<lens>.md;
one selector challenges, merges and ranks them into synth/R02/PLAN.md; a nested climb instance r2 (tag r2, round
R02, no map cells, no feeder) then runs Invent -> Check -> Refine on the selected cells, writing
synth/C/r2-<task>.md, synth/pool-r2.jsonl, synth/RANK-r2.md and LEDGER rows `climb-r2`. Resume with the Workflow
resumeFromRunId of that run; a fresh session can rebuild state from pool-r2.jsonl and queue-r2.json.
