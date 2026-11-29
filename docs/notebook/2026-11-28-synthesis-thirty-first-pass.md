# Synthesis, thirty-first pass: the Segmented fallback walk's heap is one object under three claims

*28 November 2026. Recurring `synthesise` claim. Read: every commit on `master` from `synthesise-30` (`0dbdd26b`) to `c32c74f5` (29 commits). The substantive ones are `#1439` (input-window-rss-trim preview), `#1433` (SegScratch arena dissection, claim `segmented-scratch-rss-trim`), `#1424` (text walk concurrency, claim `fallback-walk-footprint`), `#1415` (OpenCells on text and high-r/n Wikidata, LIMIT STOP), `#1411` (segmented-fused-postwalk-rescue STOP), `#1421` (aarch64 NEON/PMULL design), `#1417` (BzReader read-API fuzzing) and `#1410`/`#1413`/`#1426`/`#1428` (A3 re-review, 0.5.19 queue and CI bench). The rest are frontier bookkeeping: drops, incidents, custody, and the sensate/consolidation machinery. A small VM probe was run to test one open mechanism from `#1424` (§4).*

## 1. Three claims, one data structure

Three notes written independently today all land on the Segmented fallback walk's per-worker scratch (`src/bwt.rs` `SegScratch` and the `tt` T-vector, filled through `runs::fill_avx2`):

| Note / claim | What it measured | What it proposes |
|---|---|---|
| `#1433` / `segmented-scratch-rss-trim` (P2 idea) | `SegScratch::bufs`, 512 separately growing `Vec<u8>`s, ratchets to 4.34–4.87 MiB a worker of resident `brk` heap at about 18% fill. `tt` doubles to 7.03 MiB on text through `fill_avx2`'s `reserve(n + 8)`. | One flat 512-byte-chunk arena sized to `(ns + n/512) * 512`, plus a cap on `tt` at 900,008. VM: `-11..-16%` 1W RSS on text/records/random/wikidata, `-15..-20%` on x4 8W streams, CPU neutral. |
| `#1424` / `fallback-walk-footprint` (P3 idea) | On the i9 (readback of `f8b21e4`), text's worker CPU at k = 8 is 1.354 [1.253, 1.369] times higher on 10 cores than on 8. Random gives 0.958 and Wikidata 1.007. That points to contention among concurrent fallback walks, attributed to L3. | (2a) an exact `tt` reservation and segment buffers carved from one slab, which is `#1433`'s change; (2b) a cap on concurrent fallback walks at floor(L3 / F). |
| `#1415` (dead-end row, LIMIT STOP) | 0 of 15/27/128 full text blocks run Open in shipped mibz2. Every text block in `0.15 <= r/n < 0.21` is refused by `within_cap` after a wasted 0.25–0.45 ms pre-scan, so text is all Segmented. | `within_cap_fast` (below the claim bar, at most `-1.2..-1.7%` end to end on text); tightening `OPEN_BAND` from 0.21 to 0.15 once `#1312/#1328/#1311` ship. |

Read together, they say:

- **`fallback-walk-footprint` (2a) is `segmented-scratch-rss-trim`.** Same files, same two changes. Building it twice would be waste. (2a) should point to `segmented-scratch-rss-trim` rather than carry its own build.
- **The RSS change should not be expected to fix text's high-k CPU inflation.** This distinction is easy to lose. `#1433` removes *capacity that is resident but not touched* per walk: ratcheted segment buffers at 18% fill, and `tt` pages past `n + 8` that are reserved but never written. `#1424`'s L3 arithmetic already counts only *touched* bytes: `tt` 3.5 MiB of random access, 0.9 MiB of segment output, 0.9 MiB of `out`, and the runs, about 6 MiB a walk. The arena still writes the same 0.9 MiB through the same 512 streams, so the hot footprint barely moves. **Derived prediction:** the arena keeps text's k = 8 W ratio (10 cores / 8 cores) near 1.35 on the i9 while cutting RSS. If the ratio falls materially, either the L3 attribution or this reading of it is wrong, and that is informative either way.
- **So the CPU lever on text at high k is (2b), or a smaller `tt`.** The T-vector is the dominant hot term (3.5 MiB of random u32 access a walk). A walk-admission cap, or anything that shrinks `tt`'s touched span, is the only lever among these that addresses the measured CPU cliff. (2b) needs its own registration. It is not subsumed.
- **Text is a single-route corpus.** `#1415` shows that text never runs Open. `#1424` says 11 of 12 text blocks take `RunsFallback`. Together they make text's whole shipped cost Segmented scan + walk, plus a refusal tax that `OPEN_BAND = 0.15` would remove. All three text levers (refusal tax, segment scratch RSS, concurrent-walk cap) sit on one route and do not interact with Wikidata's OpenCells path.

## 2. The memory stack is a release-sized bundle, and it collides on `src/trace.rs`

`input-window-rss-trim` (`#1439` preview: `wikidata-x4` peak RSS `0.386x` at 1W and `0.70–0.73x` at 8W, `0/84` CPU regressions over 2%, `168/168` parity, held locally while `#1282` owns `src/parallel.rs`) and `segmented-scratch-rss-trim` (behind `#1311` on `src/bwt.rs`) touch disjoint decoder stations (input buffering vs walk scratch). `#1433` measured them as additive on text/records/random 8W (about `-24..-35 MiB` combined). Three facts follow:

1. **Both claims own `src/trace.rs`**, for its footprint constants and ledger. The striated overlap rule therefore refuses holding both at once, even though the edits are disjoint lines. Whichever lands second rebases a few constant lines. Nothing is wrong here, but the second taker should expect the refusal rather than read it as a conflict of substance.
2. **Both need a physical i9 C6 memory-gain run, and they can share one.** A 2x2 factorial recipe (base, input-trim, scratch-arena, both) in one queued run judges each change under its own frozen rule and also measures the interaction. That costs about one run instead of two, and the workstation queue is the scarce resource. This is a design suggestion for whoever registers first, not a change to either frozen stop test.
3. **Both are deferred by the 0.5.19 stabilisation** (performance-input merges wait until `00df0ba3` validates). Together with `#1312`'s pending promotion decision and `OPEN_BAND = 0.15`, they are the natural content of 0.5.20: a memory release (Wikidata 1W `-61%`, text/records/random 8W `-25..-35%`) with no new `unsafe` (the arena removes 26 lines of it).

## 3. Allocator dependence, again

`allocator-fixed-threshold-buffers` (P3 idea, from the sixteenth pass) noted that glibc's dynamic mmap threshold hides a 1.80 MiB `syms` free on every `Item::End`, while the shipped macOS wheels get no such absorption. `SegScratch`'s ratchet is the same family of problem from the other side: 512 small (below 128 KiB) allocations that glibc keeps resident on the heap. A single arena sized exactly from `n` and `ns` makes that footprint allocator-independent, so the macOS wheels should gain at least as much as glibc does. That has not been measured: there is no macOS evidence for either claim.

## 4. Probe: text's growing TLB shootdowns are not heap trimming, transparent huge pages or syscall traffic (VM)

`#1424` recorded that text's TLB-shootdown IPIs grow with k on the 4-vCPU VM, while random's and records' do not, and left their source unidentified. The note's L3 attribution does not rest on them, but an allocator source would have tied them to §1. Rules were written before each arm's data (scratch `rule.txt`, quoted here). Text k = 4 (`ab gen` scale 4, 15.4 MB out), `examples/bzcat`, 7 alternating runs per arm. IPIs are the summed `/proc/interrupts` TLB delta. The output SHA-256 was identical in every run.

| Arm | text k = 4 median [range] | ratio to default | Rule (SUPPORTED <= 0.5, REFUTED >= 0.8) |
|---|---:|---:|---|
| default (D, first set) | 174 [95, 371] | — | |
| no trim, no mmap chunks (`MALLOC_TRIM_THRESHOLD_=4G`, `MALLOC_TOP_PAD_=64M`, `MALLOC_MMAP_THRESHOLD_=64M`) | 148 [26, 260] | 0.85 | **REFUTED** |
| default (D, second set) | 195 [51, 269] | — | |
| THP disabled for the process (`prctl(PR_SET_THP_DISABLE)`; the host's THP is `always`) | 172 [11, 311] | 0.88 | **REFUTED** |

At k = 1 every arm is 4–11 IPIs, and random k = 4 is 7–13 under either allocator arm. `strace -f -c` at k = 4 shows text and random with the same memory-syscall profile (text: 2,174 `mprotect`, 34 `mmap`, 13 `munmap`, 1 `madvise`; random: 2,286 / 33 / 15 / 6). So text's extra shootdowns do not come from explicit unmapping, trimming or huge-page management in this process. They remain unexplained. The per-run spread (11 to 371) means host noise contributes, and a 4-vCPU VM cannot speak to the i9's L3. This removes three candidates. It does not touch the L3 attribution, which needs `fallback-walk-footprint` (1), the PMU cell.

## 5. Other readings

- **`#1411` / `#1421` / `#1417`:** `segmented-fused-postwalk-rescue` stopped on text 1T precision and has a successor idea (`segmented-fused-postwalk-powered`). It is the third Segmented-route item here, and it touches `src/bwt.rs` like `segmented-scratch-rss-trim`. Sequence the two together: the arena's `for_each_chunk_rev` was written to feed `#1311`'s `assemble_reversed_rle_crc`. The aarch64 NEON/PMULL design (`#1421`) and the read-API differential fuzzer (`#1417`) stand alone, with no relation found.
- **The release:** both 0.5.19 bundles (`ready/bench-recalibrate-0519` at `98cdd74e`, `ready/bench-release-preflight` at `00df0ba3`) were still absent from `origin/evidence` at 23:20Z. Its last commit is `22f2d7d` (forward-adopt-rescue, 17:11Z).

## Implied claims

No new claim. The relations are a narrowing of `fallback-walk-footprint` (2a) into `segmented-scratch-rss-trim`, carried as an advisory Flag in the delta, and a factorial-run suggestion for the first of the two RSS registrations. Opening claims would add to an elevated consolidation backlog without adding a distinct lever.
