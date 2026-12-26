# `branch-misprediction`: Reducing Bad Speculation in Induction and Spelling

*Claim `branch-misprediction` (owner direction, 19 December 2026, from `#3718` / `research/explorations/stage-counters-i9/readback`). Research screen only — zero `src/` edits.*

Full attribution, Callgrind `--branch-sim=yes` breakdown, paired-median results, dead-end analysis, coordination with `elimination-chain-production` (`#3724`, `V6`) and `hot-loop-chain-spelling` (`#3721`, `P6`/`T5`), and `i9-kernel-bench` confirmation protocol: [docs/journal/2026-12-19-branch-misprediction.md](../../../docs/journal/2026-12-19-branch-misprediction.md).

## Contents

- `elim-branch/`: standalone copied-kernel crate for Open Narrow elimination (`induction`, 233 Open Wikidata blocks, `2,668,970` steps). Contains verbatim safe `A`, `#3724` keeper `V6`, and 13 variants (`BM1`–`BM13`), `--census`, and native `KERNEL_BENCH_COUNTER_ARM` / `KbPerfCtl` FIFO support for `bench/coop_kernel_bench.py`.
- `spell-branch/`: standalone copied-kernel crate for Open spelling (`Track P`: `Program::spell`, `209,691,304 B`; `Track T`: `out_tail_tour`, `209,697,662 B`; 233 Open Wikidata blocks). Contains verbatim `P0`/`T0`, `#3721` keepers `P6`/`T5`, and 9 variants per track (`PB1`–`PB9`, `TB1`–`TB9`), `--census`, and native `KERNEL_BENCH_COUNTER_ARM` / `KbPerfCtl` FIFO support.
- `results/`:
  - `elim_census.txt`, `spell_census.txt`: exact per-branch frequency and transition histograms on all 233 Open Wikidata blocks.
  - `callgrind_branch_sim.tsv`: `valgrind --tool=callgrind --branch-sim=yes` instruction, branch, and simulated misprediction counts.
  - `elim_default.txt`, `elim_jcc32.txt`, `elim_wave2_*.txt`, `elim_final_default.txt`, `elim_final_jcc32.txt`: 15- and 21-round interleaved rotated paired-median timings (`default` and `jcc32`).
  - `spell_default.txt`, `spell_jcc32.txt`, `spell_wave2_*.txt`, `spell_final_default.txt`, `spell_final_jcc32.txt`: 15- and 21-round interleaved rotated paired-median timings (`default` and `jcc32`).

## Summary of Keepers (21 interleaved rotated rounds, 233/233 Open Wikidata blocks, 100% exact)

| Kernel | Arm | Default (vs keeper / vs verbatim) | JCC32 (vs keeper / vs verbatim) | Callgrind Bcm vs keeper | Verdict |
|---|---|---:|---:|---:|---|
| Induction (`elim-branch`) | `BM8` | `0.8632x` vs `V6` (`0.5558x` vs `A`) | `0.8953x` vs `V6` (`0.6116x` vs `A`) | **-21.5%** (-99.6% ind.) | **KEEP -> i9-kernel-bench** |
| Induction (`elim-branch`) | `BM13` | `0.9301x` vs `V6` (`0.5902x` vs `A`) | `0.9200x` vs `V6` (`0.6379x` vs `A`) | — | **KEEP -> i9-kernel-bench** |
| Induction (`elim-branch`) | `BM11` | `1.0298x` vs `V6` (`0.6546x` vs `A`) | `0.8795x` vs `V6` (`0.6063x` vs `A`) | **-10.8%** | i9 check (jcc32 #1) |
| Spelling Track P (`spell-branch`) | `PB6` | `0.9480x` vs `P6` (`0.7394x` vs `P0`) | `0.9086x` vs `P6` (`0.8092x` vs `P0`) | **-22.9%** | **KEEP -> i9-kernel-bench** |
| Spelling Track P (`spell-branch`) | `PB8` | `0.9420x` vs `P6` (`0.7452x` vs `P0`) | `0.9118x` vs `P6` (`0.7953x` vs `P0`) | **-22.7%** | **KEEP -> i9-kernel-bench** |
| Spelling Track T (`spell-branch`) | `TB6` | `1.2621x` vs `T5` (JCC cliff) | `0.9683x` vs `T5` (`0.8845x` vs `T0`) | **-24.7%** | i9 check (-24.7% Bcm) |
| Spelling Track T (`spell-branch`) | `TB7` | `1.0282x` vs `T5` | `0.9730x` vs `T5` (`0.8873x` vs `T0`) | **-24.2%** | i9 check (-24.2% Bcm) |
| Spelling Track T (`spell-branch`) | `TB8` | `0.9869x` vs `T5` (`0.8472x` vs `T0`) | `0.9843x` vs `T5` (`0.8988x` vs `T0`) | **-23.9%** | i9 check (-23.9% Bcm) |

## Reproducing Locally

```sh
# Generate cached 233-block dumps once (requires corpora/wikidata.bz2):
#   python3 -c 'import sys; from pathlib import Path; sys.path.insert(0, "bench"); from kernel_bench import dumps; p = Path(".").resolve(); dumps.ensure_elim_dump(p, p/"corpora/wikidata.bz2", dumps.CORPUS_SHA_DEFAULT, "6282379f327a7ef7aba7373d58b919c8e4dd9eaa"); dumps.ensure_spell_dumps(p, p/"corpora/wikidata.bz2", dumps.CORPUS_SHA_DEFAULT, "6282379f327a7ef7aba7373d58b919c8e4dd9eaa")'

DUMP=~/.cache/mibz2/kernel-bench/82f65ace0731/elim.dump
PROG=~/.cache/mibz2/kernel-bench/82f65ace0731/prog.dump
TOUR=~/.cache/mibz2/kernel-bench/82f65ace0731/tour.dump

cargo run --release --manifest-path research/explorations/branch-misprediction/elim-branch/Cargo.toml -- "$DUMP" 21 A,V6,BM8,BM11,BM12,BM13
cargo run --release --manifest-path research/explorations/branch-misprediction/spell-branch/Cargo.toml -- "$PROG" "$TOUR" 21
```

## 23 December extension, frozen before computing structural comparisons

At 0164e72d0a7fc7e0924d649e4dd2917b80239f30, finish the registered i9
readback under its original decision rule. Check a second question about its
copy branches. Can the number of LONG and 64-byte-loop trips be obtained
without walking retained edges? Which work can that actually remove?
Keep the three pre-existing ×1 counts separate (sweep, tour counter,
Program dump). Require exact pre-edit agreement with the length sweep and
test edited counts against the P histogram. Check small examples, all ×1
blocks, the consecutive distinct windows [0,32), [1100,1132), [2200,2232),
[3400,3432), and the five cost-map guards, split by the cost-map 10T
Open route. No fitting, timing or change to any decoder or frozen verdict.
Compare a strip calculation and a seal-time calculation to all-row
counting. Price only via plan.py. Stop at a checked explanation and a
charged screen of unrolling through 128 bytes against the 64-byte copy
loop, no adoption from counts. One local census, plus repairs, one Lean
build and proof checks, at most 70 minutes total, no workstation requests.

[Completed readback and structural study](SPELL-TAIL.md) with the
[Lean first-return proofs](SpellTail.lean), the two i9 verdicts,
the reconciliation of all three LONG totals and a charged screen of
the 64/128-byte copy decision.
