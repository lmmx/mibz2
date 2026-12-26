# F0. Where a LONG goes

## Reproduce

From the repository root with the pinned toolchain, locked crates, GNU
objdump, Python 3.11+ and the bench-data objects in the local Git store.
SQ_DIR can point at an empty scratch directory. The default location is
under target. Never place a trace in a production decoder.

```sh
p=research/composition-probes/settled-word-quanta
python3 "$p/lab.py"
python3 "$p/census.py"
python3 "$p/control.py"
python3 "$p/codegen.py"
```

The [window transcript](results/fixtures.txt) records reframing and
verification. No standalone lbzip2 executable was installed. The fixture
script omits only that optional command in scratch. It retains libbzip2
1.0.8, the scalar, SIMD, parallel and Open oracles and checks Python bz2
output against the pinned SHA. The [census transcript](results/control.txt)
includes binary digests for provenance. Paths and build metadata can change
a binary digest. Compare the [event totals and trace digests](results/control.json)
and [unobserved disassembly checks](results/codegen.json).

Use the actual production candidate boundaries. In one worker, record
the plan, finish and CRC at each boundary. For each Program walk the
emitted segment chain again, check each final dictionary extent against
the output, and replay the safe/fast guard and tile schedule. Cross-check
the replay with the instrumented calls. Compare every byte independently,
check the bytewise polynomial and combined stream, then force the direct
budget pool with ten workers and compare the entire output again. The
ordinary dispatcher can choose a different path on a limited host. No
time, simulated throughput or PMU data was collected on this host.

Each diagnostic binary trace contains two little-endian u32s (pre-edit
dictionary count, final count), one u32 length per final code, then pages
of u32 count followed by that many u16 codes with 2 bytes zero padding
if odd. The trace digest hashes the concatenation of its per-block SHA-256
digests in Open order. The input, raw bytes, diagnostic pages and build
trees are disposable. Only the control identities use the whole stream
for now.

## What changed since the early profile

The two layouts agree on all 431 blocks, 209,700,196 bytes. Of 233 Programs,
232 accepted front ranks directly. There were 12,026 count hits but only
11,465 new dictionary words. All edits precede the speller. It sees
26,567,581 codes, including 1,708,051 LONGs representing 170,455,512 of
209,691,304 bytes (81.29%). This matches the later PMU workload count.
Using 1,708,133 from an unedited path would charge visits to the wrong
classes. CRC covers every Program byte exactly once. The raw final RLE
scan in the reader is absent.

| First 117 Programs | Observed | Forecast |
|---|---:|---:|
| LONGs over 64 B | 327,364 / 835,642, 39.18% | 30–50% |
| LONGs on checked spelling | 2,645, 0.317% | under 1% |
| Full 64 B groups in CLMUL calls | 1,643,699, 99.906% | **miss**, 90–99% |
| Source bytes of unique unedited LONG scans | 3,349,797, 3.181% | under 10% |

Of 105,295,270 training bytes, 696,244 are edited. There are 2,128
zero-width visits. The scan visits 262,730 windows of 16 bytes with
13-byte stride and possible early termination. Count the actual windows
separately from source length. Interior recheck words total only 30,611
bytes. CLMUL calls do not save the first group. There are 1,640,538 fold
steps, eight PCLMULs each. The four-lane collapse plus partial tails still
pass 300,838 bytes through the scalar update. Charging a scalar collapse
at each word or gap instead of each tile could dwarf the group saving.

## What the machines actually say

[The frozen i9 score](../../explorations/long-visit-residual/pmu-i9/readback/score.txt)
and [extra counters](../../explorations/long-visit-residual/pmu-i9/readback/extras.txt)
come from the original physical experiment. Evidence object
`a6ed34db126687004e7b78317bae502502d92f91:long-visit-pmu-i9/run-20261223T001034Z.tar.gz`
verified as `e96f17ea9d0e1050a435b5e6fc8001ce7e5c57beb6e1dd489873e5efca47291b`.
The size below is **incremental per LONG over short**, warm x1 on the
archived i9, cycles unless marked. D and J are independent layouts.

| Contrast | D | J |
|---|---:|---:|
| real minus short | 46.81 | 48.28 |
| sorted 64 minus short | 19.44 | 19.98 |
| fixed 64 in original order minus sorted 64 | 20.49 | 21.36 |
| real minus fixed 64 | 6.88 | 6.94 |
| real minus hot source, separate contrast | 1.58 | 1.55 |
| mispredictions | 1.097 | 1.141 |
| L2 misses | 0.079 | 0.071 |
| split stores | 1.962 | 1.962 |
| store buffer stalls | 0.647 | 0.642 |
| store forwarding blocks | 0.000084 | 0.000127 |

Ordering is the largest single contrast. At the old 17 cycles per miss,
the miss difference would explain 18.65 cycles in D. These two figures
overlap. The order contrast also changes locality. Neither split counts
nor that difference isolate a stall penalty. Little was bought by making
the long tape hot. The historical result remains **EXPLANATION_REJECTED**.
It failed its registered branch and ordering thresholds. The fresh-output
contrast also changes page faults and user cycles. It is not a pure
spelling charge.

To test how far those counters can inform this work, compile an identical
public driver at both immutable pins with no observer. Per layout,
normalized instructions including register allocation and local branch
targets match in all three routines after removing absolute call/branch
addresses and RIP displacements. D has 153/415/230 instructions in
spell_inline_long_avx2, Program::emit and crc::clmul_update respectively,
J has 152/450/246, including padding. The hot D loop reads the code,
indexes widths and tests 255 before the slot. A LONG pays descriptor
validation and page-space guards, a length branch at 65, four overlapping
16 B stores or a 64 B loop plus its last 64 B. Exact multiples above 64
also make the final copy. Function offsets outside the kernel have
moved. This supports using old contrasts as price priors. It establishes
no new hardware timings or transfer to ten-thread fresh output.
