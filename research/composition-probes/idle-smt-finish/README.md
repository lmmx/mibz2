# The multicore swarm of 26 December, consolidated

Six research branches ended with some twenty candidates. This directory keeps the ones that are new, viable and not
already stopped, and registers them as two i9 runs. **Nothing here has been timed on the i9, and nothing is queued.**

- [PREDICTIONS.md](PREDICTIONS.md): both runs, their forecasts and rules, written before either was measured.
- [EVICTION-AUDIT.md](EVICTION-AUDIT.md): why the cache-eviction candidate stays stopped, read against #4104's
  memory figures by a rule committed before they existed.
- [SMT-RECONCILIATION.md](SMT-RECONCILIATION.md): five later branches on the idle second CPUs, read against the pool here.

## What was kept, joined or left out

| candidate | branch | what became of it |
|---|---|---|
| `M1AB_O16`: one thread scope, sixteen Open places, short blocks exempt | `decode-parallel-scaling-heterogeneity` | **registered**, as `life` |
| `S1a`, `S2`: sticky buffers, one scope | `direct-multicore-scaling` | the same lifecycle in the same file; `life` stands for them |
| `C1`: direct handoff | `ten-worker-l3-residency` | the same; its own estimate was minor |
| `c2`: scheduling only | `decode-parallel-multicore-scaling` | the same |
| 16 KiB emit tile | `decode-parallel-mc-scaling-20261226`, and `c3` of `decode-parallel-multicore-scaling` | **registered** once, as `t16`; one size only. In simulation 8 KiB saves 8.8 M first-level misses on x4 against 6.5 M, for 18 M added instructions against 6.5 M |
| finishers on the idle second CPUs | `direct-plan-finish-split` | **registered** apart, as a question at twenty threads |
| `C2`, `F1`: `clflushopt` over finished output | `ten-worker-l3-residency`, `direct-multicore-scaling` | the mechanism #3936 stopped. **The STOP stands** |
| patches 02 and 03: early placement | `decode-parallel-mc-scaling-20261226` | **on hold, not reopened**: a block whose CRC is wrong can pass unseen |
| `c1`: early-length direct emission | `decode-parallel-multicore-scaling` | left out with them; `local-finish-schedule` found nothing in it |
| `S1b`: buffers owned by a worker | `direct-multicore-scaling` | left out: doubles the buffers `text` keeps |
| `C3`: two-tier output queue | `ten-worker-l3-residency` | deferred by its own branch |
| `wave(K)`, `two_phase`, `role_split` at ten threads; the cold output bucket | `direct-plan-finish-split`; `decode-parallel-scaling-heterogeneity` | stopped by their branches; the STOPs stand |

Four branches change the same few functions of `placed/contiguous.rs`. Testing them apart would measure one idea four times
and could not say how they add, so there is one lifecycle arm.

## What the candidates needed before they could be tested

**The lifecycle.** The swarm's patch was a probe beside the shipped entry point. `life.patch` puts the change where
`decode_parallel` runs. Two faults, found by reading, went with the rewrite: a panic in a scanning thread would have left the
caller waiting for ever, and an output that outgrew its estimate was thrown away and decoded again. All 353 library tests pass, with two new ones for long runs of short streams and for threads left without a block.

**The idle second CPUs.** `candidate_smt.rs` had been compiled and never run. **It hangs**: a finisher asleep when the last
block is assigned is never woken. On Wikidata with four planners and ten finishers it stopped within 40 calls in each of
three tries; `text` did not show it. `smt.patch` wakes both roles at the end and has a test with many more finishers than
blocks. It keeps the shipped budget, growth and checks, and never has more than 40 buffers in use.

Both patches are safe Rust and, with the tile, give the registered bytes on Wikidata x1 and x4, `text`, `random`, `records`, `runs`,
`pattern` and `onebyte`.

## What this machine could not show

The container has four CPUs and reports no siblings, so no time from it is evidence, and the placement of the pinned arms was
tested on pretended pairs. Two facts from it are about the instrument and not about speed: the pinned threads
report the CPUs they were given, and finishers did 77 to 88% of the finishing on Wikidata x4.

`decode_parallel` takes the route these patches change only on eight cores or more, so on this machine it never does. The
ten-worker arms were therefore also checked through the direct route's own entry, `direct_lifecycle --direct`, and the
validation does that on every machine. The split pool is always on that route.

## Before `life` could ship

Two things the review found that do not matter to the run. The patch reserves 24 times the input before it has scanned,
where master reserves its estimate; only touched pages cost memory, but under an address-space limit too little could be
left for the decoders. And the comment on `attempt_with` describes the old order. Both belong in a production change.

## Running them

    just submit bench-direct-lifecycle-i9
    just submit bench-idle-smt-finish-i9   # not approved: the owner chose the ten-worker test only, 27 December

One attempt each, only after an independent review of the exact head and Louis's go-ahead.
`validate-bench-…` builds every arm and tests the runner and the scorer, without reading a time.
