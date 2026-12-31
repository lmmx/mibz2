claim: competitor-scaling-i9-queue
by: claude-code
outcome: partial
evidence: https://github.com/lmmx/mibz2/pull/4203#pullrequestreview-6574749926

# The i9 competitor recipe's review: fixes before it runs

Review 6574749926 of #4203, at dce52529, asked for these before anything is timed.

- `examples/ab.rs` (`piped`) stops the 10 ms thread sampler before it reads a separate program's
  `wall`, so lbzip2, indexed_bzip2 and bz2ng read up to 10 ms slow when streaming, always in mibz2's
  favour. `api_s` is not affected. The short files now stream with `AB_SAMPLE_MS=0`. Wikidata keeps
  the sampler, to match the lbzip2 cells it reuses: at most about 2% of lbzip2's time there.
- CI's comparison carries the same error, and says so. Correcting the harness's clock changes a
  figure's meaning (a major `BENCH`), so it is left as its own change.
- A failed run is bundled. `readback` takes only the registered run on the i9.
- No `BENCH` change: no recorded figure changes.

**Next:** the six queue rows for 0.5.42 are here (second review 6574880921 of #4214). `stream-wikidata` is signalled only at a commit that carries 0.5.42's `bench-release-scaling` record (#4212), so that its lbzip2 cells are reused.

incidents: none
