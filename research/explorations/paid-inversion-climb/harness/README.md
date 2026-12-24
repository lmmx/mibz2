# Harness: matched fresh-output whole-call timing and exactness on the VM

Frozen before round 1 (2026-12-24). Every timed comparison in this campaign uses it unchanged; a
change is a new harness version with its own A/A record.

## Machine contract (this VM, recorded, not the i9)

- 4 vCPU Intel Xeon @ 2.30 GHz, 48 KiB L1d and 2 MiB L2 a core, 504 MiB L3, 15 GiB RAM, no SMT,
  no hardware counters. The i9-10900K has 256 KiB L2 and 20 MiB L3: anything resident in this
  VM's L2 may miss on the i9, so memory-bound mechanisms are biased here (see the transfer ledger
  in frontier/DECODER.md: compute levers transfer at about 0.45x, latency-hiding ones above 1x).
- **4 KiB output pages.** The kernel's 16 KiB anonymous mTHP was `always`; it is set to `never`
  (`/sys/kernel/mm/transparent_hugepage/hugepages-16kB/enabled`), with 2 MiB THP left at
  `madvise`, so fresh output faults per 4 KiB page as in the i9's THP-off contract (#3906).
  Base Wikidata x4: 58k faults and about 380 ms with 16 KiB folios, 211k faults and about 440 ms
  with 4 KiB pages. Check it before every timing session.

## Arms

- `stage.py PIN OUT [PATCH.py ...]` copies the decoder at PIN by `git archive` (never the
  working tree) and adds `mibz2::pic_direct(data, workers)`: the production direct route
  (`placed::contiguous::budget::attempt_budget`) at exactly `workers` workers, bypassing only the
  8-core admission that refuses this VM. A body is a patch script making exact single-match
  edits to the copy. `STAGE.json` records the pin and patch digests.
- `build.sh COPY default|jcc32` builds `examples/pic_call` with the release profile (fat LTO,
  one codegen unit, as shipped) in the default layout or the JCC-32B branch-aligned layout.
- The reference arm is always the best current implementation: origin/master at the round's
  pin, staged with no patch. A body that has already qualified becomes part of the reference
  for later bodies that compose with it, and is named so.

## One call

`pic_call FILE WORKERS EXPECT_LEN` reads the input in full, then times one `pic_direct` call in
a fresh process: fresh output memory, first-call semantics, output dropped after the timer.
It reports wall ms, process CPU ms, minor faults, peak RSS and a sampled hash.

## Paired screen and the campaign decision rule

`screen.py --file F --workers 4 --rounds 12 --seed S --raw RAW NAME=EXE ...` runs every arm once
a round in a random order per round, one fresh process a call, and reports the geometric-mean
ratio to the first arm with a 95% t interval on log ratios, the median ratio and wins. The
reference goes in twice (A/A).

Inputs (both built here and SHA-checked upstream):
- `corpora/wikidata-x4.bz2`: the objective (838,800,784 bytes out).
- `corpora/pic-distinct-heldout.bz2`: held-out, blocks 2,422..3,532 of `wikidata-distinct.bz2`
  (1,110 distinct blocks of the 2026-12-14 dump, 900,900,000 bytes out). No candidate may be
  fitted, tuned or developed on these blocks. Development uses `corpora/wikidata.bz2` (x1) and
  `corpora/pic-distinct-dev.bz2` (blocks 0..400, 294,300,000 bytes out).

Cells: {x4, held-out} x {default, jcc32}, 4 workers, 12 rounds each, seeds fixed per cell
(x4/default 101, x4/jcc32 102, held-out/default 201, held-out/jcc32 202), nothing else running.

Verdict for a body against the reference, frozen:
- **QUALIFY** (prepare an exact handoff): upper 95% bound at most 0.970 on x4 in both layouts,
  point at most 0.980 on held-out in both layouts, and every A/A point within [0.985, 1.015].
- **SMALL GAIN** (record; compose before any handoff): every point below 1.000 and at least one
  upper bound below 1.000, without qualifying.
- **STOP**: otherwise; or any A/A point outside [0.985, 1.015] makes the session VOID, and it is
  rerun once, then reported as VOID.
- Exactness is decided by the exactness suite, not by this timer; the timer only refuses
  differing lengths or sampled hashes.

A VM ratio is a forecast for the i9, labelled so. It decides only whether a handoff is prepared.

## Pending amendment (v2), to be frozen before any candidate is timed

The harness map (map/harness.md) priced this rule's power: at the VM's per-round sd(log) of 3/5/7% the
12-round 95% half-width is 1.9/3.2/4.4%, and an A/A point falls outside [0.985, 1.015] in 8/30/46% of
cells, so most sessions would VOID. The smoke calls already spread 442-475 ms on x4. Before the first
candidate screen, one idle session measures sd(log) per cell (base arm three times: A/A/A, 24 rounds,
both corpora, both layouts) and v2 is frozen from it, keeping the QUALIFY bounds (upper 95% <= 0.970 on x4
in both layouts, point <= 0.980 on held-out in both layouts) and replacing the A/A window by: the A/A 95%
interval contains 1.000 and its point lies within [0.98, 1.02]; rounds = the smallest of 12, 18, 24, 30
whose expected half-width is at most 2.5%. No candidate has been timed under v1.

## Kernel lane for shortlisted bodies (one reusable harness)

`/home/user/scratch/pic/kernel/ref` is origin/master 10ffe9de staged once with `map/harness-kit/kernel_patch.py`;
`hole_replay-default` and `hole_replay-jcc32` are built in the shared per-layout target directories (an
incremental rebuild of a body takes about 25 s a layout). Usage: `hole_replay FILE R|L|T ROUNDS [--depth D]
[--warmup W] [--every K] [--vm-pages]`; arms shipped, aa (A/A) and cand. A shortlisted body is a PATCH.py
that rewrites `src/open/hole_replay/candidate.rs` (map/harness.md section 4.2), staged as
`kernel/cand-<id>` with `stage.py ... kernel_patch.py <body.py>` and built the same way. Smoke on x1, tier
R, one round: 233 blocks exact (bad 0, hash 7f50c5945f078952); its times were taken with agents running and
are not evidence. Kernel timings, like whole-call screens, run serially on an idle machine only, after the
blind calibration passes.
