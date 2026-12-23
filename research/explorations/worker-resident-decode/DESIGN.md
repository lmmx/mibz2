# Worker-resident decode: design note (frozen before code)

*Claim `worker-resident-decode` (owner amendment, 18 December 2026). Committed on
`prototype/worker-resident-decode` before any prototype code; the projection below is frozen
with it. Inputs not redone: reused-worker-arena (#3681), consume-in-worker-cache (#3683 branch),
fill-free-construction (KILL, #3678).*

## Mechanism

One change to the real parallel path, `StreamDecoder` (the scanner thread, `worker`s, the
ordered window), behind cargo feature **`worker-resident`** (default off: the default build and
every shipped API are byte-for-byte unchanged).

1. **Workers drain the window themselves.** In resident mode there is no reader thread. A worker
   that has published block `p` then tries to become the *drainer*: under the state lock, if no
   one is draining and block `taken` is ready, it takes it, unlocks, runs the consumer on it,
   relocks, advances `taken`, and repeats while the next block is ready. One drainer at a time
   (a flag under the lock), so the consumer sees blocks **in file order, one at a time, never
   past a failed block**. Whoever drains a block it decoded itself consumes it while its bytes
   are in its own cache; otherwise the drainer reads another core's block (from L3). The share
   drained by the owner is counted and reported.
2. **Per-worker reused arenas (part a).** Each worker owns `W` output buffers (default 2). A
   block's output goes into one of its owner's; after consumption the drainer returns it to the
   owner's stash. A worker with all `W` outstanding drains if it can, else waits for a return.
   No arena is ever freed while the decoder lives, so after warm-up no output lands in fresh
   memory: no faults, no zeroing, no reads for ownership of new pages. Buffers keep their length,
   as production's pool does, so construction's fill does not reappear (fill-free-construction
   found production's fills already absent on reused buffers; **part b is not rebuilt**: its
   KILL stands, and this design adds no fill for it to remove; this is checked by Ir).
3. **Consumer API (part c).** `mibz2::resident::decode(data, threads, consumer) ->
   Result<(C, Stats), Error>`, where `C: resident::Consumer` (`fn block(&mut self, index: u64,
   bytes: &[u8])`, plus `Send + 'static`). Ordered-output mode: `resident::decode_to_vec(data,
   threads)` (a consumer that appends; the destination then exists again, by the caller's
   choice). Errors are exactly `decode_parallel`'s: the first failing block's (or the
   scanner's) error, in order.
4. **Order against residence.** A worker that finishes early publishes and moves on (its block
   waits in its arena, at most `W` a worker); it does not wait for its predecessors unless all
   its arenas are out. Waiting workers drain. Cost charged: blocks drained by a non-owner (L3
   reads of up to 0.9 MB), and worker time spent waiting for an arena (counted).
5. **Deadlock freedom.** The worker holding block `taken`'s job cannot be waiting for an arena:
   its outstanding arenas hold places below its job, all `< taken` once `taken` is its job's
   place, so already drained and returned. Every waiter re-checks after each `taken` advance.

Consumers (from consume-in-worker-cache's `harness/src/consumers.rs`, exact, seam-tested): a
hash (CRC-32C, GF(2) lane combine), a newline index (per-block counts with base offsets) and a
JSON tokeniser (entry-string state carried across seams). Each carries its state across block
boundaries in file order, which the drainer guarantees.

## Budgets

- **Instructions:** the decode itself is unchanged (10.1-10.6M instructions a Wikidata block in
  the worker, about 11.4 a byte; the VM driver measured 15.6 a byte with a second serial scan).
  Resident mode removes the reader's hand-over and the destination copy (0.24 Ir a byte, #3683)
  and adds the consumer's own (hash 0.85, newline 0.24, tokeniser 12.4 a byte, #3683).
- **Memory per worker:** scratch as today (about 1.75 MiB incl. one `out`, #3661) plus `W - 1`
  further arenas of up to 1.3 MiB (the traced `out` spans 1.24-1.30 MiB of pages). At `W = 2`
  and 10 workers about 30 MiB resident, bounded and reused; no 839 MB destination for consumer
  callers.

## Frozen projection (research/projectors at `6b3c7b4f`, this commit's parent)

Ten Wikidata blocks (81-99, odd) traced whole-worker with Lackey at master `6b3c7b4f`
(`recorder/kernel_trace.sh`, `OpenCells`; one-block streams by `projection/extract.rs`). Each
of `N` cores decodes three blocks in one address space (`xform cat`); `arena`: every block's
`out` at one address, as recorded; `fresh`: each block's `out` pages moved to new addresses
([projection/project.py](projection/project.py)). i9 model, stream prefetch
([projection/cache.txt](projection/cache.txt)):

| workers | DRAM fills, all cores (arena / fresh) | write-backs (arena / fresh) | fresh minus arena, bytes per output byte |
|--:|--:|--:|--:|
| 1 | 43,164 / 83,979 | 0 / 0 | 0.97 |
| 4 | 44,920 / 269,701 | 0 / 10,040 | 1.39 |
| 7 | 45,561 / 453,589 | 0 / 129,499 | 1.82 |
| 10 | 45,952 / 637,714 | 0 / 309,915 | 2.14 |

The arena's fills are almost all the first block's compulsory misses: its steady state is about
0 DRAM bytes per output byte up to 10 workers in the model (#3661's 0.07 at 7). Fresh output's
traffic grows with workers (0.97 to 2.14 B/B; #3661 projected 1.86 and 3.36 at 7 and 10). The
latency projector's memory time for core 0's three blocks is 1,290 µs (arena) against 1,760 µs
(fresh), +36%; against about 2,100 µs of instruction issue at 3 IPC that is a decode-time ratio
arena/fresh between 1.00 (full overlap) and 0.88 (none), per worker, before the kernel's fault
and zeroing work, which no log contains.

**Prediction frozen here** (VM, Wikidata ×4; i9 at 7 and 10 on the model above):
- resident `arena` mode against the same mode writing each block to fresh kept memory: decode
  wall 0.60-0.85 at 1-4 workers on the VM (the driver's 0.58-0.79, #3681);
- resident decode with a consumer against `decode_parallel` then the same consumer: 0.65-0.80
  for the hash and newline index, 0.70-0.85 for the tokeniser at 4 workers on the VM (#3683's
  hook measured 0.67-0.79 with the shipped pool's buffers);
- page faults per repeat call: under 2,000 resident (scratch and arenas once per decoder), about
  205,000 for `decode_parallel` on Wikidata ×4;
- the owner drains its own block for at least half of the blocks at 4 workers;
- on the i9: resident/decode-then-consume at 10 workers at most 0.85 for every consumer, and
  DRAM bytes per output byte at most 0.5 resident against at least 1.5 for decode-then-consume.

What the projectors cannot see, and how each is checked: the kernel's fault and zero work
(measured: system time and faults); emission order (the consumer's order is checked against a
sequential reference on every run); waiting (counted: arena waits and non-owner drains);
register pressure (unchanged kernel); exactness of the deliverable (consumer outputs and the
ordered-output mode against libbzip2, and the malformed suite against `decode_parallel`).

## Ablations

`W` = 1, 2, 4 arenas a worker; arena off (the shared pool's LIFO buffers, as shipped) with the
same in-worker drain; drain off (consumer on the calling thread after `read_block`, #3683's lent
control); and `fresh-keep` (each block to fresh kept memory) for the cost of fresh output.
