# The Huffman decode loop sits on its own floor; the price is at run boundaries

*19 December 2026. Critical-path screen of `Huff::decode_run` (`src/huff.rs` at `a3dff72abe`),
following the method of [the elimination-chain screen](2026-12-19-elimination-chain.md). Harness,
verbatim copy, nine variants, raw `llvm-mca`, Callgrind-derived audits and timing outputs are on
branch `research/hot-loop-chain-huffman-harness` (`2c2f5bb8cd`, `research/explorations/hot-loop-chain-huffman/`; `results/` paths
below are there). Measured on a 4-vCPU Intel Xeon VM (family 6
model 207, an Emerald Rapids part with Raptor Cove cores, 48 KiB L1d per core, about 3.0 GHz
effective by an `imul` latency chain), `rustc 1.99.1`, `llvm-mca 18.1.3` (`-mcpu=skylake`),
Valgrind 3.22. No hardware counters on this VM.*

*Later, 24 December 2026: the 43–59 ns a run below is a regression coefficient, and it does not
hold up. Measured directly, a boundary costs about 30 ns, 14–19% of Wikidata Huffman time. Budget
against [the reconciled ceilings](2026-12-24-huffman-ceilings-reconciled.md) instead.*

The elimination-chain screen found a loop whose time was set by stack spills, partial
store-to-load forwarding and loop state reloaded every step; fixing those cut its step time by
about 30%. The same audit applied to the Huffman decoding loop finds none of those hazards on its
critical path. The loop is bound by the canonical-Huffman chain itself, the dependency from the
bit buffer through the table lookup to the shift that consumes the code, and it already runs at
that chain's floor. Six variants that remove what off-chain stack traffic there is, and three that
restructure the loop around its real overhead, are all exact and none is faster. **Zero keepers.**

The screen does price something not previously isolated: on Wikidata each coalesced selector run
(one `decode_run` call, 132 symbols on average) costs about 43–59 ns beyond its symbols, 22–30%
of the Huffman time. That cost can be moved but, in three tries, not removed.

## 1. Inputs and exactness

A throwaway patch (`capture.patch`) records every `decode_runs` call of a single-threaded
`mibz2::decode`: the block's coalesced runs, its used `Huff` tables bit for bit, the reader state
and the input bytes read. Wikidata x4 (`corpora/wikidata.bz2`, SHA-256 `82f65ace…`) gives all 431
blocks (24,978,868 symbols; every block is Huffman-decoded, so this is a superset of the 233 Open
blocks the claim names), and `ab gen`'s `text.bz2` (SHA-256 `2329ab0e…`, the text x4 corpus) gives
52 blocks (18,443,704 symbols).

Arm A is `src/huff.rs` and `src/bits.rs` copied verbatim (fields made `pub(crate)`, nothing else
changed), driven by a verbatim `decode_runs_inner` under the same BMI2 `target_feature` wrapper as
`src/block.rs`, into the production `SymBuf` sink. A reproduces the capture's end reader state on
every block of both corpora. Every other arm matches A's symbols, symbol-`256` positions, result
and end reader state on every block before it is timed (for V7–V9, whose refill schedule differs,
the reader is compared by bit position and live bits).

## 2. The critical path

Callgrind with `--dump-instr` gives each instruction's execution count. On Wikidata, 93.2% of the
12.0M root lookups a pass (2.08 symbols each) are in the pipelined four-lookup batch, which holds
84.1% of the kernel's instructions; the remaining 6.8% are run tails, the single-symbol batch and
slow entries (`results/path-shares-wikidata.txt`).

`llvm-mca -mcpu=skylake -iterations=100 -bottleneck-analysis` on the batch's straight-line path
(72 instructions, 74 uOps): `Block RThroughput 12.3`, but 32.6 cycles an iteration, with
**95.65% of backend pressure from register dependencies** and 0% from memory with `-noalias=true`
(18% with `-noalias=false`). The critical sequence is the loop-carried bit buffer:

| link | instruction | cycles |
|---|---|--:|
| copy for the destructive shift | `mov rax, r14` | 0–1 (eliminated on these cores) |
| table index | `shr rax, 54` | 1 |
| root table lookup | `mov edx, [r11 + 4*rax]` | 5 |
| consume the entry's bits | `shlx r14, r14, rdx` | 1 |
| refill (once a batch) | `or rax, rbp` | 1 |

That is 7 cycles a lookup and 29 a batch of four, against llvm-mca's 32.6 (it charges the
`mov`). At 3.0 GHz the batch accounts for about 27 ms of the 50 ms Wikidata pass.

**Audit.** (a) No cold path forces a spill onto the chain: the slow paths are inlined but their
stack traffic is in the cold blocks. Off the chain, the batch writes the batch pointer to
`[rsp+0x70]` and reads it back each iteration, and reloads `stop_ck` from `[rsp+0x90]`, three
stack references a batch (`results/dynamic-audit-wikidata.tsv`). (b) No partial store-to-load
forwarding: the loop stores 32-bit symbol words to the chunk and never loads them. (c) The
reloaded loop state (`stop_ck`, the batch pointer) feeds only the loop branch and store
addresses, never the bit buffer. The function holding the inlined kernel has 2,784 instructions,
a 200-byte frame, 888 `rsp` references and 60 calls statically (`results/static-audit-*.tsv`),
almost all on cold paths.

## 3. Dead-ends check

- Rows 18 and 69 (multi-symbol and wider root tables): fewer lookups through bigger entries fail
  the gate or overflow L1d. Not retried; every variant keeps the shipped `B=10 K<=3` table.
- Row 6 (`uiCA port`): a throughput model misreads this loop. Here llvm-mca is used only to name
  the chain; the decision is timed.
- The `scanner-a3-post1034-dissection` row (`C6_k3hi_pipe4`): stealing a 15th general register
  in the 14-register loop spills `data_len` and `r.buf`. V2 risks exactly that; it is measured,
  not assumed.
- Rows 49, 82, 107, 109, 110 (speculative, two-cursor, two-lane and lane-parallel scans): they
  attack the serial chain with more streams. Not retried; no variant here adds a stream.
- Row 143 (`run-streak-swar-parse`): a streak parser removes at most 3.27% of Huffman steps. Not
  retried.

What is new is the run boundary: none of these rows measures the per-run cost or tries to remove
the per-run tail and loop exits.

## 4. Variants and measurements

Nine variants, frozen rule in `results/CONTRACT.md` before timing (V7–V9 by an addendum before
theirs): KEEP only if the paired median against A is at most 0.970 on Wikidata and at most 1.000
on text in **both** builds, with no more stack references in the batch than A. Fifteen
interleaved, rotated rounds after a warm-up; a round runs every arm once over every block.

- **V1** — the batch's slow step as one by-value `#[cold]` call (SYM256 included).
- **V2** — the LUT index by `shrx` with a hoisted opaque count, removing the `mov` from the chain.
- **V3** — the batch refill's bounds test as one compare against a hoisted limit.
- **V4** — V1 + V2 + V3.
- **V5** — V4 + the run's tail in one loop (one exit instead of two).
- **V6** — A + the one-loop tail only.
- **V7** — one batch pipeline across all of a block's runs: each step checks its entry fits the
  run (`c <= left`); a run's end, a straddling entry or a slow entry calls a by-value cold step.
- **V8** — V7 with the run boundary inline (next table and a fresh lookup, or the straddling
  entry's first symbols by `sym_len`), only slow entries calling out.
- **V9** — V8 with the boundary test per batch: A's unchecked batch while at least 12 symbols
  remain in the run, V8's checked batch only near its end.

| Arm | Wikidata default | Wikidata JCC-32B | text default | text JCC-32B | Ir/sym | `rsp` refs/sym | batch `rsp` refs | Verdict |
|---|--:|--:|--:|--:|--:|--:|--:|---|
| A | 1.0000 (49.9 ms) | 1.0000 (50.5 ms) | 1.0000 (37.5 ms) | 1.0000 (36.3 ms) | 10.61 | 0.66 | 3 | baseline |
| V1 | 0.9859 | 0.9976 | 0.9991 | 0.9889 | 10.58 | 0.88 | 5 | KILL |
| V2 | 0.9966 | 0.9876 | 1.0049 | 0.9948 | 11.65 | 1.38 | 9 | KILL |
| V3 | 0.9979 | 0.9917 | 0.9971 | 0.9815 | 11.54 | 0.77 | 4 | KILL |
| V4 | 1.0042 | 0.9871 | 0.9919 | 0.9835 | 11.51 | 0.91 | 5 | KILL |
| V5 | 0.9923 | 0.9895 | 0.9945 | 0.9980 | 11.49 | 0.77 | 4 | KILL |
| V6 | 1.0061 | 0.9868 | 1.0060 | 0.9962 | 10.23 | 0.45 | 1 | KILL |
| V7 | 1.0666 | 1.0753 | 1.0906 | 1.0866 | 15.56 | 1.81 | 9 | KILL |
| V8 | 1.0152 | 1.0419 | 1.0113 | 1.0294 | 13.12 | 1.33 | 8 | KILL |
| V9 | 1.0098 | 1.0330 | 1.0372 | 1.0377 | 12.49 | 2.10 | n/a | KILL |

Per-round arm/A ranges are about ±3–9% (`results/screen-*.txt`); no median moves outside ±1.5%
for V1–V6. V9's hottest instructions split between its two batch kinds, so its batch row is not
extracted.

### Why

- **V1–V6 move nothing because nothing they touch is on the chain.** V6 cuts the batch's stack
  references from 3 to 1 and the kernel's from 0.66 to 0.45 a symbol, and its time is A's. V2
  removes the `mov` from the modelled chain (llvm-mca 32.6 → 29.7 cycles with V4), but these
  cores eliminate the `mov` already, and the opaque shift count costs a register: V2's batch
  rereads it from the stack and its `rsp` references double. The register file is full; every
  hazard fix that adds a live value spills another.
- **The run boundary is the real overhead.** A least-squares fit of per-block minimum times
  (`results/cost-model-wikidata.txt`, R² 0.995) gives A **1.05–1.15 ns a symbol plus 43–59 ns a
  run** across two fits, 22–30% of Wikidata Huffman time; text cannot be fitted because its runs
  are almost all one group long (runs track symbols). Each run enters `decode_run`, stops its
  batches 12 symbols early, finishes in two scalar tail loops and leaves three loops whose trip
  counts are data-dependent.
- **V7–V9 move the price but do not remove it.** V7 and V8 cut the per-run cost to 33–34 ns but
  raise the per-symbol cost to 1.34–1.39 ns: the per-step `c <= left` test and three more live
  values (current table, run index, symbols left) spill the table pointer and batch pointer onto
  the stack every batch. V9 confines the test to the last batches of a run and still loses: one
  branch per run must mispredict somewhere, since a run's end is data, and the split batch costs
  its own stack traffic.

## 5. Whole-decode estimate

No keeper, so no port. For scale: Huffman is about 12% of i9 single-thread decode time (17
December profile), so even the whole per-run price is about 3% of a single-thread Wikidata decode,
and the best any arm here could reach on its own share is a fraction of that.

## 6. What this leaves

The Huffman batch is at the floor of a single-stream table decoder on this table: 7 cycles a
lookup, 2.08 symbols a lookup. Off-chain cleanups are worth nothing here, and more state in the
loop costs more than it saves. Two observations are new and may be useful elsewhere:

- The per-run cost is measurable from per-block timings with no counters, and on Wikidata it is a
  quarter of the Huffman time. Any scanner redesign (a second stream, a different coalescing, a
  run-aware table switch done outside the register-bound loop) should be priced against it.
- llvm-mca's Skylake model charges register-to-register `mov`s that the hardware eliminates, so
  its modelled 9% gain for V4 does not appear on silicon; time decides.
