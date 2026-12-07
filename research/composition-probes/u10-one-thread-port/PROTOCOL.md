# u10-one-thread-port: frozen protocol

Investigation `decoder-composition--u10-one-thread-port` (programme `decoder-composition`), drawing
on `decoder-composition--u10-sequential-attribution` (pin `317b8870`). Frozen at this commit,
before any instruction count, wall time or RSS is taken. The block census (`data/census_*.tsv`,
route by block, no timing) was taken first to check that the arms route as designed. Any change
to arms, corpora or rules is a new registration.

## Question

U10 executes 0.756x the shipped one-thread instructions on Wikidata; 42% of that gap is shipped
`OpenCells` in place of `Cells`, and all of the 0.67x RSS. Shipped `OpenCells` at one thread was
already tried as a full route (`low-thread-open-unification`, i9 STOP on text/1 wall 1.024).
The reason is read here from the code: `Cells` and `OpenCells` both take the run-records route,
but `OpenCells` sends the blocks it refuses to `Segmented`, which `Cells` does not do on text.
U10 avoided this with #2483's header routing.

**Can a kernel that routes each block before the open kernel touches it, sending it either to
shipped `OpenCells` or to shipped `Cells`, keep `OpenCells`' Wikidata instruction and memory gain
at one thread while matching `Cells` on text and runs?** If so, that kernel is the candidate
for a physical one-thread i9 comparison against its merge base.

## Arms (one binary, `src/main.rs`, all on the calling thread, shipped kernels unchanged)

| arm | inverse kernel |
|---|---|
| `ship_reader` | shipped `BzReader::new` (Seq(Cells)), the i9's one-thread default |
| `ship_cells` | shipped `Scanner` + `decode_block::<Cells>` |
| `ship_open` | as `ship_cells` with `OpenCells` |
| `R_rec` | `Routed`: `OpenCells` iff the block's record share is in `OpenCells`' own admission range `1/64 <= r/n < 0.21`, else `Cells` |
| `R_sym` | `Routed`: `OpenCells` iff `syms < 0.32 * max_len` (#2483's fast header rule on the exact symbol count), else `Cells` |
| `R_rec_sym` | `Routed`: both conditions |

The column route (`takes_runs` false) and in-place inversion are `Cells`' in every routed arm.

## Corpora

`wikidata.bz2` SHA-256 `82f65ace…c29915` (431 blocks, rebuilt from `bench-data` `a0692452`);
`text.bz2` `dfdb0c7c…` and `runs.bz2` `af3be4d1…` from `bench/u9-u10-transfer` (`79c87a32`).

## Measurements

1. **Exactness:** every arm's full output (`--out`) SHA-256 equals `ship_reader`'s on all three
   corpora.
2. **Deterministic instruction counts:** `valgrind --tool=callgrind` `Ir`, no cache simulation,
   every arm on every corpus, once (baseline x86-64 build, runtime kernel detection).
3. **Peak RSS:** `VmHWM` of a plain run, three runs an arm on each corpus, median.
4. **VM wall:** descriptive only, never a verdict (attribution's VM gate was VOID at 1.28-1.31).

## Decision rule (frozen)

A routed arm **qualifies** for the physical step iff all hold:
- byte-exact on all three corpora;
- text `Ir` <= 1.005x and runs `Ir` <= 1.005x `ship_reader`'s;
- Wikidata `Ir` <= 0.95x `ship_reader`'s;
- Wikidata `VmHWM` median <= 0.75x `ship_reader`'s; text and runs <= 1.05x.

The qualifying arm with the lowest Wikidata `Ir` is the candidate. None qualifying is a STOP for
this port shape (a scoped dead-end row). Qualifying is not a verdict: only the physical i9
comparison, frozen separately with its own independent review, can be.

## Budget

90 minutes of this container's machine time; the record says what was spent.

## Stage 1b addendum (frozen before its counts, after Stage 1's)

Stage 1 observation 2: the one runs block (`r/n = 0.183`) is refused by `OpenCells`' `within_cap`
pre-scan and inverted by `Segmented`, +5.4% instructions against `Cells`. **Arm `R_rec_sym_wc`:**
`R_rec_sym`, except that a block in `OpenCells`' pre-scanned band (`0.15 <= r/n < 0.21`, outside
`lazy_counts_admit`) is first checked by an exact copy of `open.rs`' `within_cap` (`LIMIT = 16`,
`Cap::dense(n)`), and goes to `Cells` when it fails. A block that passes is scanned again inside
`OpenCells` (the cost is charged). Measured as Stage 1: parity, Callgrind `Ir` on all three
corpora, `VmHWM` medians of three.

**Rule:** `R_rec_sym_wc` replaces `R_rec_sym` as the physical candidate iff it is byte-exact on
all three corpora, its runs `Ir` is at most 1.005x `ship_cells`', its Wikidata `Ir` at most
1.002x `R_rec_sym`'s, its text `Ir` at most 1.001x `ship_cells`', and its VmHWM passes Stage 1's
bars. Otherwise `R_rec_sym` stays the candidate. Either way the Stage 2 panel is re-registered
only if the candidate changes.
