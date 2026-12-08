# boxed-wide-lanes-i9: eight forward Open lanes on the shipped boxed slabs, screened on the i9

**Verdict: STOP (i9, final).** Both eight-lane candidates are slower than the shipped four-lane
walk at one worker, with intervals clear of 1: 1.018 [1.010, 1.027] as the shipped loop and
1.011 [1.004, 1.017] with the per-lane step written out. At ten workers both are within noise
(1.012 and 1.011, intervals spanning 1); the text guard is unchanged. See "i9 result".

Investigation `decoder-composition--boxed-wide-lanes-i9` (mechanism `open-lanes-width`), drawing
on `decoder-composition--register-lean-wide-lanes` (#2787, merged 86870dd6). The run's pin is
`e8fa7ad0463c3f2a5948492293f1bb96c6abd9fa` on `claude/project-thread-ghbm17`: the features, the
`bench-boxed-wide-lanes` recipe and this harness exist together only there; master keeps the
registration, harness and screens. Diagnostic only: no
production default, adoption or release gate changes. The candidates are the research features
`open-lanes8` and `open-lanes-unrolled` (Cargo.toml, never defaults), on the research branch only.

## Registration (frozen before any i9 data)

### Why

#2787 measured the K-lane forward Open walk on a contiguous lane-slab arena on a 4-vCPU VM.
K = 8, A = 16 beat K = 4 on the same arena by 9-12% (disjoint intervals at one and four
threads), but the arena itself cost 7% at four threads, so against the shipped walk the candidate
reached only 0.947 [0.903, 0.992] at T4 against a frozen 0.94 bar: STOP. On that VM the 0.53 MB
Open maps sit in a 2 MiB L2 and a visit costs about 13-15 cycles, so extra loads in flight had
little latency to hide. The i9-10900K's 256 KiB L2 does not hold the map; each visit's load comes
from L3, the regime in which the sort-gather prescreen saw the lane gain rise. This registration
drops the arena cost (the shipped boxed `Box<[u8; 4096]>` slabs are kept) and asks the question
only on the i9.

### Question

Does widening the shipped forward Open walk (`src/open/lanes.rs`) from four to eight lanes, over
the same 16 sampled anchors, the same boxed 4 KiB slabs, the same tails buffer, chunk permutation
and fallback, make the whole decoder faster on the i9?

### Arms (one checkout, one pin)

- `base`: the recipe's checkout, default features. `LANES = 4`; `run::<K>` for K = 4..1.
- `cand`: the same checkout with `--features open-lanes8`. `LANES = 8`; `run::<K>` for
  K = 8..1. The only source difference is `LANES` and the four extra monomorphised dispatch arms.
  Slab scratch per worker rises from 16 KiB to 32 KiB; `tails` stays bounded at 64 KiB.
- `candu`: `--features open-lanes8 open-lanes-unrolled`. As `cand`, with `run`'s per-lane step
  written out once per lane (a macro, `lane!(0) || ... || lane!(7)`, each guarded by `i < K`)
  instead of `for i in 0..K`.

Why two candidates. Static disassembly of the VM build (Rust 1.99.1, x86-64 baseline) shows
that rustc unrolls the shipped `run::<4>`'s per-lane loop (491 instructions, 114 `rsp`-relative
operations) but compiles `run::<8>`'s as a rolled loop over stack-resident `j`/`off` arrays
(391 instructions, 109 `rsp` operations, an inner `cmp $0x20` back-edge). Written out once per
lane, `run::<8>` is straight-line but spills (970 instructions, 267 `rsp` operations). Neither
form is obviously the eight-lane walk's best; the i9 measures both rather than guessing. `#2787`'s
arena arms had 238 `rsp` operations at K = 8 and still beat K = 4 on the same arena.

All three are built `--release --locked` into separate target directories with Rust 1.99.1; two
identical binaries VOID the run.

### Cells (18 complete rounds, three arms in a Williams design over each six rounds)

Each sample is one fresh `examples/a6b_endpoint_run CORPUS K` process: wall seconds of one whole
decode through `BzReader::parallel_workers(K)`, peak RSS, and the SHA-256 of a second decode,
which must equal the reference digest from Python's `bz2` (otherwise FAIL).

| cell | role |
|---|---|
| `wikidata/1`: Wikidata x4 (bench/wikidata.json, 838,800,784 bytes), one worker | primary: the walk's own throughput inside the decoder |
| `wikidata/10`: the same corpus, ten workers | secondary: whole machine, L3 shared by ten walks |
| `text/1`: `ab gen` text corpus, one worker | non-Wikidata guard |

### Decision rule

For each candidate, ratios are paired geometric means of candidate / base wall seconds with
two-sided 95% t-intervals (`bench/mtf_fold.py::paired_ratio_ci`), `R1`, `R10`, `RT` for the
three cells. Each candidate gets a verdict:

- **STOP** if any of: `R1` lower bound >= 0.99 (no 1% lane gain at one worker); `R10` lower
  bound > 1.00 (a whole-machine regression); `RT` lower bound > 1.02.
- **GO** (to an adoption registration, not an adoption) if all of: `R1` upper < 0.98; `R10`
  upper <= 1.00; `RT` upper <= 1.01; median paired RSS delta on `wikidata/1` <= +512 KiB.
- Otherwise **INCONCLUSIVE**.

The investigation's verdict is **GO** if either candidate is GO, **STOP** only if both are STOP,
otherwise INCONCLUSIVE. Two candidates against one base at unadjusted 95% intervals: a GO from a
single arm carries that multiplicity and is evidence for an adoption registration, never an
adoption. A precondition failure (machine, clean checkout, toolchain, all
  20 CPUs, incomplete pairs, non-finite ratio) is **VOID**; any output mismatch is **FAIL**.
- A VM run (`--vm`) is a screen, prints `SCREEN` and never yields GO or STOP. A GO or STOP is
  final only from the i9 run at the queued pin.

### Prediction

After the two-arm VM screen below (`cand` 1.057 at one worker), and before any i9 data: `cand`
STOP or INCONCLUSIVE (`R1` in [0.99, 1.06]); `candu` `R1` in [0.96, 1.04], INCONCLUSIVE most
likely; `R10` within [0.98, 1.02] for both. A GO needs the L3-resident regime to repay the
extra stack traffic, which the VM cannot show.

### Budget

One i9 run (18 rounds x 3 cells x 3 arms, each a timed and a hashed decode, plus three
builds; expect 20 minutes). No rerun on an
INCONCLUSIVE without a distinct registration.

## i9 result (evidence `aeaef0cc`, `boxed-wide-lanes/run-20261208T055708Z.tar.gz`)

i9-10900K, pin `e8fa7ad0`, Rust 1.99.1, 18 complete Williams rounds (162 samples), every output
SHA-256 equal to the reference, bundle SHA-256 `154e8fa9...` checked and rescored locally with
the same verdict (`data/i9-*`, `findings.tsv`). Package temperature 56 C at the start, 44 C at
the end.

| cell | base median | `cand` / base | `candu` / base |
|---|---:|---|---|
| `wikidata/1` | 0.9958 s | **1.018 [1.010, 1.027]** | **1.011 [1.004, 1.017]** |
| `wikidata/10` | 0.1680 s | 1.012 [0.992, 1.031] | 1.011 [0.991, 1.032] |
| `text/1` | 0.1414 s | 1.002 [0.992, 1.012] | 1.000 [0.990, 1.011] |

Median paired RSS change: 0 KiB at one worker; +80 KiB (`cand`) and +800 KiB (`candu`) at ten.

Each arm is STOP by its `R1` lower bound (1.010 and 1.004 >= 0.99), so the investigation is
STOP. The prediction scored `cand` correctly (STOP, `R1` in [0.99, 1.06]) and `candu` wrongly
(INCONCLUSIVE predicted as most likely; its `R1` of 1.011 fell inside the predicted
[0.96, 1.04], but its interval [1.004, 1.017] lies wholly above the 0.99 STOP line).

### What it means

The i9's L3-resident maps did not turn #2787's arena lane gain into a decoder gain on the shipped
lane structure. With boxed slabs and per-lane `Lane` records, both ways rustc can compile eight
lanes cost more per visit than the four extra loads in flight repay: the rolled loop pays its
stack round-trips and back-edge, the straight-line form its spills. Writing the step out
recovers about 0.7 points of the rolled loop's 1.8. At ten workers any per-walk cost or gain is
below this run's resolution.

This closes K = 8 on the shipped walk's lane structure. It does not close wider lanes with a
different lane-state layout: #2787 measured a 9-12% lane gain on a contiguous arena whose own
cost (+7% at four VM threads) was the obstacle. A distinct next question would compose the
arena's constant-offset addressing with the shipped walk's emission and price it on the i9; it is
not opened here.

## VM screens (not evidence)

### First screen: two arms

One shared 4-vCPU Xeon VM (2 MiB L2 per core), the two-arm harness at 15 AB/BA rounds, `base`
and `cand` from the branch's working tree (commit 7840db1c); every output SHA-256 equal to the
reference (`data/vm-*`). This screen preceded the second candidate's addition.

| cell | base median | cand median | cand / base |
|---|---:|---:|---|
| `wikidata/1` | 1.2050 s | 1.3151 s | 1.057 [1.013, 1.103] |
| `text/1` | 0.1828 s | 0.2023 s | 0.998 [0.936, 1.064] |

On the VM, eight boxed lanes are about 6% slower than four at one worker. That is the opposite
of #2787's arena result, where K = 8 beat K = 4 on the same arena by 9-12%. The disassembly
(Arms, above) gives one plausible reading: the shipped loop at K = 8 is rolled, so each lane's
link and offset round-trip through the stack, and every lane's boxed slab pointer is reloaded
from its `Lane`, where the arena's constant offsets needed none. This is a static reading, not
a measured cause. The VM's L2-resident maps leave the extra loads in flight little
latency to hide. Neither reading decides the i9 question; the queued i9 run does.

### Second screen: three arms

The frozen three-arm harness, `--vm --rounds 18`, same VM, from the working tree that became the
pin (`data/vm3-*`); every output SHA-256 equal to the reference.

| cell | base median | `cand` / base | `candu` / base |
|---|---:|---|---|
| `wikidata/1` | 1.2528 s | 1.033 [0.993, 1.075] | 1.022 [0.980, 1.066] |
| `text/1` | 0.1841 s | 1.062 [0.993, 1.135] | 1.088 [1.007, 1.175] |

Neither candidate is faster on the VM at one worker; the text guard's short decodes (0.18 s)
carry the widest intervals. Screens only.

## Files

- `physical.py`: build, corpora, paired schedule, scoring and the frozen rule (`run`, `score`).
- `physical.sh`: the recipe body (`just bench-boxed-wide-lanes`), one bundle back.
- `test_physical.py`: scorer and schedule tests.
- `data/i9-*`: the i9 bundle's rows, summary, plan, inputs, binaries, thermal and commits;
  `findings.tsv` its per-arm ratios.
- `data/vm-*`: the first VM screen's rows, summary, binaries and inputs; `data/vm3-*` the second.
