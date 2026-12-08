# register-lean-wide-lanes: wider forward lanes and broadword lane state on Open's real maps

Investigation `decoder-composition--register-lean-wide-lanes` (mechanism
`broadword-packed-lane-state`). Frozen registration: [`registration.md`](registration.md),
committed at `5d47caef` before any held-out timing. Diagnostic on one shared 4-vCPU Intel Xeon
VM (2.10 GHz, 2 MiB L2 per core, 260 MiB L3); not i9 evidence; no `src/` edits.

## Why

R = p q b / l: loads in flight (q) and bytes per dependent load (b) trade one for one. The
sort-gather prescreen located the chase's binding quantity at q on an Open-sized map. Widening
the shipped four-lane walk had stopped twice on register pressure (dead-ends rows 35 and 65).
This probe asked whether broadword-packed lane state (`off << 32 | j` in one u64) and a
contiguous lane-slab arena remove that obstruction.

## Exactness

4,023/4,023 SHA-256 checks against `OpenCells` output (431 Wikidata blocks and five guard
corpora, every arm), anchor tags restored after every walk (`data/exact.txt`). The census
reproduces Open's held-out figures: 13,525,480 visits, 7.719 bytes per visit, 3.127 effective
lanes for K = 4, A = 16 (`data/census.tsv`).

| arm | effective lanes (held-out) |
|---|---:|
| K = 4, A = 16 (shipped) | 3.127 |
| K = 6, A = 24 | 4.477 |
| K = 8, A = 16 | 4.242 |
| K = 8, A = 32 | 5.559 |

## Held-out result (116 blocks; `data/confirm_heldout116_T*.tsv`, `data/pairs_heldout116.tsv`)

Median ns per Open visit, walk plus chunk permutation and tail stitch; paired geometric-mean
ratios with 95% t-intervals (T1: one pinned thread, 21 rounds; T4: four threads, 11 rounds,
44 pairs).

| arm | T1 ns/visit | T1 vs C0 | T4 ns/visit | T4 vs C0 |
|---|---:|---|---:|---|
| C0 shipped (K4, A16) | 6.894 | 1 | 6.981 | 1 |
| S4_a16 | 6.996 | 0.993 [0.954, 1.034] | 7.376 | 1.070 [1.033, 1.109] |
| P4_a16 | 8.172 | 1.159 [1.095, 1.226] | 8.112 | 1.170 [1.129, 1.213] |
| S6_a24 | 6.313 | 0.893 [0.824, 0.968] | 6.545 | 0.939 [0.900, 0.980] |
| P6_a24 | 6.844 | 0.985 [0.900, 1.077] | 7.151 | 1.038 [0.995, 1.083] |
| S8_a32 | 6.115 | 0.892 [0.803, 0.992] | 6.538 | 0.948 [0.905, 0.994] |
| P8_a32 | 6.472 | 0.918 [0.860, 0.980] | 6.866 | 0.993 [0.946, 1.041] |
| **S8_a16 (candidate)** | 6.223 | **0.908 [0.848, 0.972]** | 6.442 | **0.947 [0.903, 0.992]** |
| P8_a16 | 6.734 | 0.996 [0.959, 1.034] | 6.965 | 1.018 [0.964, 1.075] |

### Verdicts under the frozen rules

- **Q2 (wider lanes): STOP.** S8_a16 passes at T1 (0.908, upper 0.972) but at T4 its geometric
  mean 0.947 misses the frozen <= 0.94 bar by 0.007, although its interval excludes 1. The rule
  is not relaxed. Prediction [0.85, 0.95] at T4: scored correct.
- **Q1 (broadword lane state): INCONCLUSIVE on the frozen pair, harmful everywhere else.** The
  frozen pair P8_a32/S8_a32 is 1.029 [0.972, 1.089] (T1) and 1.047 [0.998, 1.098] (T4): neither
  interval clears 1. Every supplementary pair is disjointly slower with packing: P8_a16/S8_a16
  1.097 and 1.076, P6/S6 1.103 and 1.106, P4/S4 1.166 and 1.093. The prediction (hurts or
  inconclusive) scored correct. Static disassembly agrees (`data/spills.tsv`): at K = 8 packing
  leaves 236 rsp-relative operations against 238 split, and adds instructions (711 against 648).
  The compiler already keeps the split state in registers as well as it can; one u64 per lane
  saves no register because every step needs both halves apart (a 32-bit move for the load
  address, a shift for the offset), and the recombining shift-or sits on the lane's critical
  path.

### Observations outside the verdicts

- **The lanes themselves pay; the arena costs.** On the same contiguous arena, K = 8 beats K = 4
  at both thread counts: S8_a16/S4_a16 0.914 [0.865, 0.965] (T1) and 0.885 [0.839, 0.932] (T4).
  But the contiguous arena at K = 4 is 7% slower than the shipped boxed slabs at T4 (S4/C0 1.070
  [1.033, 1.109]). So the K = 8 gain against the shipped walk (about 5% at T4) is a lane gain of
  about 11-12% partly spent on the arena. This contradicts the earlier claim that K >= 6 cannot
  pay without prefetch on this toolchain (rows 35, 65 were different kernels: 32 KiB slabs and
  boxed per-lane slabs respectively).
- **Lanes rose 1.36-1.78x; time fell 5-11%.** On this VM the 0.53 MB maps sit in a 2 MiB L2,
  so a visit costs about 13-15 cycles: the walk is close to instruction-throughput bound, and
  extra loads in flight have little latency to hide. The i9's 256 KiB L2 does not hold the map,
  so each visit's load comes from L3; that is the regime in which the prescreen saw the lane
  gain rise sharply. This is a reason to measure, not a measurement.
- In bytes per nanosecond per thread, S8_a16 at T1 reaches 1.24 B/ns against C0's 1.12.

## Next (not opened here)

The VM cannot price loads in flight in the i9's L3 regime. A distinct registration could screen
K = 8, A = 16 on the shipped boxed slabs (dropping the arena cost) against the shipped K = 4 on
the i9, walk-only and whole-decoder, under its own frozen rule. That is a new investigation, not
a rescue of this STOP. Broadword packing of lane state should not be retried in this form.

## Files

- `src/wide.rs`: the K-lane walk with split and packed state, shipped assembly for A segments.
- `src/main.rs`: modes `exact`, `census`, `dev` (training), `confirm` (held-out).
- `src/open1.rs`, `src/open2.rs`, `src/corpora.rs`: copied unmodified from
  `research/composition-probes/iterated-open-contraction` at `3d7edebb`.
- `data/`: raw rows, summaries, paired ratios, spill audit, binary SHA-256, `MANIFEST.sha256`.

Reproduce: `cargo build --release`, then
`./target/release/register-lean-wide-lanes MODE WINDOWS_DIR CACHE_BZ2 [rounds] [threads]` with the
`windows/wikidata-20261019/w*.bin` files from `origin/bench-data`.
