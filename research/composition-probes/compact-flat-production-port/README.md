# Compact flat spelling as a src port, measured inside the fully paid pool

Investigation `decoder-composition--compact-flat-production-port` (mechanism
`compact-flat-src-port-contract`). Registered 13 December 2026, **before any physical timing**,
under the owner's 13 December brief (run record `swarm/run/20261213T142533Z-574978`): transfer
the recovery campaigns' Flat/Tour gains into a fully paid physical decoder improvement against
the strongest fully paid PSHL comparator, resolving the outstanding correctness and
internal-contract issues on the way. Research only: the port is behind a non-default cargo
feature (`compact-flat`); nothing here changes a production default, adoption or release gate.

## Why this mechanism, and how it relates to the others

Every Flat/Tour composition that won on the VM in the recovery campaigns (#3199 Inline3-CompactFlat
with PagedTour, #3200 OutScratchFlat with OutTailU16, #3201 Reclaim-Flat with TM-Pool, #3202
selective-LONG compact flat with paged u16 tour, #3203 CompactFlat, #3204 QuantumTag with a
shared-pool compact flat) contains the same **Flat half**: the elimination spells each step's word
at once onto a bounded transient tape, instead of building a rule DAG that is expanded later, and
only long words are then compacted, with sharing, into the L2-resident `spelling`. They differ in
the **Tour half** (how a block's order is recovered and emitted: stock `lanes::walk`, a paged u16
tape, a pool, quantum tags) and in details of the Flat half (where the tape lives, short-word
handling, inline-3 packing).

These overlap, so their VM percentages cannot be added: each one already contains the Flat half's
saving. The head-to-head physical screen of the overlays belongs to the sibling investigation
`decoder-composition--pshl-flat-tour-i9`. This investigation takes the one piece common to all of
them and the only one that changes nothing downstream, `CompactFlat` (#3203, Rescue A: zero
`lanes.rs` changes, 0 B tour tape, stock `long_word` format), and asks the production question the
overlays leave open: **does a real src port, with the overlays' internal-contract failures
resolved, keep the gain on the physical i9 inside the fully paid pool?** A Tour half, if one wins
the sibling's screen, composes on top of this port; it does not replace it.

**Overlap with the sibling's recipe, stated before either runs.** `bench-pshl-flat-tour-i9`
(#3206) carries #3203's `cf` overlay beside the Flat/Tour compositions in the same pool. Its VM
screen (4 vCPUs, pool at 3 workers, 5 rounds) put `cf` alone at 0.9731 [0.9523, 0.9943] x stock
wall and #3200's OT2_U16_OSF at 0.899x: the Flat half alone keeps roughly a quarter of the
leaders' gain there, and most of it comes with a tour. The two runs therefore overlap on
CF-in-PSHL, but they ask different questions: that screen ranks overlays; this run measures the
src port, with its exact in-kernel fallback, at three worker counts against PSHL, as the base that
any winning Tour half would be ported onto. Neither run's CF figure is added to the other's.

Closest prior attempts: #3072 `Flat` (flat elimination without compaction: regressed
`lanes::walk` by L1d pressure, VM `F/S 0.979-1.029`); #3203 `cf` (this mechanism as an overlay,
VM `0.885-0.957x` CPU against unmodified stock across six public routes, RSS `1.009-1.026x`);
#3201 `SLF_Pool` (the Flat half with a time-multiplexed tour pool, whose isolated
`cargo test --lib open::` showed 13 internal-contract failures); the physical i9 tour runs
(`frontier/deltas/2026-12-12-sentinel-tour-paid-readback.md`, `2026-12-12-tour-release-readback.md`:
the Tour half's CPU saving at eight serial-scanned workers did not reach elapsed time, and its tape
added DRAM traffic). What changes here: a real src port (not a text-patched overlay), measured in
the parallel-scanned pool (PSHL's architecture), with the Tour half absent.

## The port (`src/open/endpoint/compact_flat.rs`, feature `compact-flat`)

- `Kernel::induced_flat` runs the shipped elimination's steps on the same node arena in `edges`
  (shipped `Narrow`/`Wide` layouts, spirals contracted by squaring), spelling each join onto a
  512 KiB tape kept in the endpoint's scratch (`FlatScratch`), then reads the bands off the nodes
  exactly as the shipped construction does. Short words go inline zero-padded, as the shipped
  entries; long words go into `spelling` in the stock `long_slot` format, shared through a
  one-probe 2,048-entry table that compares complete bytes. `lanes`, `emit`, the wiring and every
  other consumer are unchanged.
- No `unsafe` (B5 does not apply). Tape spans keep a 19-bit start and a 13-bit length, with an
  escaped 4-byte length for spans of 8,191 bytes or more; every copy is bounds-checked, and the
  short-copy fast path stays inside the tape's 32-byte slack.

### Internal-contract issues and how they are resolved

The overlays' isolated `cargo test --lib open::` runs failed 13 tests (#3201) and 11 tests (#3204).
The causes, and this port's resolution, with the full stock suite (`cargo test --release`, 229 lib
tests and every integration test) passing with and without the feature:

1. **Tape overflow returned `None` to `Open::invert`** (adversarial spiral and dense columns), so
   tests asserting Open inverts every admitted block failed. Here the overflow fallback is **inside
   Open and exact**: `induced_flat` returns `None` before writing any band, code or spelling, and
   the caller runs the shipped `induced` for that block from the untouched strips. The tape never
   decides admission.
2. **The image order's lifetime** (`mux::regions_dead_after_their_last_read`): the fallback reads
   the image order again, so it is dead only once the flat elimination has succeeded. The port
   poisons it there, and the lifetime test passes on that contract. The control tests (poisoning
   before the last read breaks the block) pass unchanged.
3. **Rules** (`spirals::spirals_on_arbitrary_columns` counts columns where contraction makes fewer
   rules): the flat construction's rules are its joins, `Counts::rules` = joins spelled. Contraction
   still makes fewer joins, and the test passes unchanged.
4. **Short-word sharing** (`checks::dictionary_reuse_matches_each_blocks_plain_inverse`): passes
   unchanged; only long words are shared, and the port's own test checks long-word sharing directly.
5. **The words-per-band counts** (`words`, `copies`, `traced`, `thick_area`, `unit_work`,
   `longest`) are computed from each span's length, as the shipped loop computes them from rule
   heights, and agree (the spirals tests compare them across loops).
6. **Test hooks** (`force_wide`, `spirals`, the clobber points) are honoured by the flat path.

New tests (`compact_flat::tests`): the flat path is taken and spells every band (rows, destination
and bytes) as the shipped construction does on five column shapes and three rows each; a tape
forced too small falls back exactly and the same kernel then builds flat again; long words are
shared.

Local VM sanity only (not evidence, a 4-vCPU VM with a concurrent test build): byte-exact on
Wikidata x4 through `decode_pooled` at two workers, median wall 0.89x of the pin's pool.

## Frozen contract (physical, before data)

Recipe `bench-compact-flat-pshl-i9` (`physical.sh`, `physical.py`). i9-10900K, the baseline codegen
environment, Rust 1.99.1, `--locked --release`, a clean checkout at the ready pin, as the fully paid
pool comparison (`research/composition-probes/fully-paid-pool-x4`, research/fully-paid-pool-x4
76bdc7b5), whose real child, memory-controller accounting and VOID checks this harness reuses. A
fresh process per child: an untimed hashed record pass, the timed decode, an untimed hashed check
pass on the timed arm's own path. Memory-controller bytes and system-wide cycles around the timed
decode only. The child resets `VmHWM` after the record pass (`/proc/self/clear_refs` 5), so the
timed pass's own peak resident set is reported beside the process's.

Three builds of one child source: the pin with `pooled-division` (control), the pin with
`pooled-division` and `compact-flat` (candidate), and v0.5.24 (a62c6de6, extracted unmodified) with
`pooled-division` (PSHL, the strongest shipped fully paid comparator: 151.92 ms in the fully paid
pool run). Every arm folds every delivered byte with the same consumer and lends every block.

| arm | build | corpus | path |
|---|---|---|---|
| `PRL` | pin | Wikidata x4 | pool, 9 workers, real scanning on the pool, lent |
| `PFL` | pin + compact-flat | Wikidata x4 | the same |
| `PSHL` | v0.5.24 | Wikidata x4 | the same |
| `PRL5`, `PFL5` | pin, pin + compact-flat | Wikidata x4 | pool, 4 workers |
| `PRL2`, `PFL2` | pin, pin + compact-flat | Wikidata x4 | pool, 1 worker |
| `RL`, `RFL` | pin, pin + compact-flat | Wikidata x4 | stream decoder, 10 threads, lent |
| `PRL-g`, `PFL-g` | pin, pin + compact-flat | guard `g` in text, runs, records | pool, 9 workers |

Guards: `research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2` (ef63d469...),
`.../runs.bz2` (24141e11...), `research/pooled-division/corpora/records.bz2` (616e54bd...).
12 complete paired rounds, every arm once per round, arm order from
`random.Random(20261213 + round)`, per-child timeout 180 s, one attempt, measurement cap 2,400 s.

## Frozen decision rule (`physical.py score`)

**VOID** (INVALID before measuring where it can be known then) on missing memory-controller counters; candidate and control children that are the same binary; an incomplete grid; a failed or timed-out child; output different from libbzip2 on any
corpus; an invalid wall or missing timed peak; an arm built from the wrong source; a pool arm whose
timed path is not its registered worker count; on Wikidata, a pool arm whose candidates are not
exactly the blocks; differing decoder plans within one build and thread count; arms disagreeing on
a corpus's block count; a reader copy-out; an unreadable package temperature; or an arm whose
median package temperature differs from `PRL`'s by more than 5 C.

**Primary, `PFL` against `PRL`** (paired ratio of walls, 95% interval, `bench/mtf_fold.py`), with
the guards and memory judged as `docs/team/PERFORMANCE-POLICY.md` section 2 judges them (text is a
primary corpus; runs and records are secondary):

- **STOP** if the primary interval is wholly above 1; or text is slower beyond noise
  (`PFL-text/PRL-text` interval wholly above 1); or a secondary guard's point estimate exceeds
  1.10 with its interval wholly above 1 (a one-block guard can pass 1.10 on noise alone); or the timed peak resident set ratio (medians) exceeds 1.10 and is not traded by policy
  rule 4 (a wall gain of at least 5% supported by the whole primary interval, growth at most twice
  that gain, and at most 64 MB). Record a scoped row in `frontier/dead-ends.tsv`.
- **ADVANCE** (an adoption candidate: write its adoption registration next) if not STOP and the
  primary interval is wholly below 1, the paired memory-controller difference's upper bound is at
  most +2% of `PRL`'s median bytes per decode, and each secondary guard's point estimate is at most
  1.05.
- Otherwise **UNRESOLVED**: no repeat of this exact recipe; a distinct justified rescue only.

The guards are small (text 8 blocks, runs 1, records 3), so they bound losses rather than measure
gains; their intervals are reported. (Before any data, the guard and memory limits were aligned
with the performance policy instead of a tighter first draft, which tiny guards could not have
passed on noise alone.)

**Reported, never a verdict:** every arm's median wall, GB/s, process CPU, peak resident sets and
bytes per decode; paired wall and process-CPU ratios for `PFL/PRL`, `PFL5/PRL5`, `PFL2/PRL2`
(worker scaling), `RFL/RL` (the serial-scanner stream), each guard, `PFL/PSHL`, `PRL/PSHL` and
`PFL/RL`; paired wall and memory-controller differences.

Budget: one attempt, `expect=25m` (builds included), cap 2,400 s of measurement.

## Running it

Workstation: `just submit bench-compact-flat-pshl-i9` at the ready pin. Local smoke:
`python3 research/composition-probes/compact-flat-production-port/physical.py run DIR --smoke`.

## Result on the i9 (13 December 2026): UNRESOLVED

One attempt at 35f2ffb7 (`receipts/bench-compact-flat-pshl-i9/20261213T185846Z-35f2ffb7dd48/`,
18:58–19:07Z, exit 0). The bundle is `compact-flat-production-port/run-20261213T185850Z.tar.gz`
at evidence 66598b75, SHA-256 `bc5c436f…8fa9b1`, matching the receipt. The bundle's provenance
records this README and `physical.py` at the registered hashes (`44262244…`, `3703aab6…`).
Rescoring offline with the frozen `physical.py score` at the pin reproduces `outcome.txt` and
`score.json` exactly, with no problems listed. The package temperature was 38–39 C on every
arm. Copies are in `results/i9/`.

**Primary, Wikidata x4, pool at 9 workers:**
- `PFL/PRL` wall was 0.9979 [0.9931, 1.0028] (151.47 against 151.89 ms, about 5.5 GB/s) and
  process CPU 1.0035 [0.9917, 1.0154]. This is a tie.
- Memory-controller bytes rose by **+0.475 GB a decode [+0.423, +0.527]**: 2.971 against
  2.515 GB, which is +18.9% of `PRL`. The ADVANCE limit is +2%, so it is far exceeded.
- The timed peak resident set was 1.044 (113.3 against 108.5 MiB).
- No STOP condition fired. The primary interval spans 1. Text at 1.0285 [0.9962, 1.0618] is
  not wholly above 1. The secondary guards stay well inside their 1.10 limits (runs 1.035
  [0.904, 1.184], records 0.991). Peak RSS is under 1.10. The verdict is **UNRESOLVED**: no
  repeat of this recipe.

**Reported beside it:**
- `PFL/PSHL` was 0.9946 [0.9900, 0.9993], 0.8 ms under v0.5.24's pool, with DRAM +0.43 GB.
  `PRL/PSHL` was 0.9967 [0.9917, 1.0016], so at the pin the control pool is PSHL within noise.
- Worker scaling shows the gain shrinking as workers are added:

  | workers | `PFL/PRL` wall | ms saved | process CPU | DRAM change (GB) |
  |---|---|---|---|---|
  | 1 | 0.9708 [0.9572, 0.9846] | 33.8 | 0.991 | −0.02 [−0.17, +0.12] |
  | 4 | 0.9782 [0.9706, 0.9859] | 6.9 | 0.989 | +0.08 [−0.00, +0.17] |
  | 9 | 0.9979 [0.9931, 1.0028] | — | 1.003 | +0.47 |

- On the stream decoder, `RFL/RL` was 0.9963 [0.9864, 1.0063] with DRAM +0.24 GB [+0.15, +0.32].

**Reading.** The src port repeats, almost exactly, what the `CF` overlay showed in the sibling
head-to-head (#3213: 0.996 [0.981, 1.012], +0.48 GB DRAM a decode at 10 threads). Two different
builds give the same mechanism. The flat elimination saves about 1–3% of compute: 2.9% wall at
one worker and 2.2% at four. But each worker's 512 KiB tape, together with the compacted
spelling, adds memory traffic. That traffic is negligible at one worker and grows to about
+0.47 GB a decode at nine workers, where the pool is bound by the memory controller and the
compute saving no longer shows in elapsed time. This is the same scratch-placement mechanism
#3213 found sinking every Flat/Tour composition except OSF, which reuses dead output and edge
memory instead of allocating tapes.

**Consequences.**
- CompactFlat as a separately allocated tape is not an adoption candidate for the pool, and
  there is no adoption registration.
- A distinct rescue would have to remove the tape's DRAM cost, for example by placing the
  flat tape in memory the block already owns, as OSF does. That rescue is OSF's port (held:
  `decoder-composition--osf-production-port`), not a rerun here.
- The `compact-flat` feature stays non-default research code.
