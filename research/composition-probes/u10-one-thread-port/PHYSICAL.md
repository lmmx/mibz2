# u10-one-thread-port: frozen physical registration (Stage 2)

Frozen before any physical data, at the commit that adds it on `bench/u10-one-thread-port`.
Stage 1 ([PROTOCOL.md](PROTOCOL.md), [README.md](README.md)) chose `R_rec_sym` by its frozen
rule from deterministic counts: 0.914x `Cells`' instructions on Wikidata under the same driver,
exactly `Cells` on text, 1.054x on the one runs block, 0.61x `Cells`' peak RSS on Wikidata.
This registration asks only whether that becomes one-thread wall on the i9. It is
comparative development: no default changes and no adoption follows from it.

## Recipes (one ready pin, three single-corpus panels)

`bench/cooperative/bench-u10port-wiki.json` (`corpora/wikidata.bz2`, `82f65ace…`, as the U9/U10
transfer panel's), `-text` and `-runs` (in tree at `corpora/`, the transfer panel's `dfdb0c7c…`
and `af3be4d1…`). Each: `ab` threads `1`; 4 batches of 5 paired global rounds (20 rounds, two
full rotate-and-reverse cycles of the five arms) after one discarded warmup round a batch;
unpinned, `--settle 0`, 100 ms pre-spin, sysfs state recorded, a 60 s settle before each batch;
harness built at the pin by `cargo build --release --example ab --locked --features moonshot`
(`moonshot` only makes `Runs::records` public). Budgets: Wikidata 300 s a batch, 1,200 s;
each guard 150 s a batch, 600 s; investigation ceiling 3,600 s of measured effort.
`roles.candidate` is master `3446fede` (no `src/` change on this branch).

## Arms (`examples/ab.rs`, one binary)

| arm | decoder |
|---|---|
| `seq-cells` | file read whole, shipped `Scanner` + `decode_block::<Cells>` on the calling thread, one reused output buffer (**reference**) |
| `seq-cells-aa` | identical to `seq-cells` (A/A) |
| `seq-routed` | as `seq-cells` with `SeqRouted` (`R_rec_sym`) (**candidate**) |
| `seq-open` | as `seq-cells` with shipped `OpenCells` (the STOPped full route's kernel) |
| `mibz2` | shipped `BzReader::new` (descriptive: the reader's own delivery) |

The four `seq-*` arms differ in the kernel alone. Every arm hashes its full output and `ab`
rejects a grid whose outputs differ.

## Scoring (fixed before data; `score.py`)

For a pair X/R on a corpus: the per-round wall ratio, paired by global round; the geometric
mean (GM) and its 95% interval over the 20 rounds (`bench/coop_decoder.py` `geo_ci`). Peak
RSS: the ratio of medians. Only bundles `bench/cooperative.py verify` accepted, then
`verify_grid`, are scored; partial batches are never evidence.

- **Validity (each corpus):** `seq-cells-aa / seq-cells` GM in `[0.98, 1.02]` with its
  interval containing 1.00, and the reference's wall IQR/median at most 20%. For runs (a
  ~5 ms decode) the A/A GM band is `[0.97, 1.03]`. An invalid corpus gives no verdict.
- **Primary (Wikidata):** `seq-routed / seq-cells`: `TRANSFERS` when the interval's upper bound
  is below 0.98; `HARM` when its lower bound is above 1.02; otherwise `NEUTRAL`.
- **Guards (text, runs):** `GUARD-HARM` when `seq-routed / seq-cells`'s lower bound is above
  1.02 (text) or 1.03 (runs).
- **Memory:** `RSS-HARM` when `seq-routed / seq-cells` peak RSS is above 1.05 on any corpus.
- **Verdict:** `TRANSFERS` (primary TRANSFERS, both guards valid with no GUARD-HARM, no
  RSS-HARM); `TRANSFERS-GUARDED` (primary TRANSFERS, but a GUARD-HARM, an invalid guard or
  RSS-HARM, each named); `NEUTRAL`; `HARM`; `INVALID` (Wikidata invalid).
- **Descriptive only:** `seq-open / seq-cells` on every corpus (does the full route's text cost
  reproduce under the fixed driver?), `seq-routed / seq-open`, `mibz2 / seq-cells`, CPU ratios.

## What each verdict leads to

- `TRANSFERS`: the production port is justified as its own claim: `R_rec_sym` as a shipped
  kernel behind `BzReader::new`'s one-thread route (a per-block routing hook in `decode_block`
  in place of the thread-local; owned paths `src/open.rs`, `src/lib.rs`, `src/read.rs`), with a
  merge-base i9 comparison, B5 not required (no unsafe), C6 review of its own registration.
- `TRANSFERS-GUARDED`: a distinct rescue for the named guard (for runs, `OpenCells`' refusals to
  `Cells` instead of `Segmented`, Stage 1 observation 2), registered anew.
- `NEUTRAL` / `HARM`: a scoped dead-end row for this port shape at one thread; the instruction
  ratio did not become wall.

## Exactness (before registration, this VM)

Stage 1 parity covers the kernels (`data/parity_sha256.tsv`). The `ab` arms: one round on
text and runs gave equal full-output hashes for all five arms (`data/ab_smoke.jsonl`). The
branch adds no `unsafe` and changes no `src/` file.
