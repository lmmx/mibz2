# x4-dig lens `audit-alignment`: re-opening default-build verdicts

Run 20261217T204856Z-ac351a, owner direction of 17 Dec 2026. Research only: no `src/`
change, no i9 or workstation run. Branch `research/x4-dig-audit-alignment`.

## Host and pins

- VM: 4 vCPU `Intel(R) Xeon(R) Processor @ 2.10GHz`, family 6 model 207 (0xCF, Emerald
  Rapids), stepping 2, 48 KiB L1d, 2 MiB L2 per core, 260 MiB L3, AVX-512/AMX. **This is
  not the 2.30 GHz Skylake-family VM #3630 measured.** Emerald Rapids is outside Intel's
  JCC erratum (which covers Skylake-derived cores), as is the i9-10900K stepping 5
  (#1119, dead-ends row 47). No hardware PMU is exposed (`perf_event_open` ENOENT), so
  instruction counts come from Cachegrind.
- rustc 1.99.1. Corpus `corpora/wikidata.bz2` SHA-256 `82f65ace…c29915`, x4 = 838,800,784 B.
- Base: tag v0.5.33 = `3271d52f660922c0d5d08856b407fa67e069f665`. Its `src/` is identical
  to #3629's pin `457d32c0b932` (`git diff --stat` empty), so #3629's `stage.py` arms apply
  unchanged. Arms staged by `oscp/stage.py` (copied from #3629 head `01b389f0`, plus arm H).
- Builds: default `cargo build --release --locked` and JCC-32B
  `RUSTFLAGS="-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp"`.
- Every binary passed `oscp verify` at W=4 and W=1: 838,800,784 B byte-identical to serial
  `mibz2::decode` per copy, and 11/11 malformed-input ErrorKind parity cases.
- Timing: `tools/run_pairs.py`, fresh process per (arm, build), order alternating each round;
  each process checks its warm-up output length and hash, then times REPS calls with
  `getrusage` around the call (in-API user+sys) and `Instant` (API wall). `tools/score.py`
  gives per-round paired ratios against `Q` of the same build, median and bootstrap 95%.

## Round 1: #3629 P0 (hoisted paired-gap) and its relatives

Candidate list and ceiling reasoning: [IDEAS.md](IDEAS.md) (16 verdicts). Top-ranked was
#3629's P0, the only 17 December "pass" resting on a default-build VM ratio well inside
the ~9% alignment band (W=4 API 0.948, CPU 0.953, while its own W=1 stage timers priced
the work removed at ~1%). Its relatives were re-run beside it:

- `P0`: #3449 paired-gap with the `v` load hoisted above `tape.put` (#3629's arm).
- `H`: the same helper with `v` loaded after `tape.put` (the unhoisted order of #3449;
  added here as `stage.py` arm `H`). It stands in for #3627's unpruned #3449 arm `H`
  (#3627: CPU 1.0052, STOP), and doubles as a layout placebo for P0: identical work up to
  one load's position.
- `M1`: #3629's exact strip-chain precollapse (STOP, neutral 0.994).

### Layout-free work: Cachegrind instructions (x1, W=1, default builds)

Whole process (one decode plus identical driver hashing), `raw/cachegrind/*.log`,
per-file split in `raw/cachegrind/by-file.txt`:

| arm | Ir | vs Q |
|---|---:|---:|
| Q | 3,537,631,071 | |
| P0 | 3,460,470,360 | -77.2 M (-2.18%) |
| H | 3,433,632,086 | -104.0 M (-2.94%) |
| M1 | 3,477,937,283 | -59.7 M (-1.69%) |

P0 and H remove `endpoint.rs` elimination (160 M Ir) for +67 M / +41 M in the paired-gap
helper. M1 removes 47 M of elimination and 8.6 M in `outq`/`open.rs`, but its discovery
pass is random-access (`strips_raw[3*y]`), which Ir does not price.

### Timed, paired (in-API core-ms = user+sys around the call)

The host is noisy. The same single-thread decode ranges 1.2 to 1.9 s of user CPU
across processes, in temporally clustered bursts (`raw/r1-w1.jsonl`). Steal reported by
the guest is ~1%, so this is invisible neighbour contention. Hence many rounds and
bootstrap intervals; single-round spreads are 0.77 to 1.18.

W=4, three passes pooled (n = 45 rounds for Q/P0/H, 21 for M1; reps 2 or 3 per process,
`raw/pooled-w4.jsonl`, `raw/r1-pooled-w4-score.txt`):

| arm | default CPU ratio (95%) | default API | JCC-32B CPU ratio (95%) | JCC-32B API |
|---|---|---|---|---|
| P0 | 0.9970 (0.979, 1.029) 23/45 | 0.9992 (0.976, 1.029) | 1.0021 (0.970, 1.017) 22/45 | 0.9945 (0.972, 1.014) |
| H | 1.0093 (0.985, 1.026) 21/45 | 1.0089 (0.986, 1.022) | 0.9773 (0.951, 1.035) 27/45 | 0.9731 (0.944, 1.031) |
| M1 | 1.0130 (0.968, 1.042) 10/21 | 0.9989 | 0.9924 (0.955, 1.006) 12/21 | 0.9887 |

Medians: Q in-API 1805.6 core-ms default, 1808.7 JCC-32B; API 464.0 / 460.1 ms.

W=1, two passes pooled (n = 24-25 for Q/P0/H, 9 for M1, `raw/pooled-w1.jsonl`):

| arm | default CPU ratio (95%) | JCC-32B CPU ratio (95%) |
|---|---|---|
| P0 | 0.9802 (0.953, 0.994) 17/24 | 0.9828 (0.951, 1.017) 17/25 |
| H | 0.9824 (0.944, 1.003) 16/24 | 0.9505 (0.929, 0.986) 19/25 |
| M1 | 0.9640 (0.942, 1.038) 6/9 | 0.9793 (0.934, 1.235) 5/9 |

Q jcc/def on this host: 0.986 (W=4) and 0.997 (W=1) CPU, i.e. **no JCC penalty here**,
unlike the 8.7% #3630 found for Q on the Skylake-family VM. Default and JCC-32B builds
differ only by layout noise on Emerald Rapids.

### Round 1 verdicts

- **#3629 P0's -5% W=4 gain is not reproduced** (its 0.948 API is outside both builds'
  W=4 intervals; lower bounds 0.976 default, 0.972 JCC-32B). It was a layout or host
  artefact of the Skylake-family VM, as its own W=1 caveat suspected. **P0's work cut is
  real but ~2%**: Cachegrind -2.18%, W=1 core-ms -2.0% (default, interval below 1) and
  -1.7% (JCC-32B). At W=4 it is not resolved from zero.
- **#3627 H (STOP at 1.0052) is softly reversed on work**: the unhoisted helper removes more
  instructions than P0 (-2.94%) and measures -1.8% (default) / -5.0% (JCC-32B, interval
  below 1) at W=1, but nothing at W=4 default. The hoist #3629 added is not a gain; P0
  vs H is noise or slightly worse.
- **M1 stays STOP**: -1.7% instructions, but the timed pairs straddle 1 at W=4 in both
  builds.
- Worth toward 10%: about 2% of in-API core-ms, at best. Paired-gap is a real but small
  construction lever, not a 5% one.

## Round 2: the 17 December stage ledger and its huge-page verdict, under both builds

Surprise from round 1: on this host the default and JCC-32B builds of Qbase cost the same.
So the question moved from "is a gain an alignment artefact?" to "which default-build
*verdicts* of 17 December change when the host or the build changes?". Two came from the
x4-core-ms-ledger (`research/composition-probes/x4-core-ms-ledger`, pin `34f82d25`, the
#3604 qbase role staged by its own `stage.py`): its stage shares, which every lens ranks
by, and its arm H verdict "whole-destination `MADV_HUGEPAGE`: NO GAIN on the VM"
(in-API core-ms 1759.4 vs 1757.7), which disagrees with direct-route-wall-ledger's
Qbase huge/plain call ratio 0.969 [0.954, 0.986] ("missed the frozen bar").

Same instrumented binaries built default (`build-def`) and JCC-32B (`build-jcc`), with
the environment toggle `LEDGER_THP` (same binary, so no layout difference between plain and
huge-page arms). `tools/run_ledger.sh`, 24 cycles alternating D/J/E/K
(default plain, JCC plain, default THP, JCC THP), W=4, three calls per process (rounds
1-2 scored). Raw `raw/r2-ledger-w4.txt` (8 cycles) and `raw/r2-ledger-w4b.txt`
(16 cycles); pooled `raw/r2-ledger-pooled.txt`; shares `raw/r2-ledger-pooled-shares.txt`;
paired ratios `raw/r2-ledger-pooled-pairs.txt`. THP mode on this kernel (6.18.44):
`enabled=[madvise]`, `defrag=[madvise]`.

### Shares are robust to alignment here

| stage (W=4, n=48 processes) | default | JCC-32B |
|---|---:|---:|
| in-API core-ms (median) | 1735.7 | 1733.0 |
| huff | 11.4% | 11.3% |
| front_runs | 8.5% | 8.5% |
| construct (first pass 9.4 / finish 20.6) | 30.6% | 30.9% |
| capture | 9.1% | 8.9% |
| finish_prog (spelling, CRC, first-touch) | 36.8% | 37.1% |

JCC/default paired core-ms 0.9947 (0.974, 1.020). The 17 December ranking (construction
~40% with capture, reading ~22%, writing ~38%) stands on a host without the erratum. It was
measured on the Skylake-family VM where #3630 later found an 8.7% `spell` penalty, so its
writing share there was probably inflated by a few points; here it is not.

### Whole-destination huge pages: verdict reversed on this host

| paired per cycle, n=24 | default | JCC-32B |
|---|---|---|
| in-API core-ms THP/plain | **0.9609 (0.927, 0.981)** 18/24 | **0.9472 (0.935, 0.992)** 20/24 |
| API wall THP/plain | 0.9600 (0.928, 0.974) 19/24 | 0.9442 (0.929, 0.989) 18/24 |
| sys THP/plain | 0.7047 (0.651, 0.819) | 0.7893 (0.747, 0.826) |
| minor faults | 205,566 -> 2,200 | 205,509 -> 2,116 |

Stage medians (default): `finish_prog` 639.2 -> 461.3 ms (-178), `finish_lit`
3.4 -> 98.6 ms (+95: the first block to touch each 2 MiB page zero-fills all of it), sys
354 -> 251 ms, net in-API -87 core-ms (-5.0% on medians, -3.9% paired). The advice is
inside the timed call (`demand_zero.rs`, immediately after `alloc_zeroed`). The 37 ms
`munmap` after the call also falls to 2 ms, but that is outside the API.

The 17 December "NO GAIN" (1759.4 vs 1757.7, 12 rounds) does not hold here under
either build: the interval is below 1 in both. Zero-filling is moved, as that record
said, but trap and page-table work is removed: ~203k fewer faults at ~0.4-0.5 µs each.
The x4 ledger's own reading, that provisioning is mostly zero-fill, is right in
proportion. The remainder is still ~4-5% of in-API core-ms on this guest.
