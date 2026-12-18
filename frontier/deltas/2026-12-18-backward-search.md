claim: backward-search
by: claude
outcome: partial
evidence: research/explorations/backward-search/README.md (DESIGN.md frozen at 730d07fc before any code; QUERIES.md; results/); branch prototype/backward-search at 232438365a8ca0a1d1d2d512addfb7c930d64147 (draft #3689, not for merge)
verdict: positive

**What was asked:** owner prototype batch 2 (#3686). Answer a substring query over a whole .bz2 from each block's BWT after the Huffman scan and `runs::front`, without inverting it: count, matching blocks and matching lines. Build it in the real decoder behind a cargo feature, exact on E1–E4. Kill if the selective query costs more than 0.5 of the shipped parallel decoder plus memmem.

**What I found:**
- **It clears the VM's kill rule with margin.** The baseline is the faster of `decode_parallel` + memmem and the shipped in-memory parallel reader searched as it lends blocks; the second takes about 40% less time, and the frozen design priced only the first. Against it, at 4 workers on Wikidata ×4, the selective query (`Berlin`, 0.047 of blocks) is 0.287 / 0.304 (count) and 0.384 / 0.391 (lines) in the default / 32-byte-aligned builds. The absent query is 0.27–0.35. The projection frozen before code was 0.28–0.38.
- **Exact.** A filter over 256-way run-record checkpoints is proven free of false negatives under RLE1. Candidate blocks are decoded by production's per-block route, and seams are found exactly by LF and Ψ from `orig_ptr`. Count, block list and lines are byte-exact on Wikidata, text and 157 adversarial (file, pattern) pairs. Those pairs include RLE1 splits libbzip2 never emits, runs of 4–600 bytes, count bytes equal to the pattern's bytes, wrap-only and seam-only occurrences, a three-block span through a runt, and multi-stream inputs. They hold on every route at 1 and 4 workers.
- **Certified counts remove the count crossover.** A candidate block's backward-search count is taken as exact, without a decode, when no occurrence can be hidden in or split by an RLE1 group and none can cover a count byte; occurrences across the cyclic origin are then subtracted. With that, dense `"P31"` count goes from 1.005 to 0.288, and count is 0.28–0.35 at every hit fraction from 0 to 0.996. Lines still decode hit blocks: they lose to a full decode past a 0.89 full-size-block hit fraction, and cross 0.5 at about 0.18.
- **The serial scan binds.** The serial-scan route is 0.41–0.58 at 4 workers, as projected. Clearing the rule needs the parallel scan: the shipped pooled finder's candidates scanned on the workers, the chain checked in order, and production's scanner resumed at the exact bit on anything not accepted.
- **Instructions:** 4.64 per decoded-equivalent byte for a selective count and 4.85 for a dense certified count, against 20.25 for the shipped reader plus memmem (projected 5.3 against 14.6). No register spills in either build.

**What changed:** research/explorations/backward-search/ (record, fixtures, scripts, results) and this delta on master. Code only on prototype/backward-search: `src/search.rs` (`#![forbid(unsafe_code)]`), two cfg-gated accessors, an optional `memchr`, `examples/bzgrep.rs`, `examples/bwt_search_bench.rs`, and the i9 recipe `bench-backward-search-i9`. No shipped path, gate, queue or release change.

**What's next:**
1. Review the code and recipe at 23243836 (#3689: `src/search.rs`, `research/explorations/backward-search/i9.py`, `.just/backward-search.just`).
2. Once #3689 is green, under R6 and the standing queue authorisation:
   - add `bench-backward-search-i9    prototype/backward-search    expect=15m    pin=232438365a8ca0a1d1d2d512addfb7c930d64147    backward-search (#3689, review <id>)` to bench/workstation-queue.txt;
   - set `ready/bench-backward-search-i9` at that pin with run-signal.yml.
3. Read the bundle back: `outcome.txt` is the frozen verdict at 10 workers, both builds.
4. Then either a dead-ends row or a production-qualification claim. The latter needs an owner decision (below).

**Caveats:**
- **CRC.** A block the filter skips is answered without its CRC checked. A payload flip that leaves the symbols valid gives no error where `decode` gives `BlockCrc`; a flipped stored CRC is caught only as `StreamCrc` at the stream's end. Every other malformed case is identical in kind, block and bit. `Stats::crc_unchecked` reports it and `verify_all` removes it at a decode's cost. Whether a production search API may answer unverified is an owner decision for the qualification claim.
- **Conservative certification.** It refuses where RLE1 group alignment matters: Rust's 36-space indentation leaves `let ` certified in 12 of 52 text blocks, so text dense count stays at 0.85–0.89.
- **Noise and threads.** VM only; baselines drift about 10% between runs, so cells use ABAB-interleaved minima, with paired medians in matrix-i3.tsv. At 1 worker the serial route has an extra scanner thread.

**Incidents:** none
**Utility:** 3 | A measured route that counts any query, and lists or extracts selective ones, in 0.29–0.39 of the shipped decoder's time on whole files. It is exact under RLE1, wrap and seams, and its CRC limit is stated.
