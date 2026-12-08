# Investigation: the Φ-certificate per-sample budget and the per-L-run work budget

Append-only record for `permutation-constructor-golf--phi-certificate-run-budget` (mechanism
`run-start-sample-budget`), acquired 2026-12-08 00:32Z from `origin/master` `aec91bad`.

## Question

[`2026-12-07-phi-copy-spelling.md`](../../../frontier/atlas/products/2026-12-07-phi-copy-spelling.md)
left one open term in chain-seeded acquisition: the run-start suffix-array samples (the Φ
certificate). Its next question: is there a source for those samples cheaper than 1.68 `r` `LF`
steps, against 0.031 `n` of room? This is lead 0's paper pre-screen for that source: how much may
a certificate cost **per sample**, per block, before the route stops undercutting `OpenCells`'
own visits; does any known exact source fit; and what general per-`L`-run budget does `OpenCells`
set for any acquisition?

## Kind and honesty note

Arithmetic over two pinned, published count tables; nothing is timed, re-measured or newly
decoded. The aggregate figure was first computed exploratorily before this record existed; the
script then recomputed everything from hash-checked inputs. There is no measured comparison and
hence no timing registration. Units are the counts every receipt in this line uses (`OpenCells`
visits, `LF`/Φ steps, literals), not nanoseconds.

## Inputs (draws-on, pinned at `aec91bad`)

- `research/permutation-product-probes/phi-copy-spelling/data/census_heldout.tsv`
  SHA-256 `4b741c98…e0dc`: per held-out block `n`, `r`, `I = [lo, hi)`, `N_pred`.
- `research/synthesis/open-residual-run-floor/data/per_block_run_floor.tsv`
  SHA-256 `e7663a47…3e56`: per block `open16_vis` (`OpenCells` visits at the production
  `τ = 16`), `r_orig`, all five corpora.

Join: the 116 held-out rows in file order; the script asserts equal `n` and `r` row by row
(116/116) and `N_pred = r` (the Φ-copy identity) on every block. Totals reproduce the published
pins: `V = 13,525,480`, `r = N_pred = 7,508,693`, `Σ|I| = 2,831,933` (0.0271 `n`).

## The bound

Chain-seeded acquisition with Φ-copy spelling pays, before anything still uncharged (resolution
of copied letters, derived-letter ranking, move-structure build, toehold and the consumer
itself), `|I|` Φ steps for the boundary walk, `X = r` literals, and `c · r` for a certificate
that costs `c` per sample. Undercutting `OpenCells`' whole decode (`V` visits) needs

    c < c* = (V − |I| − r) / r = V/r − 1 − |I|/r.

Every term omitted from the left side only lowers `c*`, so `c*` is a necessary budget, not a
sufficient one. Comparing an acquisition with the whole decode is itself generous: the derived
consumer still has to run.

## Results (`data/summary.txt`, `data/per_block_budget.tsv`)

- `V / r = 1.8013`; aggregate `c* = 0.4242` per sample.
- Per block `c*`: min −0.058, median 0.445, max 0.759. One block fails even with a free
  certificate.
- Blocks admitting `c = 1`: **0/116**. `c = 0.5`: 38/116. `c = 0.25`: 99/116.
- Known exact sources: weight-only Rauzy–Veech / Cells induction 1.68–1.87 per sample; a full
  `LF` lap `n / r` (median about 14); Kempa's `O(n / log n + r log⁵ n)` is asymptotic only, with
  polylogarithmic work per sample. None comes within a factor of 2 of `c*`.

**Per-`L`-run work budget (all corpora).** `OpenCells` makes 1.71–1.98 visits per BWT `L`-run
in aggregate on every measured corpus (held-out 1.80, train 1.71, docs_md 1.76, src_rs 1.98,
repo_json 1.78; per block 1.11–2.19). Consequently any acquisition that performs two unit-cost
operations per `L`-run (one literal and one sample, say, or one record pass and one link) is
already at or above `OpenCells`' total visit count on every corpus in aggregate, on 94/116
held-out and 108/117 train blocks, and on every dense-corpus block.

## Disposition

The Φ-certificate route is closed for every known exact source: the budget is under one
operation per sample on all 116 held-out blocks, and the best known source pays 1.68–1.87. The
route reopens only for a source of run-start samples that costs less than about 0.42 unit
operations per sample in aggregate (0.76 on the most favourable block) **and** brings its own
account of the uncharged terms. That would have to be a source that does not spend a dependent
step per sample; none is known. Recorded as a dead end, scoped to this route and these unit
counts.

The per-`L`-run budget is offered as a reusable pre-screen for this programme: state an
acquisition's operations per `L`-run on paper and compare with 1.7–2.0 before implementing it.

## Caveats

Counts, not time: a sample-producing step and an `OpenCells` visit (a dependent load plus about
7.7 bytes of emission) need not cost the same; a source whose per-sample operation is much
cheaper than a visit in time would need its own timed comparison, and none is proposed. Held-out
Wikidata for `c*`; `I` is the published `top_3gram` interval of the phi-copy census.
