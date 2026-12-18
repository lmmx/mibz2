# Frozen prediction (committed before any timing)

Claim `consume-in-worker-cache`; base `2e84279f5e9a5a49127277e3f813238f97199195` (origin/master, 18 Dec 2026); harness and
research hook in this directory. Frozen at this commit; results are compared to it, never the
other way round.

## Contract

- **Arms** (W decoding threads, the shipped plan for W; see `harness/src/main.rs`):
  `dp+seq` / `dp+par` = `decode_parallel` into a fresh whole output, then the consumer on 1 / W
  threads over 1 MiB pieces; `cb` = the consumer on the worker that decoded the block, called
  by a research-only hook (`hook.patch`) before the block is published, results folded in stream
  order on the calling thread as blocks are read; no destination exists. Informational: `dp`
  (decode only), `cb0` (hook, no consumer: decode with no destination), `lent` (consumer on
  the calling thread over each lent block: no destination, not in the worker's cache).
- **Baseline** for the kill rule: the faster of `dp+seq` and `dp+par` (median wall), per
  consumer, corpus, W and build.
- **Decision rule (claim's, frozen):** a consumer survives the VM stage only if `cb` median wall
  / baseline median wall < 0.915 at W = 4 in **both** builds (default; JCC-32B
  `-C llvm-args=-x86-branches-within-32B-boundaries`) on Wikidata x4; a VM regression beyond the
  floor (ratio > 1.085) at W = 1 or 4 kills early. text x4 is the guard: a regression beyond the
  floor there also kills. Ratios inside [0.915, 1.085] are null. The 7-10 worker rule is decided on
  the i9 only if the VM stage passes (R6).
- **Budget:** 15 paired rounds per (corpus, W, consumer, build), arms rotated within a round;
  W in {1, 2, 4}. No reruns to chase a result; a failed run is reported as failed.
- **Exactness (R3):** decoded bytes of both routes, and each consumer's deliverable on every arm
  at W in {1, 2, 4}, equal libbzip2's output under the separate sequential reference consumer;
  malformed-input suite (truncated, bit-flipped, CRC-corrupted): `cb` and `lent` give the same
  error class as `decode_parallel`.

## Prediction (VM: Xeon 2.1 GHz, 4 vCPU, 2 MiB L2/core, 260 MiB L3; Wikidata x4 = 839 MB out)

Wikidata x4 does not fit the L3, so a fresh destination costs a write-back stream plus faults,
and `dp+*` reads the output back from DRAM. Mechanism model: `cb` saves (i) the destination
(caller-thread copy at ~5 GB/s, ~205k minor faults with zeroing unless THP, which is `madvise`
here), (ii) the consumer's DRAM read-back (839 MB at ~10 GB/s one thread). It adds the consumer's
compute to each worker's critical path, which `dp+par` spends after the decode on the same cores.

| consumer | W=1 cb/baseline | W=4 cb/baseline | i9 10W (projected) |
|---|---|---|---|
| hash (CRC-32C, ~0.1 ns/B) | 0.93 | 0.88 | 0.80 |
| newline index | 0.94 | 0.89 | 0.80 |
| JSON tokeniser (~0.4 ns/B) | 0.96 | 0.93 | 0.88 |

Expected VM verdict: hash and newline index pass the 0.915 bar at W=4 narrowly; the tokeniser is
null at W=4 (its compute dominates and is paid on the same cores either way). `cb0` vs `dp`
(destination alone): 0.90 at W=4. `lent` lies between `dp+seq` and `cb` (no destination,
but the consumer serialised on the calling thread).

i9 column: #3661 c1's frozen projector figures (DRAM 3.36 -> 0.89 B per output byte at 10
workers, 1.86 -> 0.07 at 7; page faults, 16% of CPU in the 17 Dec ledger, gone), carried through
at the i9's ~15 GB/s sustained DRAM and the ledger's fault share. Not decided here.

## What the projectors cannot see, and how each is checked

- **Emission order.** Workers finish blocks out of order; newline offsets and tokeniser state need
  every earlier block's length and exit state. Handled by an in-order fold on the calling thread
  (as blocks are read), charged in `cb`'s wall. Seam state: newline index none (base offset);
  CRC-32C combined with a GF(2) shift by the later piece's length; tokeniser both entry-string
  assumptions accumulated at once (each candidate's class flips with the entry state) plus the one
  byte whose escape the entry escape flips. Checked: unit tests over every 1- and 2-cut of
  adversarial strings and random 20 kB inputs at 9 piece sizes; the whole-corpus deliverables.
- **Register pressure / code layout.** The consumer is a separate function called once per block;
  checked only through the two builds.
- **Exactness of a changed deliverable.** Each consumer's output against a sequential scalar
  reference over libbzip2's bytes (`harness check`).
- **Contention on the worker's critical path / oversubscription.** On 4 vCPU the `dp` arms also
  run a caller copy thread and a first-touch helper; the projector does not model them. Measured
  directly (wall, user, sys, minor faults per arm).
- **Instruction count.** Cachegrind Ir per output byte, W=1, Wikidata x1, `cb` vs `dp+seq` (R5).
