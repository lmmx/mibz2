claim: decoder-composition--inmem-high-concurrency-delivery
by: antigravity
outcome: partial
evidence: branch `research/inmem-high-concurrency-delivery`, candidate source SHA `147a2084ada26f1076aa822beb01df2552595cae` on `272decc75e261166d70fc02a908b8c4007b56795` (v0.5.42 `139e39d32`); research/composition-probes/inmem-high-concurrency-delivery/{README.md,LOG.md,findings.tsv,screen.tsv}

# High-concurrency in-memory delivery and cache lifetime: VM D/J screen ready for independent review

**What was asked:** improve high-concurrency in-memory `Read`/lent delivery for full-byte consumers beyond `#4243`/`#4255` LOSS and `#4264` without altering the hash, `#4258`'s low-worker path, or release `0.5.43`; price output lifetime/cache residency, falsify hypotheses, screen D/J across 1–20 workers and guard corpora, and queue no i9 run before independent review.

**What I found:** confirmed the `#4264` cache-eviction hypothesis and built a clean `#![forbid(unsafe_code)]` candidate (`147a2084a`).
- *Consumer cache cliff (`consumer-bench`, 256 MiB beside 3 decoders):* `AbHash` drops 2.19× from 14.3–15.2 GB/s (≤4 MiB) to 6.5–7.2 GB/s (16–131 MiB, 100% on-core stalls); `copy(4 MiB)+AbHash` drops from 8.5–10.5 to 4.9–5.7 GB/s.
- *Deterministic Cachegrind (`LL=16 MiB`, `w=9`, `wrk_dec=100%`):* stock `v0.5.42` suffers 99.95% `AbHash DLmr` on `wd-dist-64b` and 99.99% on `json-x16`; frontier-split 8 MiB L3 admission + fused handover + `joined::Front` cuts `AbHash DLmr` by **−50.9%** (`wd-dist-64b`) and **−72.0%** (`json-x16`, total `LLd` misses **−38.0%**, `DLmw` **−7.8%** vs stock / **−14.3%** vs `joined`-alone) with `w_claim_unfin_ms = 0`.
- *Falsified variants (STOP):* two-phase `take_buf` gating (`m1b`, `w_front_ms` 738 ms), `notify_one` when `next_front_ready` (`m1p`, `delay200` 810 ms), and full-weight `in_flight` throttling during `!front_ready` (`m1c`, `w_claim_unfin_ms` 100–179 ms on `json-x16`).
- *146-cell paired D/J VM screen (`147a2084a` vs `272decc75`, 146/146 exact hashes):* `wikidata-x4` `w=9` pooled wall **0.8548** (`lent-hash`, CPU **0.8419**), **0.8033** (`lent-ends`), **0.9021** (`lent-swar-nl`), **0.8820** (`read4m-hash`), **0.8823** (`read64k-hash`); `wd-dist-431b` **0.9283** (`lent-hash`, CPU **0.8643**); `delay=200µs` `w=3` **0.9575** / `w=9` **0.9834**; every high-worker count `req=5..20` faster in both D and J (`req=20` **0.8101**, RSS −6.0/−1.9 MiB). All 34 unit/integration tests and `--no-default-features` pass with zero warnings.

**What changed:** `src/pooled/par_fused.rs` (frontier-split L3 byte cap `(l3*2/5).clamp(4 MiB, 8 MiB)` / `2×` head-of-line budget, `free_cap <= 4*cores`, fused `try_take(i, spent)`, `JOINED_FROM_CORES = 3`, intrinsic full-size `joined_declines` backoff), `src/read.rs` (`PoolRead::recycle_if_drained`), `src/pooled.rs`, `src/parallel.rs` (`l3_bytes_here`), plus `research/composition-probes/inmem-high-concurrency-delivery/{README.md,LOG.md,findings.tsv,screen.tsv,screen.py,probe/}`. No queue row added; `#4258` low-worker path and `0.5.43` untouched.

**What's next:** independent review of exact candidate `147a2084a` and PR, then a frozen D/J i9 qualification recipe (forecast: 8.8–9.5 GB/s on `wikidata-x4` 10T `lent-hash`) explicitly watching `json-x16` 10T wall (VM oversubscribed watch-item: 1.061 `lent-hash` / 1.010 `lent-ends`, RSS −6..−10 MiB) and `wikidata-x4` 10T RSS (+8..+14 MiB on VM).

**Caveats:** VM timings on 4 vCPUs (2.5× oversubscribed at `w=9`) and 16 MiB Cachegrind simulation are a screen, not physical i9 evidence.

**Incidents:** unpersisted: an early `recycle_if_drained` draft reset `self.at` unconditionally, leaving one orphaned runaway probe process (`pid 40602`) during exploratory ablations; fixed (`recycle_cur() -> bool`) and terminated before clean confirmation and the entire final D/J screen (`LOG.md` Entry 5).
**Utility:** 3 | confirms cache-eviction root cause with counters and delivers a clean zero-unsafe high-concurrency candidate ready for review.
