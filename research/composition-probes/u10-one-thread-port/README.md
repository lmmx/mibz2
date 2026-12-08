# decoder-composition--u10-one-thread-port

**Question ([PROTOCOL.md](PROTOCOL.md), frozen at `ce661676` before any count):** can a kernel
that routes each block, before the open kernel touches it, to shipped `OpenCells` or to shipped
`Cells` keep `OpenCells`' one-thread Wikidata instruction and memory gain while matching `Cells`
on text and runs? It is the smallest port of U10's one-thread advantage that
`decoder-composition--u10-sequential-attribution` identified, and differs from
`low-thread-open-unification`'s STOPped full route (i9 text/1 wall 1.024) by its routing.

Comparative development only: nothing here changes a default or admits a port.

## Why the full route lost text (read from the code)

`Cells` and `OpenCells` both read run records (`reads_runs`), so on every block `takes_runs`
admits they take the same records route. They differ in what happens to a block the open kernel
will not take: `OpenCells` sends it to `Segmented` (`open.rs` `invert_runs`), `Cells` first tries
its own induction (`cells.rs` `attempt`). On text the open kernel is offered 7 of 15 blocks by its
record count (`r/n` in `[1/64, 0.21)`) and refuses them after its first pass or `within_cap`;
U10's #2483 header rule (`syms >= 0.32 * max_len`) catches all 15 before any open-kernel work.

## Record (append-only)

- 2026-12-06, Stage 1 (frozen protocol): driver [src/main.rs](src/main.rs)
  (`#![forbid(unsafe_code)]`, path dependency on master `3446fede`, `moonshot` for
  `Runs::records` only). The routed kernel is composed from shipped `OpenCells` and `Cells`
  outside `src/`; the symbol rule reaches it through a thread-local set from the block's symbols.
  Block census first ([data/census_*.tsv](data/)): `R_rec_sym` sends Wikidata's 233 open-range
  blocks to `OpenCells`, its 150 others and 48 column blocks to `Cells`, all 15 text blocks to
  `Cells`, and the one runs block to `OpenCells`.
- **Exactness:** all six arms give the registered SHA-256 on all three corpora
  ([data/parity_sha256.tsv](data/parity_sha256.tsv): `3f075e30…` wikidata 209,700,196 B,
  `d28ec633…` text, `6969ab7d…` runs).
- **Callgrind `Ir` and `VmHWM`** ([data/callgrind_ir.tsv](data/callgrind_ir.tsv),
  [data/runs_rss_wall.tsv](data/runs_rss_wall.tsv), [data/table.md](data/table.md)):

  | corpus | arm | Ir / `ship_reader` | Ir / `ship_cells` | VmHWM / `ship_reader` |
  |---|---|---:|---:|---:|
  | wikidata | `ship_cells` | 0.950 | 1.000 | 0.772 |
  | wikidata | `ship_open` | 0.868 | 0.914 | 0.474 |
  | wikidata | **`R_rec_sym`** | **0.868** | **0.914** | **0.473** |
  | text | `ship_open` | 1.003 | 1.043 | 0.856 |
  | text | `R_rec` | 1.004 | 1.045 | 1.196 |
  | text | `R_sym` | 0.962 | 1.001 | 1.083 |
  | text | **`R_rec_sym`** | **0.961** | **1.000** | **0.859** |
  | runs | `ship_open` | 0.695 | 1.054 | 0.994 |
  | runs | **`R_rec_sym`** | **0.695** | **1.054** | **0.990** |

- **Frozen rule: `R_rec_sym` qualifies** (exact; text 0.961 and runs 0.695 <= 1.005; Wikidata
  0.868 <= 0.95; VmHWM 0.473 <= 0.75, text 0.859 and runs 0.990 <= 1.05). `R_rec` (text RSS
  1.196) and `R_sym` (text RSS 1.083) do not: each holds both kernels' buffers on text. VM wall
  is descriptive only ([data/runs_rss_wall.tsv](data/runs_rss_wall.tsv)).
- **Observations, not verdicts.** (1) Against the matched driver (`ship_cells`), the routed
  kernel is 0.914x on Wikidata and exactly `Cells` on text (+210 instructions): the text penalty
  that stopped the full route is gone, by construction. (2) The one runs block (`r/n = 0.183`,
  the dense band) is refused by `OpenCells` after its `within_cap` pre-scan and inverted by
  `Segmented` ([data/top_runs_R_rec_sym.txt](data/top_runs_R_rec_sym.txt)), where `Cells`
  would have taken it: +5.4% instructions on that corpus against `Cells`. A port that sends
  `OpenCells`' own refusals to `Cells` instead of `Segmented` would remove it; that is a
  `src/open.rs` change and a new registration, not this candidate. (3) `ship_reader` costs
  5% (Wikidata) to 52% (runs) more instructions than the same kernel under the scanner loop:
  the reader's own delivery, outside this question.

Budget: about 20 minutes of the 90 registered.

## Next step

A physical one-thread i9 panel in one `ab` binary, same file, kernels differing alone:
`seq-cells` (scanner + `decode_block::<Cells>`), its A/A twin, `seq-routed` (`R_rec_sym`),
`seq-open`, and shipped `mibz2` at T = 1 as the reference, on the i9 transfer panel's three
corpora. Only that comparison, frozen with its own independent review, can say whether the
0.914x instruction ratio becomes one-thread wall.

- 2026-12-06, Stage 2 registered ([PHYSICAL.md](PHYSICAL.md), [score.py](score.py), recipes
  `bench/cooperative/bench-u10port-{wiki,text,runs}.json`, on `bench/u10-one-thread-port`):
  five same-binary `ab` arms at one thread (`examples/ab.rs` `seq_blocks`, `SeqRouted`, under
  `moonshot`), guard corpora in tree. Before registration on this VM: `clippy --example ab
  --all-features -D warnings` clean; one `ab` round gave equal full-output hashes for all five
  arms on text and runs ([data/ab_smoke.jsonl](data/ab_smoke.jsonl)); `score.py` ran end to end
  on four real `measure_batch` batches a panel (local paths, short settle; Wikidata stood in by
  runs) and scored every panel INVALID by its A/A gate, as VM noise should. Those batches are a
  scorer check, not data. Awaiting one independent C6 review of the registration at the ready
  pin, then the ready tags and queue rows.

- 2026-12-06, Stage 1b ([PROTOCOL.md](PROTOCOL.md) addendum, frozen at `eb5addce` before its
  counts; [data/stage1b/](data/stage1b/)): `R_rec_sym_wc` (Stage 1 observation 2's rescue: blocks
  in `OpenCells`' pre-scanned band that fail an exact copy of `within_cap` go to `Cells`) is
  byte-exact on all three corpora but **does not qualify**: runs `Ir` 20,600,162 (1.058x
  `ship_cells`, bar 1.005) and Wikidata 3,866,483,159 (1.0049x `R_rec_sym`, bar 1.002); text
  396,895,946 (1.000x). **Correction to Stage 1 observation 2:** the runs block *passes*
  `within_cap` (the copy sent it on to `OpenCells`, which scanned again: the extra 85 k
  instructions) and is refused inside the open kernel's first pass (`try_run`'s cap), after
  which `OpenCells` inverts it with `Segmented`. A rescue of that refusal has to live inside
  `OpenCellsOf` (its fallback `Cells` instead of `Segmented`), a `src/open.rs` change and a
  registration of its own. `R_rec_sym` stays the Stage 2 candidate; the panel at `d478e888`
  is unchanged.

- 2026-12-07, **Stage 2 readback: `TRANSFERS`** (frozen [PHYSICAL.md](PHYSICAL.md) and
  [score.py](score.py), unchanged since registration; i9, ready pin `dc1797f6`, whose measured
  inputs are identical to `d478e888`). Three final bundles on `evidence`, sha256-checked and
  accepted by `bench/cooperative.py --verify-bundle`, bundled plans identical to the recipes at
  the pin ([data/physical/bundles.tsv](data/physical/bundles.tsv)). Scorer output:
  [data/physical/score.json](data/physical/score.json). 20 paired rounds per corpus; all
  three panels valid.

  | corpus | A/A GM [95%] | ref IQR/med | `seq-routed / seq-cells` GM [95%] | rounds < 1 | peak RSS |
  |---|---|---:|---|---:|---:|
  | Wikidata (primary) | 1.003 [0.985, 1.021] | 2.9% | **0.943 [0.934, 0.952]** | 20/20 | **0.635** |
  | text (guard) | 0.995 [0.980, 1.011] | 3.8% | 0.986 [0.968, 1.004] | 12/20 | 1.010 |
  | runs (guard) | 0.996 [0.983, 1.009] | 3.7% | 0.998 [0.983, 1.013] | 9/20 | 1.000 |

  Primary `TRANSFERS` (upper bound 0.952 < 0.98); no `GUARD-HARM` (text lower bound 0.968,
  runs 0.983); no `RSS-HARM`. Medians (s): Wikidata `seq-cells` 0.3332, `seq-routed` 0.3121.
  **Descriptive only:** `seq-open / seq-cells` is 0.947 [0.934, 0.960] on Wikidata, 1.022
  [0.991, 1.054] on text (the full route's text cost, smaller under this driver and its
  interval crosses 1), 0.999 on runs; `seq-routed / seq-open` is 0.996 [0.985, 1.007] on
  Wikidata and 0.965 [0.934, 0.997] on text, so routing keeps the open kernel's Wikidata gain
  and removes its text cost. CPU ratios track wall (0.936 Wikidata). Shipped `mibz2` (reader)
  against `seq-cells`: 1.020 Wikidata, 1.019 text, 1.279 runs (its delivery overhead on a
  ~5 ms decode). The 0.914x instruction ratio became 0.943x one-thread wall.

  Consequence (PHYSICAL.md): the production port is registered as its own claim,
  [`u10-one-thread-port-production`](../../../frontier/claims/u10-one-thread-port-production.toml).
  Nothing here adopts it.
