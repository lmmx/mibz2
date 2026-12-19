# The MTF/RLE2 front has no hidden chain to break

*19 December 2026. Claim `hot-loop-chain-mtf-front`, research only. The method of
`docs/journal/2026-12-19-elimination-chain.md` (copied kernel, compiled-loop audit, variants
against a verbatim copy in two builds) applied to `runs::front_avx2_u8`, the MTF/RLE2 front of
every records-route block. Harness, arms and raw outputs:
`research/explorations/hot-loop-chain-mtf-front/` (rule frozen in its `PLAN.md` at `e0892a96`
before timing). Kernel pin: `src/runs.rs` at master `a3dff72abe`. Host: 4-vCPU Intel Xeon
(family 6 model 207, Emerald Rapids, Golden Cove-class cores, about 3.0 GHz), not the i9's
Skylake core. `llvm-mca 18.1.3 -mcpu=skylake` carries the i9 reading, as a model.*

**Verdict: zero keepers.** Ten exact arms from eight mechanisms; none beats the verbatim copy
in both builds. The elimination step was pinned by spills, partial store forwarding and
reloaded loop state. The front has none of the three on its hot path. On this host its time
follows its issued micro-operations: every added uop costs about 1% to 4%, and every
reorganisation that adds work loses.

## 1. Inputs and shares

The front reads every records-route, pos256-free block: 383 of 431 Wikidata blocks (all 233
Open blocks among them) and 52 of 52 text_x4 blocks, dumped at the pin. Census
(`results/census-*.txt`):

| corpus | literals | symbols / literal | rows / literal | near moves (s < 33) | next literal in the same 64-bit word | runs > 127 rows |
|---|--:|--:|--:|--:|--:|--:|
| Wikidata | 15,147,621 | 1.649 | 13.84 | 98.48% | 97.42% | 1.14% (0.37% 128–254, 0.77% above) |
| text_x4 | 10,240,638 | 1.801 | 4.54 | 94.86% | 97.19% | 0.20% |

Arm A, the verbatim copy, runs at 40.2–41.0 ms per Wikidata pass: 2.65–2.71 ns, about
8 cycles, per literal. That agrees with #3704's 41.8 ms on another VM.

## 2. The compiled hot path and `llvm-mca`

The hot path covers 95% of Wikidata literals: a near move, the next literal in the same word,
a run of at most 127 rows. It is 25 instructions with two taken branches. The loop is laid out
with the `w != 0` side out of line and a `jmp` back. Its parts:

- the symbol load `movzx edx,[r11+rcx]`, then `cmp`/`jae` for the far move;
- `shl edx,6` and four `vpshufb xmm,xmm,[rdx+r9-0x40..]` with base+index operands, plus two
  `vpor`;
- `vmovd r10d,xmm2` and `movzx` for the head byte c;
- `tzcnt`/`blsr`/`bzhi`/`shrx` for the next literal and the count;
- two byte stores for the record and the count read-modify-write `add [rsp+r8*4+0x200],edx`.

`results/mca/summary.tsv`, `-iterations=100 -bottleneck-analysis`:

| hot path | instructions | uops | Skylake cycles/iter | Skylake Block RThroughput | Skylake `-noalias=false` | Alder Lake cycles/iter |
|---|--:|--:|--:|--:|--:|--:|
| A | 25 | 31 | 8.74 | 5.2 | 25.03 | 9.25 |
| V3 (3 shuffles) | 26 | 30 | 7.24 | 5.0 | 25.03 | 8.27 |
| V3b | 24 | 29 | 7.25 | 4.8 | 25.03 | 8.26 |
| V4 (no count RMW) | 22 | 26 | 8.74 | 4.3 | 18.03 | 9.25 |

On Skylake, port 5 takes the four shuffles (pressure 6.2 per iteration) and is the leading
resource. `llvm-mca` attributes 74% of cycles to register dependencies along one chain per
literal: symbol load (5) → `shl` (1) → `vpshufb` with its load (7) → `vpor` → `vmovd` (2) →
`movzx` → the count RMW (7). That chain is not loop-carried; the only loop-carried chains are
`(f0, f1)` at 2 cycles and `w` through `blsr` at 1. It limits throughput through the scheduler
window, not through recurrence. `-noalias=false` triples the estimate by serialising every
store, which no real alias supports.

## 3. Audit

- **(a) Spills.** None on the hot path. Its one stack reference is the count table
  (`cnt: [u32; 256]` on the stack by design, row 62). The function's 1,600-byte frame and 163
  `rsp` references belong to that table, the 224-byte second-level rows the far move reads and
  writes as vectors, and the word-crossing path. That path reloads `onep` and `wi * 64` from the
  stack on 2.6% of literals.
- **(b) Partial store-to-load forwarding.** None. The record is stored as two bytes and never
  reloaded in the loop; the count RMW is the same width as its own earlier store. The far move's
  byte load from the previous far move's 32-byte row stores is a contained load on 1.5% of
  literals.
- **(c) Loop state reloaded every iteration.** None on the hot path.
- **A Skylake-only hazard.** Generic-tuned codegen emits `tzcnt rax,rdi` with no
  dependency-breaking `xor`. Skylake's false output dependency of `tzcnt` makes that a 3-cycle
  loop-carried chain through `rax`. It is below the 4-shuffle port-5 floor, and Golden Cove does
  not have it, so this host cannot test it.

### Attribution on this host (diagnostic arms, not exact; `results/diag-default-*.txt`)

| removed | Wikidata paired vs A | text paired vs A |
|---|--:|--:|
| count update | 0.942 | 0.951 |
| record stores | 0.958 | 0.960 |
| both | 0.839 | 0.850 |
| list move (the symbol stands for the byte) | 0.996 | 0.969 |
| move, records and counts | 0.652 | 0.706 |
| everything after Pass 1 | 0.086 | 0.090 |

The list move is nearly free here. Golden Cove issues `vpshufb` on two ports, so the four
shuffles are not binding. #3704's VM put the whole move at 32% of the front. The two stores
interact: removing both saves more than the sum of each. The walk that is left costs 65% of
the front, about 4.5 cycles a literal for about 14 instructions.

## 4. Dead-ends check and arms

Row 58 already kills these, so none was retried: the `s < 17` one-shuffle branch, any
`#[inline(never)]` cold call in Pass 2 (YMM spills), `second()` rewrites, the single `u16`
record store, a tight `while w != 0` and writing `f.counts` directly. Row 62 is the
history of this kernel, with Zen 3's `vpermq` stall. Each new arm is below with its nearest row.

| arm | mechanism | nearest row, and what is new |
|---|---|---|
| V1 | STEPS rows through one register (an asm barrier), not base+index: Haswell–Skylake un-laminate an indexed 3-operand VEX load-op | none on load operands |
| V1f | V1 with the row offset folded into the displacement (one `add`, not two) | V1 left `add reg,-64` |
| V2 | far move, next-word seek and long run under `std::hint::cold_path()`, no call | row 58 (2) killed real calls |
| V3 | f1 updated as `alignr(f1,f0,15)` and an and/andn/or mask: three port-5 shuffles a near move, not four | row 58 (1) was a branch; this is branchless |
| V3b | V3 with `vpblendvb` | as V3 |
| V4 | no count RMW in the loop; counts summed from the records afterwards in two interleaved tables | row 58 (5) wrote `f.counts` in the loop |
| V5 | literal positions expanded branch-free per 16-word tile (byte LUT, eight `u32` lanes, popcnt), one counted loop a literal | row 58 (5) kept the per-word loop |
| V5w | V5 with 64-word tiles | as V5 |

Combinations V12, V13, V123 and V1234 were also timed. A2 (a second verbatim copy) and V0 (A
through the generator, all flags off) are the controls.

## 5. Results

Every arm was identical to A in return value, records, counts, length and flags. That held on
all 383 Wikidata and 52 text blocks from a dirty scratch, and on 21,000 synthetic blocks with
about 20% refusals, long runs, far moves and tile edges. Timings are paired medians over 15
interleaved, rotated rounds after one warm round, pinned to one CPU (min–max in
`results/time-*.txt`). Spill columns are for the whole function in the default build
(`results/spill-audit-default.tsv`).

| arm | Wikidata default | Wikidata JCC-32B | text default | text JCC-32B | insns / frame / `rsp` refs | verdict |
|---|--:|--:|--:|--:|--:|---|
| A | 1.000 (2.68 ns/lit) | 1.000 | 1.000 (2.90 ns/lit) | 1.000 | 798 / 1600 B / 163 | baseline |
| A2 | 0.9996 | 0.9960 | 0.9993 | 1.0018 | merged with A | control |
| V0 | 0.9900 | 1.0106 | 0.9921 | 1.0002 | 799 / 1600 B / 163 | control |
| V1 | 1.0810 | 1.0546 | 1.0530 | 1.0502 | 791 / 1536 B / 155 | KILL |
| V1f | 1.0057 | 1.0421 | 1.0080 | 1.0403 | 791 / 1536 B / 155 | KILL |
| V2 | 0.9993 | 1.0140 | 0.9931 | 1.0058 | identical code to V0 | KILL (no codegen change) |
| V3 | 1.0065 | 1.0029 | 1.0135 | 0.9994 | 803 / 1600 B / 157 | KILL |
| V3b | 1.0023 | 0.9998 | 0.9994 | 0.9972 | 801 / 1600 B / 157 | KILL |
| V4 | 1.1016 | 1.1694 | 1.0995 | 1.1461 | 917 / 2560 B / 257 | KILL |
| V12 | 1.0828 | 1.0538 | 1.0537 | 1.0478 | as V1 | KILL |
| V13 | 1.0390 | 1.0636 | 1.0385 | 1.0470 | 793 / 1536 B / 155 | KILL |
| V123 | 1.0349 | 1.0590 | 1.0385 | 1.0467 | as V13 | KILL |
| V1234 | 1.1629 | 1.1603 | 1.1556 | 1.1350 | 914 / 2560 B / 256 | KILL |
| V5 | 1.2496 | 1.3372 | 1.2446 | 1.2674 | 853 / 4032 B / 164 | KILL |
| V5w | 1.2597 | 1.2916 | 1.2458 | 1.2930 | 859 / 4032 B / 170 | KILL |

V1 and V1f were rerun in the V1f batch: V1 1.0366 / 1.0558 / 1.0480 / 1.0508, V1f 1.0057 /
1.0421 / 1.0080 / 1.0403. In every batch and build the controls stayed within 0.98–1.02.

### Why each arm landed where it did

- **V1, V1f.** The base+displacement operands came out as intended: no indexed `vpshufb` is
  left. The cost is one or two ALU uops a near move, and that cost is what shows. If this core
  un-laminates indexed VEX load-ops at all, the saving is smaller than one uop. On Skylake the
  documented un-lamination would make V1f four fused uops lighter for one more. That trade is
  untested.
- **V2.** `cold_path()` left the machine code byte-identical (the functions merged). LLVM had
  already laid the far move and word crossing out of line; the hot path's second taken branch
  is the `w != 0` side's own layout.
- **V3, V3b.** Neutral here, where shuffles have two ports. `llvm-mca` puts the Skylake hot
  path at 7.24 cycles against A's 8.74 (−17%), because port 5 loses a quarter of its shuffles.
  That is a modelled gain on a port-bound core, not a measurement.
- **V4.** The count RMW in the loop is hidden by out-of-order overlap. The pass over the
  records afterwards is not: it costs a load and an RMW a record, outside any overlap.
- **V5, V5w.** Expansion writes 32 bytes per 8 symbols, and the counted loop pays a load and a
  shifted unaligned count read a literal. That costs more than the word crossings it removes:
  2.6% of literals, about one in 39.

## 6. Whole-decode estimate

No keeper, so no port. For scale: the front is 9.3% of single-thread Wikidata decode (#3704).
On this host its stores are 16% of it (1.5% of decode), its list move about 0.4% (0.04%) and
Pass 1 8.6% (0.8%). The walk keeps 65% (6% of decode), and two reorganisations of it lost by a
quarter.

## 7. What this leaves (leads, not claims)

Both leads are about the i9's Skylake core, which this host cannot stand in for. Both need a
kernel A/B on the i9 with port-5 and `ld_blocks` counters before any production claim:

1. **V3b on Skylake.** The model gives −17% on the hot path, so about 1.2% of 1T Wikidata
   decode if the hot path is most of the front. That is near the 1.0% i9 1T floor, and the model
   is optimistic.
2. **A `tzcnt` dependency breaker on Skylake.** One zero-idiom `xor` a literal. Its effect is
   bounded by the 3-cycle chain sitting under the shuffle floor.

Neither is registered: the frozen rule registers a production-port claim only for a keeper on
the VM.
