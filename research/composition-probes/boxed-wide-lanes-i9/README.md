# boxed-wide-lanes-i9: eight forward Open lanes on the shipped boxed slabs, screened on the i9

Investigation `decoder-composition--boxed-wide-lanes-i9` (mechanism `open-lanes-width`), drawing
on `decoder-composition--register-lean-wide-lanes` (#2787, merged 86870dd6). Diagnostic only: no
production default, adoption or release gate changes. The candidate is the research feature
`open-lanes8` (Cargo.toml, never a default), on the research branch only.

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

Both are built `--release --locked` into separate target directories with Rust 1.99.1; identical
binaries VOID the run.

### Cells (15 complete paired rounds, AB in even rounds and BA in odd ones)

Each sample is one fresh `examples/a6b_endpoint_run CORPUS K` process: wall seconds of one whole
decode through `BzReader::parallel_workers(K)`, peak RSS, and the SHA-256 of a second decode,
which must equal the reference digest from Python's `bz2` (otherwise FAIL).

| cell | role |
|---|---|
| `wikidata/1`: Wikidata x4 (bench/wikidata.json, 838,800,784 bytes), one worker | primary: the walk's own throughput inside the decoder |
| `wikidata/10`: the same corpus, ten workers | secondary: whole machine, L3 shared by ten walks |
| `text/1`: `ab gen` text corpus, one worker | non-Wikidata guard |

### Decision rule

Ratios are paired geometric means of cand / base wall seconds with two-sided 95% t-intervals
(`bench/mtf_fold.py::paired_ratio_ci`), `R1`, `R10`, `RT` for the three cells.

- **STOP** if any of: `R1` lower bound >= 0.99 (no 1% lane gain at one worker); `R10` lower
  bound > 1.00 (a whole-machine regression); `RT` lower bound > 1.02.
- **GO** (to an adoption registration, not an adoption) if all of: `R1` upper < 0.98; `R10`
  upper <= 1.00; `RT` upper <= 1.01; median paired RSS delta on `wikidata/1` <= +512 KiB.
- Otherwise **INCONCLUSIVE**. A precondition failure (machine, clean checkout, toolchain, all
  20 CPUs, incomplete pairs, non-finite ratio) is **VOID**; any output mismatch is **FAIL**.
- A VM run (`--vm`) is a screen, prints `SCREEN` and never yields GO or STOP. A GO or STOP is
  final only from the i9 run at the queued pin.

### Prediction

`R1` in [0.95, 1.01], `R10` in [0.98, 1.01]: more likely INCONCLUSIVE or a small GO than a STOP
at one worker, because the walk is a fraction of a block's decode and the i9's L3 latency is
where extra loads in flight should pay; at ten workers the shared L3 and memory bandwidth may
absorb the gain.

### Budget

One i9 run (about 15 x 4 x 2 decodes plus builds, expect 15 minutes). No rerun on an
INCONCLUSIVE without a distinct registration.

## VM screen (after the freeze; not evidence)

One shared 4-vCPU Xeon VM (2 MiB L2 per core), `physical.py run --vm --rounds 15`, both arms
from the branch's working tree before the pin; every output SHA-256 equal to the reference
(`data/vm-*`).

| cell | base median | cand median | cand / base |
|---|---:|---:|---|
| `wikidata/1` | 1.2050 s | 1.3151 s | 1.057 [1.013, 1.103] |
| `text/1` | 0.1828 s | 0.2023 s | 0.998 [0.936, 1.064] |

On the VM, eight boxed lanes are about 6% slower than four at one worker. That is the opposite
of #2787's arena result, where K = 8 beat K = 4 on the same arena by 9-12%. A plausible reading,
not measured here: with boxed slabs each of the eight lanes keeps its own slab pointer live
beside its row link and offset, which the arena's constant-offset addressing avoided, so the
eight-lane loop spills. The VM's L2-resident maps leave the extra loads in flight little
latency to hide. Neither reading decides the i9 question; the queued i9 run does.

## Files

- `physical.py`: build, corpora, paired schedule, scoring and the frozen rule (`run`, `score`).
- `physical.sh`: the recipe body (`just bench-boxed-wide-lanes`), one bundle back.
- `test_physical.py`: scorer and schedule tests.
- `data/`: the VM screen's rows, summary, binaries and inputs.
