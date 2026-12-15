# u8-handover-production: registration

*Investigation `decoder-composition--u8-handover-production`, 15 December 2026, under the owner's
overnight delivery direction (#3389, preference 4). Frozen before any timed data on this
candidate. Draws on `u8-syms-handover-build` (its frozen stop test is not changed here).*

## Question

Does the preserved internal `u8` + sparse `pos256` symbol handover (`SymBuf`), re-ported onto
master after 0.5.27 and extended to the in-memory pool's workers (`src/pooled.rs`,
`src/pooled_inc.rs`), deliver a production improvement that the workload-weighted policy
(PERFORMANCE-POLICY §2, Wikidata principal) accepts?

## Candidate and baseline

- Baseline: `origin/master` `9609e3ae515950a32c6111cd8409b203f42dcb3d` (0.5.27 plus records).
- Candidate: branch `frontier/u8-handover-production`, first commit `789d06dc` and descendants:
  `build/u8-syms-handover-v2` `facd5b80` applied cleanly to the baseline, plus the pool workers
  and the `pooled-division` live-set probe moved to `read_item_compact_with_scratch`.
- Public `block::Symbols`, `block::read_item`, `block::read_item_with_scratch` and
  `stream::Scanner::next` are unchanged. `src/placed.rs` (research) and `src/python.rs` keep the
  public `u16` path.

## What prior evidence predicts (read before spending)

`decoder-composition--u8-handover-current` (`c5d26f73`, VM, callgrind): the worker half removes no
executed work; the scanner's flush widening is the only removal, −0.44% of Wikidata instructions
at one thread (−5.8% on `random`); 4T peak RSS −2..−4.5% on Wikidata. The 2 December VM screen
of `facd5b80` found no paid wall gain. Neither measured the 0.5.27 in-memory pool, where each
worker reads its own blocks' symbols and so carries the widening and a 1.8 MB `u16` buffer per
worker.

## Contracts kept distinct

Streaming (`BzReader::parallel`, `mibz2` arm), in-memory (`BzReader::parallel_in_memory`,
`mibz2-inmem` / `mibz2-inmem-lent`) and whole-output are separate contracts; a result on one is
not claimed for another.

## Exploratory stage (this VM; never production evidence)

1. Exactness: `cargo test --release`, the CI feature-gate suites, clippy `-D warnings` (all and no
   default features), byte parity with libbzip2 on the pinned corpora through both contracts.
2. Callgrind `Ir`, one decode at one thread, `ab child ARM 1 corpora/wikidata.bz2`, arms `mibz2`
   and `mibz2-inmem`, baseline and candidate.
3. Paired `ab run`, alternating, base and candidate builds, Wikidata, 1 and 4 threads, arms
   `mibz2` and `mibz2-inmem`: wall, CPU and peak RSS ratios with 95% intervals.

**Decision rule for spending the i9 (frozen):** queue a physical i9 screen only if stage 2 shows a
Wikidata instruction reduction of at least 1.0% on either contract, or stage 3 shows a Wikidata
wall or peak-RSS interval entirely below 1.000 on either contract. Otherwise record the result as
a scoped STOP for this rescue (production form unchanged from `facd5b80` plus the pool port), keep
the branch as preserved implementation, and do not queue.

**Budget:** two hours of agent time on this VM; no workstation time before the rule above passes.
