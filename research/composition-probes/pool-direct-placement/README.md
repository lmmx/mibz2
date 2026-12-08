# Pool direct placement: each finished block written straight into its place in the output

Investigation `decoder-composition--pool-direct-placement` (decoder-composition lead 0, P2; run
20261208T102536Z-413d44). Built and registered 8 December 2026, **before any i9 timing**. A
research probe behind the `pooled-division` feature: no production path, default, adoption or
release gate changes. **Registered, not queued, and claiming no speedup.** The licence was a window
receipt saying waiting moves traffic (owner, lead 0, 09:37Z-09:52Z). That receipt (#2829, landed
while this was built) reads UNSEPARATED, which licenses neither P2 nor P3; lead 0's steering now
names discriminating test B (delivery delay at fixed concurrency, measured in bytes) as the
comparison that would. This recipe stays unqueued until a separating result says waiting moves
traffic.

## Question

In the whole-block pool (`src/pooled.rs`) a worker decodes each block into a buffer of its own,
and the finished buffer waits, held, until the in-order chain reaches it (pooltrace: 10.5 blocks
held on average, 0.61 ms median wait). P2 asks for a probe in which a worker writes its finished
block straight into its place in the output, with no hold for in-order delivery, earning the final
output offsets **without a second decode** and still satisfying the **lending contract** (the
consumer borrows the bytes in place, one live slice at a time). Exact, CI-green, VM-smoked.

## Closest prior attempts, and what is different

- **C31, run-fed direct placement** (`docs/journal/2026-11-09-run-fed-direct-result.md`): a
  different operation (placing rows inside one block's inverse BWT, replacing a sort), lost to
  scattered writes. Here placement is of whole finished blocks, sequential within each block.
- **Lead 6b, choosing the output origin after RLE1** (`frontier/claims/decoder-composition.toml`,
  research PR #2683, i9 03:37Z 7 December): placement inside a block's RLE1 finish;
  NO-PLACEMENT-HEADROOM (186.8 MB of L2-hot memmove that neither wall nor IMC resolved). It also
  proved that through `Read` with one 256 KiB caller slice most bytes must be delivered in later
  calls, so lending (`fill_buf`) or a bulk `decode_into` are the routes. This probe uses lending.
- **#2823, pool-output-writeback-bounds §5** (merged this morning): a counterexample. Placement
  into one destination that holds the whole output dirties 13.1 million distinct lines and must
  write back at least 0.82 GB per decode, so in the lending cell it cannot remove traffic. Its
  premise is the whole-output destination. **The difference here:** the placement target is a
  bounded **ring** (32 MiB by default), whose lines are re-dirtied after `ring` bytes as recycled
  buffers are; the whole-output destination is kept as a second arm (`mibz2-placed-w-bulk`, a 1
  GiB ring) so the counterexample's prediction is tested, not assumed.
- **#2825, pooltrace-wait-attribution**: any never-hold delivery recovers at most about 10 of the
  16 ms through decode speed. This probe cannot exceed that bound and does not claim to.
- **pool-worker-live-set** (#2824): in a cache model, held finished blocks dominate the pool's
  modelled traffic (0.20 GB at hold 0 to 2.83 GB at 18). Its frozen prediction was tested by the window run (#2829).

## Construction (`src/placed.rs`)

The pool's finder, admission window (four a worker), workers and exact chain, unchanged in kind:

1. A worker reads a candidate's Huffman symbols and inverts the block into **its own reused
   buffer** (`decode_inverted` in `src/lib.rs`: `decode_owned`'s steps up to the inverse BWT; the
   research oracles are never consulted). A column-route block's bytes are swapped (not copied)
   out of the scratch into the worker's buffer.
2. It **plans** the RLE1 (`rle::plan`: the runs found by the shipped `find_runs`), which gives the
   block's decoded length without writing a byte, and publishes the length.
3. **Offsets without a second decode:** a candidate's offset is the sum of the lengths of every
   earlier candidate that published one; a frontier advances over candidates as each publishes or
   fails. Offsets are speculative and checked: a false candidate (a magic inside a payload) that
   got as far as publishing, or a CRC failure after placement, makes a later block's offset
   disagree with the bytes the chain has delivered, and the chain then falls back.
4. Once its offset is known and the ring has room, the worker undoes the RLE1 **straight from its
   buffer into the block's final place** in the output ring (`rle::Expand`), 64 KiB page by page,
   taking the CRC as it writes. If the offset is not yet known, the block stays **pending**: the
   worker goes on to its next candidate and places it as soon as the offset arrives (at most
   `defer` pending a worker, then it waits). No finished output buffer exists.
5. The calling thread follows the chain (stream headers, block magics, end-of-stream CRC), checks
   each block's level and offset against the bytes delivered, **lends** the placed bytes to the
   sink in place (pieces of at most a page, one borrowed at a time), then frees them for reuse.

The ring is 64 KiB pages each behind its own lock (no unsafe code: `#![forbid(unsafe_code)]`, so
B5 does not apply). A worker never overwrites bytes the consumer has not finished with. Anything
the chain does not accept as it stands (a gap, a level mismatch, an offset mismatch, a CRC failure,
a block longer than the ring, an error, trailing bytes) hands the whole input to
`decode_parallel`, as `pooled.rs` does: every error, and every byte on an accepted input, is
production's.

Memory charged: the ring (32 MiB, first-touched lazily) and `defer + 1` inverted-block buffers a
worker (about 0.9 MB each at level 9), against the pool's window of output buffers.

## Exactness (VM, Rust 1.99.1)

- Library tests (`cargo test --features pooled-division --lib placed::`, debug and release): the
  expander against `unrle` at every piece size; every deferral (0, 1, 2) at 1, 2 and 4 workers and
  three ring sizes, one smaller than the output (pages reused), with no fallback; RLE1 at its
  longest and two concatenated streams; a block longer than the ring (fallback, exact); false
  candidates every 97th bit, and a truncated stream, against `decode_parallel`'s result or error;
  60 random single-bit corruptions, result or error identical to `decode_parallel`.
- `examples/pooled_placed check`: Wikidata (431 blocks), random, records and a truncated Wikidata
  prefix at 2, 3, 4 and 10 threads and three rings (whole output, 32 MiB, 4 MiB): 48/48 identical
  bytes or errors (`smoke/pooled_placed-check.txt`).
- `ab` (`smoke/ab-3t-summary.md`): `same bytes: yes` on every arm and registered corpus. The
  placed arms refuse a run that fell back, so a timed run is always the placement.
- `cargo clippy --all-targets --all-features -D warnings` and `cargo fmt --check` pass.

## VM smoke (4 vCPU Xeon @ 2.30 GHz, 3 workers; a smoke, never evidence of time)

`examples/pooled_placed time 3 N x4 RING:DEFER...` on Wikidata x4 (838.8 MB out; raw in `smoke/`):

| arm | median wall | mean CPU | summed offset wait | note |
|---|--:|--:|--:|---|
| `pool` (holds finished blocks) | 537 ms | 1803 ms | n/a | control |
| placed, 32 MiB ring, defer 0 (wait for each offset) | 856 ms | 1984 ms | 771 ms | workers idle for predecessors' lengths |
| placed, 32 MiB, defer 2 | 624 ms | 1916 ms | 114 ms | |
| placed, 32 MiB, defer 4 | 556 to 606 ms | 1866 to 1931 ms | 22 to 36 ms | the registered arm |
| placed, 8 MiB, defer 4 | 578 ms | 1876 ms | 46 ms | |
| placed, whole-output ring, defer 4 | 729 ms | 2319 ms | 15 ms | first-touch faults on 839 MB (the bulk cell) |

Two things the smoke settled before any i9 time:

- **Earning offsets is cheap only if no worker waits for them.** Waiting for each block's offset
  (defer 0) idled the workers for about 30% of their time, and a first cut that forced column-route
  blocks to be placed before the next block's MTF still idled them about 11%; swapping those bytes into the
  worker's own buffer and allowing four pending blocks reduced the summed wait to 1-2% of worker
  time. The pending block is the remaining hold: the block's inverted bytes in the worker's own
  reused buffer, not a finished output buffer.
- **The whole-output destination costs what #2823 said it would**, at least in CPU: about 500 ms
  more process CPU per x4 decode on the VM, consistent with first-touch faults on 839 MB of
  distinct lines. The ring arm does not pay it.

Peak RSS (ab, Wikidata, 3 threads): pool 36 MB, placed 70 MB, bulk 238 MB.

## Frozen contract (registered, not queued)

Recipe `bench/cooperative/bench-pool-direct-placement-i9.json` (schema 2, cooperative,
`comparative-development`, investigation `decoder-composition--pool-direct-placement`; validated
by `experiment_lifecycle.validate_registration` and `coop_measure.validate_measure`). Candidate pin
d6cb44c6783f0d4636faf129fcd8bba11aabc50a; dispatch only at a pin where
`git diff --quiet <candidate> <pin> -- src Cargo.toml Cargo.lock examples/ab.rs` holds.

- i9-10900K, the queue's baseline environment, `cargo build --release --example ab --features
  pooled-division`; `ab run --settle 2 --spread --prespin-ms 100 --sysfs-state`, fresh child
  process per run, 60 s settle per batch, regime equality as `bench-pooled-division-i9`.
- Arms: `mibz2-pooled-w` (control: the pool, nine workers, holding finished blocks),
  `mibz2-placed-w` (32 MiB ring, defer 4), `mibz2-placed-w-bulk` (1 GiB ring, defer 4). Threads 9:
  nine workers beside the calling thread, the pool's cell. Every stage real (real scanning,
  construction and codes); the consumer copies every lent byte through ab's 4 MiB buffer into its
  hash, identically in all three arms.
- Files: Wikidata (`corpora/wikidata.bz2`, primary) and four guards (text, runs, random, records),
  each pinned by SHA-256.
- 2 batches × 6 rounds, 1 warmup; `batch_seconds` 600, `budget_seconds` 1,200; investigation
  budget 2,400 s. One attempt.

This cell is the real pool's (as `bench-pooled-division-i9`), not lead 0's oracle cell; its
milliseconds are reported as such and are not subtracted from the 16 ms gap directly. `ab` sees no
memory-controller bytes: DRAM traffic stays the window harness's question.

## Frozen decision rule

**VOID** if any arm's bytes differ from the reference on any corpus, any child errs (including a
placed run that fell back), a regime field differs, or fewer than 12 paired rounds complete.

Primary (Wikidata, paired by global round, `bench/coop_decoder.py geo_ci`, 95%):

- **PLACEMENT-FASTER** if `mibz2-placed-w / mibz2-pooled-w` wall lies wholly below 1;
- **PLACEMENT-SLOWER** if wholly above 1;
- **PLACEMENT-UNRESOLVED** otherwise.

Reported beside the class, never changing it: the median wall difference in ms; CPU ratio; peak
RSS of each arm; `mibz2-placed-w-bulk / mibz2-placed-w` (**BULK-COSTS** if wholly above 1, the
counterexample's prediction); each guard's placed/pool wall ratio with interval (**GUARD-SLOWER**
for any guard wholly above 1.10). No result here licenses adoption; a FASTER result licenses the
next step only: placed arms in the window harness's faithful lending cell with memory-controller
bytes, as a new registration.

## Running it

Not queued (the window receipt was UNSEPARATED). When a separating result licenses it: `frontier.py claim` (or the live investigation lease) requests the
cooperative recipe at a ready pin satisfying the dispatch condition. Local smoke:
`cargo build --release --features pooled-division --example pooled_placed --example ab`, then
`target/release/examples/pooled_placed check FILE...` and
`target/release/examples/ab run OUT.jsonl --arms mibz2-pooled-w,mibz2-placed-w,mibz2-placed-w-bulk --threads 3 --rounds 4 FILES...`.
