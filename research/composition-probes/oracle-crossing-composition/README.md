# Do the two strongest oracle gains compose?

Investigation `decoder-composition--oracle-crossing-composition` (lease
`hold/decoder-composition--oracle-crossing-composition`, drawing on
`decoder-composition--oracle-crossing-2x2@8133626c`). Registered 7 December 2026, **before any
timing**. Diagnostic oracle screen: it changes no production path, adoption or release gate, and
an oracle crossing is not a decoder result.

## Question

The oracle-crossing 2x2 (`research/composition-probes/oracle-crossing-2x2/`, recipe
`bench-oracle-crossing-2x2` at `8133626c`, receipts
`receipts/bench-oracle-crossing-2x2/20261206T231241Z-8133626c253d/` on the evidence branch) held
scanning and construction ideal and found, on Wikidata x4 at unpinned 10T/8W:

| arm | median | share of the gap to 83.88 ms |
|---|---:|---:|
| `SC` (control) | 107.50 ms | — |
| `SCa` (codes and segment order supplied to the walk) | 96.12 ms | 48% |
| `SCM` (ideal MTF/RLE2) | 89.21 ms | 77% |

Nothing crossed, and the two strongest arms were never combined. They act on different stages:
`SCM`'s summed walk time (539 ms) is no lower than `SC`'s (518 ms), while `SCa` cuts it to
390 ms. If `SCa`'s 11.4 ms survived on top of `SCM`, the pair would cross; if the two remove the
same critical-path time, it would not.

**Primary comparison: `SCMa` against `SCM`, paired in the same run.** Does supplying codes and
segment order still buy time once MTF/RLE2 is ideal, how much of its stand-alone saving
survives, and does the pair cross 83.88 ms?

| arm | ideal parts | walk |
|---|---|---|
| `SC` | S, C | shipped (**control**) |
| `SCv` | S, C | the probe's copy of the shipped walk (**vendoring control**) |
| `SCa` | S, C | codes and order supplied (the stand-alone saving, re-measured in this run) |
| `SCM` | S, C, M | shipped (**primary baseline**) |
| `SCMa` | S, C, M | codes and order supplied (**primary**) |
| `SCMab` | S, C, M | codes and order plus destination spans (**diagnostic only**) |
| `real-default` | none | the default-feature decoder (regime context only) |

`SCMab` is a diagnostic. In the 2x2, adding spans to codes and order made the summed walk faster
(326 ms) but the wall slower, while summed edge copying rose from 46 to 78 ms and buffer growth
cost 5.2 ms. It is kept to see whether that pattern survives ideal MTF/RLE2; it decides nothing.

## Prior attempts (searched by operation)

- The oracle-crossing 2x2 above: the harness, the oracles, the supplied-walk store and every
  child invariant are reused unchanged. It measured `SCa` and `SCM` only apart.
- The ideal-parts screen (`research/ideal-screen/`, `frontier/MODEL.md`): established that
  ideal-part gains interact (scanning and construction mask each other), which is why the pair
  is measured rather than added.
- The information-retention audit (#2609): the walk's segment order is the one already-paid
  source of (b)-type information, pointing at adaptive-limit-slab-stitch-open M2. M2 is a paid
  placement change and is not in this run; its oracle side is the spans arm.

## Implementation

- `src/main.rs` is the 2x2 child copied unchanged except for two added arms, `SCMa`
  (`SCM` factors, `codes` walk) and `SCMab` (`SCM` factors, `both` walk). The ideal MTF/RLE2 and
  supplied-walk switches are independent (`mtf::set_mode`, `crossing::set_arm`), so no decoder
  code changes; the crate builds the root crate at `8133626c` with the 2x2's features.
- `physical.py`, `physical.sh` and `test_physical.py` are the 2x2's, with these arms, a new
  recipe name and seed, and the decision rule below.
- Buffers: no arm presizes. The direct (`both`) walk zero-fills a short recycled buffer inside
  the clock exactly as in the 2x2, reported as `grown_bytes` and `grow_ns`; every other arm,
  including the primary pair, has none. Who pays for allocation and zeroing is therefore the
  same as in the 2x2 and is reported per arm.
- VM exactness at the registering head (2 vCPU, smoke corpus, Rust 1.97 offline; not evidence of
  time): all seven arms decode identically to libbzip2 in three rounds, both new arms supplying
  every four-lane block (2 of 2) with ideal MTF/RLE2 on and nothing missing. Wikidata x4 could
  not be materialised offline in the VM; its exactness is checked by every timed child.
- Not measured here: per-worker finish times. The child reports summed walk and edge-copy time
  only; attributing the wall to the slowest worker or a serial stage needs decoder
  instrumentation and is left as a separate question.

## Frozen contract

As the 2x2's, unchanged: i9-10900K, 10 cores / 20 CPUs unrestricted, baseline codegen
environment, Rust 1.99.1, `--locked --release`, fat LTO, one codegen unit, clean checkout at the
ready pin; Wikidata x4 (838,800,784 B out) compared with an independent libbzip2 decode; each
child one fresh process, `BzReader::parallel(data, 10)` unpinned, record pass, timed decode into a
sink, hashed check pass.

- 12 complete paired rounds; each round runs all seven arms once in an order drawn from
  `random.Random(20261207 + round)`; no settle; per-child timeout 180 s; package temperature read
  before each child.
- Budget: one attempt, no automatic rerun, no sample extension, no selective rejection.
  Measurement expected about 5 minutes; cap 1,800 s, enforced; whole recipe at most 45 minutes.

## Frozen decision rule (`physical.py score`)

**VOID** exactly as the 2x2: any row missing, duplicated or failed; any output different; the
decoder plan differing between children; a supplied walk lacking or abandoning supplied
information, or C not ideal; `SCv/SC` outside [0.97, 1.03]; any arm's median package temperature
more than 5 °C from `SC`'s, or (outside smoke runs) any child's temperature unreadable.

Otherwise, for each of `SCa`, `SCM`, `SCMa`, `SCMab`, the 2x2's crossing verdict against `SC`:
**CROSSES** (median at most 83.88 ms, upper end of the paired 95% t-interval of the ratio to `SC`
below 1, at least 8 of 12 rounds at most 83.88 ms); **CROSSES-ONLY-WITH-SIZED-BUFFER** (`SCMab`
only, not a crossing); otherwise **NOT-CROSSED** with its share of the gap closed.

Primary, from the paired ratio `SCMa/SCM` and the medians in this run:

- **OVERLAP** if the upper end of the 95% interval of `SCMa/SCM` is not below 1: codes and order
  buy no detectable time once MTF/RLE2 is ideal;
- otherwise **COMPOSE** if the retained share `(SCM - SCMa) / (SC - SCa)` is at least 0.75;
- otherwise **PARTIAL**.

The outcome line states the composition class and whether `SCMa` crosses. `SC` against the
receipt's 108.71 ms is reported (`control_shift` outside ±10%) and does not void.

## What follows

- **COMPOSE and the pair crosses:** two pieces of information jointly suffice under ideal S and
  C. The next question is paid: which constructors can deliver ideal-MTF/RLE2-like upstream
  savings and the walk's code order together, charged in full.
- **PARTIAL or OVERLAP:** the two gains share critical-path time. Attributing it needs per-worker
  finish times, the measurement this run leaves out.
- In every case `SCMab` says whether supplied placement still moves work into edge copying and
  growth once MTF/RLE2 is ideal, which bears on whether M2's paid test is worth registering.
- Results return to this directory (`findings.tsv`, the scored bundle) and one delta under
  `Claim: decoder-composition--oracle-crossing-composition`.

## Running it

Workstation: `just submit bench-oracle-crossing-composition` at the ready pin. Local smoke (any
host, smoke corpus, not evidence):
`python3 research/composition-probes/oracle-crossing-composition/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/oracle-crossing-composition/test_physical.py`.



## Where the code is

This directory on master holds the frozen registration and the result. The child, runner,
scorer and tests named above ran at `dddc5807` on branch `research/oracle-crossing-composition`,
which is stacked on the unmerged 2x2 branch (`research/oracle-crossing-2x2`, feature
`ideal-crossing`), so they are not merged here; they stay on that branch, unchanged, with the
bundle on the evidence branch. PR #2621 carried them and is superseded by this record.
