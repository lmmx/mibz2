# OSF in `src/`, behind `out-scratch-flat`

Investigation `decoder-composition--osf-production-port` (mechanism `out-scratch-flat-src-port`).
Follows [`pshl-flat-tour-i9`](../pshl-flat-tour-i9/README.md) (#3206, #3213). On the i9, #3200's
`OSF` was the only one of the seven Flat/Tour campaigns that is a fully paid gain inside the
whole-block pool: Wikidata ×4 at 10 threads in 130.58 against 152.86 ms (0.8563 [0.8491, 0.8636]),
DRAM −9.7%, peak RSS unchanged, 0.894× at 20 threads. This ports exactly that composition into
`src/` as compiled code behind a non-default feature. It is not a production default, and it
makes no adoption claim.

## What it is

- [`src/open/endpoint/out_scratch_flat.rs`](../../../src/open/endpoint/out_scratch_flat.rs):
  `OutScratchFlat`. The construction spells each elimination step's word at once onto a flat tape
  in the dead tail of the block's own output buffer (past the chunks `outq` used). It seals short
  words inline and copies long words into `spelling`, deduplicating them through a table in dead
  `edges`. If the tail is too small, or the tape overflows, it returns `None` before writing any
  band, code or spelling. The caller then builds the block with `induced_inline_short` (the
  stock elimination and rules) **inside Open**, so `None` never leaves the kernel.
- [`src/open/out_tail_tour.rs`](../../../src/open/out_tail_tour.rs): `OutTailU16_V2`. It walks from
  96 anchors, eight lanes at a time in 32-step quanta, into 512-byte `u16` pages carved from the
  top of the unwritten output buffer, then spells bottom-up. Past the hoisted check, the codes not
  yet spelled move into the dead `edges`. It returns `false` (the stock walk then rewrites `out`)
  whenever its preconditions fail or phase 1 finds no single covering cycle. Its only retained
  state is the page list.
- Wiring, all `#[cfg(feature = "out-scratch-flat")]`:
  - `Kernel::induced_shipped` takes the dead output tail (`outq::Heads::free_offset`) and calls
    `induced_out_scratch_flat`.
  - `Kernel::walk` tries the tour first.
  - `finish`/`finish_with` take `out` mutably only under the feature.

  With the feature off, every signature and path is as before. `a6b-endpoint-redesign`'s narrow
  path is unchanged. With `compact-flat` also on, `out-scratch-flat` takes precedence.

**The code is the measured code.** [`extract.py`](extract.py) generates both modules by exact line
ranges from #3200's overlay. It removes only the other research modes (reference flat, ranked
inline, the other walks), the telemetry counters and diagnostics, and the runtime mode switch, and
fixes `RANK = false` and `FLAT_LONG = false` as `OSF` ran. It then runs `rustfmt`, and re-running it
reproduces both files byte for byte. One `clippy::needless_range_loop` is allowed on the measured
lane loop rather than rewritten. No `unsafe`.

## Exactness defect found in review, and its repair

The independent exact-head review of `87c4083a` (review 6321035637) found that the tour, as
#3200's overlay measured it, is **not exact on every valid stream**. Phase 1 proves only that the
*retained* rows form one cycle. When another LF cycle consists only of thick (contracted) rows,
the cycle through the marked row spells fewer than `n` bytes. libbzip2 (and the stock walk, with
`repeat`) then repeats that cycle to `n`. The overlay instead returned `false` from phase 2 after
its evacuation had already overwritten `edges`, so the stock walk read garbage.

The reviewer reproduced this on valid crafted streams: the BWT of word-salad text with 1,000 rows
of one byte inserted where LF fixes them. It gave wrong kernel output, and BlockCrc or
RunUnfinished end to end, where libbzip2 and stock decode.

Wikidata and the guards never take this case. Every arm of `pshl-flat-tour-i9` was byte-exact on
them, so its timings stand. The defect is in the measured code, not the timing.

**Repair** (`extract.py`'s `REPAIRS`, applied by exact replacement after extraction): phase 2 now
ends exactly as the stock walk does (`emit`):
- a short cycle is truncated and repeated to `n`;
- a word past `n` is clamped;
- phase 2 never returns `false`.

Only phase 1, before anything is overwritten (`links` is restored first), can still hand over to the
stock walk. The repair touches phase 2's three exits and adds one `finish`; the hot loops are
unchanged. `spirals::off_cycle_thick_strip_is_exact` builds three such columns: it fails before
the repair and passes after. The reviewer's four crafted `.bz2` streams now decode byte-exact
against libbzip2 through the pool and `seq`.

## Verification (cloud VM, 13 December)

- **Library suite:**

  | build | passed | failed | ignored |
  |---|---|---|---|
  | default | 226 | 0 | 2 |
  | `--features out-scratch-flat` | 223 | 0 | 6 |
  | with `pooled-division` and `compact-flat` too | 235 | 0 | 6 |

  `clippy --all-features --all-targets` and `clippy --features out-scratch-flat` are clean.
- **Five stock-internals tests resolved under the feature, output assertions kept:**
  - `checks::dictionary_reuse_matches_each_blocks_plain_inverse`: the short-word dedup statistic
    is gated to the stock construction; its output assertion runs.
  - The three `spirals::` tests assert the stock construction's spiral contraction, which `OSF`
    does not run. They are ignored under the feature, with the reason stated. A new test,
    `spirals::out_scratch_flat_exact_on_spiral_and_arbitrary_columns`, runs all their columns
    (the 300,000-row spirals, the two- and three-run shapes, `b5`'s arbitrary columns, and every
    small binary and ternary column at every row) through the feature against the plain inverse.
  - `mux::regions_live_before_their_last_read` poisons through hooks inside the stock construction
    and is ignored under the feature. Its companion `regions_dead_after_their_last_read` still
    passes, but vacuously on this path. `OSF`'s own deadness claims (the out tail, the evacuated
    `edges`) are covered end to end below.
- **End to end against stock** ([`verify_port.py`](verify_port.py), reusing `pshl-flat-tour-i9`'s
  verification unchanged on two arms built from today's `src/`):
  - 12/12 byte-exact decodes against libbzip2: Wikidata ×4 pool, ×1 `seq`, and the four guards.
  - 48/48 damaged-input replies identical to stock (exit, error, partial bytes and fold) through
    `seq` and the pool. Half of them reach inversion and fail on block CRC with stock's computed CRC.
- **Engaged:** paired wall on the pool (3 workers, Wikidata ×4), feature over stock, 0.9213
  [0.8567, 0.9906] over 7 rounds, against the overlay's 0.899 in the same harness.

## Next

1. Independent exact-head review (correctness, the fallback, the feature gating, the tests).
2. One frozen, fully paid composed i9 run: this port with
   [`pshl-memory-relief`](../pshl-memory-relief/README.md)'s incremental discovery at its
   near-neutral window (PI4), against PSHL. It answers whether reduced worker scratch and
   incremental discovery together relieve the pool's memory costs while keeping `OSF`'s gain.
3. Before any C6 step: off-Wikidata corpora at the thread counts PERFORMANCE-POLICY requires.
   A CI job that builds and tests `out-scratch-flat` is a pre-adoption item: `.github/workflows`
   is protected (RULES D).
