# Flat/Tour compositions inside the fully paid whole-block pool (PSHL), head to head

Investigation `decoder-composition--pshl-flat-tour-i9` (mechanism
`pshl-flat-tour-physical-transfer`). Registered 13 December 2026 before any physical timing.
Owner brief: swarm run record `swarm/run/20261213T142533Z-574978`.

## Question

Seven campaigns on 12–13 December (#3194, #3199, #3200, #3201, #3202, #3203, #3204) each
reported a VM win for a bounded Flat/Tour composition against its own stock control, and each
recommended a physical i9 test inside the whole-block pool. They are **overlapping mechanisms**
(every one replaces the same Open induction and walk), so their percentages cannot be added, and
their VM numbers came from different harnesses, flags and controls. The question is which of
them, compared **directly on one baseline in one harness**, is a fully paid physical gain inside
PSHL, the strongest fully paid comparator: v0.5.24's whole-block pool, 10 threads (9 workers and
the delivering caller), lent output, 151.92 ms / 5.52 GB/s on Wikidata ×4
([fully-paid-pool-x4](../fully-paid-pool-x4/README.md)). Today's `src/` is that decoder plus later
feature-gated research; the stock arm here is its pool, built the same way as every candidate.

## Arms (one driver, one `src/`, one codegen)

`build.py` copies `src/` per arm, applies the campaign's **own unchanged patcher** (imported from
its probe directory), appends one `pshl_arm_configure` shim choosing that campaign's arm, and links
`driver.rs`. Flags are identical for every arm: baseline x86-64 (no `target-cpu`), `opt-level=3`,
one codegen unit, fat LTO on the driver, `pooled-division`. Runtime-selected overlays keep their
own mode switch, as they were measured.

| arm | campaign | composition |
|---|---|---|
| `S` | — | stock pool (PSHL on today's decoder); the baseline |
| `FT` | #3070/#3072 via #3200's overlay | original Flat × Tour (`INDUCE_REF_FLAT`, 96 `Vec<u16>` tapes); reference only, never a candidate |
| `OSF` | #3200 | `OutScratchFlat` + `OutTailU16_V2` (`OT2_U16_OSF`) |
| `IFPT` | #3199 | `Inline3-CompactFlat` + `fallback.tt` `PagedTour` (`IF_PT`) |
| `SLF` | #3201 | `Reclaim-Flat` + disjoint-lifetime `TM-Pool` (`SLF_Pool`) |
| `CFPT` | #3202 | `CompactFlat` + shared-arena paged `u16` tour (`CF_PT16S`) |
| `CF` | #3203 | `CompactFlat` alone, stock walk (`cf`) |
| `G32` | #3194 | guarded 32-byte pool + Tour (`Flat-G32-Tour`) |

`QT` (#3204's `QT_FlatComp`, open PR at `79c9a6bf`) ran in the cloud screen below and is not a
physical arm: its source is not on master, and the screen already places it behind the leaders
(`QT`/`OSF` 1.129 [1.065, 1.197]) with no pool gain over stock.

## Cloud screen (13 December, before registration; no physical verdict)

`physical.py run DIR --vm` at master `61de4015` on a 4-vCPU Xeon VM: the same build, verification
and paired timing, primary cell at 4 threads (3 workers), 5 rounds, no IMC panel. Records:
[`results/screen1_records.jsonl`](results/screen1_records.jsonl),
[`results/screen1_outcome.txt`](results/screen1_outcome.txt).

- **Every arm is exact.** 54/54 byte-exact decodes against libbzip2 (Wikidata ×4 pool, ×1 `seq`,
  four guards) and 48/48 damaged-input replies identical to `S` (exit, error, partial bytes and
  fold) through `seq` and the pool. Half the damaged inputs reach inversion and fail on block CRC;
  every overlay reproduces stock's computed CRC exactly and none panics, so the internal-test
  failures reported for `QT` and `SLF` (adversarial-column `no cap`, the short-dedup statistic)
  are not reachable as a decode difference here. That is evidence about decode, not a repair of
  those unit-test contracts, which an adoption port still owes.
- **Wikidata ×4, pool (paired wall vs `S`, 5/5 rounds unless stated; peak RSS vs `S`):**

  | arm | wall ratio [95%] | CPU (ticks) | peak RSS |
  |---|---|---|---|
  | `G32` | 0.8893 [0.8643, 0.9150] | 0.899 | 1.073 |
  | `OSF` | 0.8990 [0.8861, 0.9120] | 0.901 | **0.975** |
  | `SLF` | 0.9016 [0.8804, 0.9234] | 0.913 | 1.022 |
  | `CFPT` | 0.9176 [0.8746, 0.9627] | 0.913 | 1.023 |
  | `IFPT` | 0.9223 [0.9032, 0.9419] | 0.920 | 1.067 |
  | `FT` (ref.) | 0.9322 [0.8265, 1.0514] (4/5) | 0.901 | 1.097 |
  | `CF` | 0.9731 [0.9523, 0.9943] | 0.980 | 1.027 |
  | `QT` | 1.0150 [0.9584, 1.0750] (3/5) | 1.007 | 1.019 |

- **Overlap, directly:** `G32`/`OSF` 0.989 [0.957, 1.022], `SLF`/`OSF` 1.003 [0.981, 1.026],
  `CFPT`/`OSF` 1.021 [0.986, 1.056], `IFPT`/`OSF` 1.026 [0.998, 1.054]: the top four are not
  separated by wall on the VM, while `CF` (1.082 [1.061, 1.104]) and `QT` are behind. `OSF` is the
  only composition that lowers peak RSS (`G32` 5.8% above it, `SLF` 2.7%), so the physical
  question is decided by memory traffic and scaling as much as by wall: exactly what the i9's IMC
  panel and 4/20-thread cells measure.
- The text guard (about 20 ms a decode) is noise-dominated here: round 5 inflates every arm
  including the reference by 10–50%. The screen's text "costs" are not evidence; the i9 has 12
  rounds and four guards.

**Known contract caveat (peer report, `decoder-composition--flat-kernel-contract`).** A Flat
overlay that returns `None` from `Kernel::try_run_with` when its Flat arena overflows on a block
within the kernel's cap sends that block to the slower `Cells::invert` fallback instead of a
stock rebuild. That is confirmed for #3204's `QT` arms and the `FT` reference path; `OSF` falls
back inside the kernel (`induced_inline_short`); the other candidate arms are being checked
per arm by that holding. Output stays exact either way (the parity above), and Wikidata ×4 has
0/932 overflows, so the primary cell is unaffected; any overflow on a guard corpus is charged
there, inside the clock, by the frozen rule. Arms are measured as the campaigns shipped them;
an adoption port must carry an in-kernel fallback.

## Frozen contract (physical)

i9-10900K, clean checkout at the ready pin, Rust 1.99.1, no `RUSTFLAGS`. Every child is a fresh
process: corpus loaded and replicated, the arm configured once, one untimed warm decode, one timed
decode; its fold must equal the warm fold. Wall is `Instant` around the timed decode; CPU is the
timed decode's process `utime+stime` ticks (`ticks`, 10 ms quanta) and, beside it, the whole
child's `wait4` CPU (`cpu`, both decodes and the load; identical load in every arm); peak RSS is
the child's `VmHWM`. Cells, each 12 paired rounds, cell and arm order from
`random.Random(20261213 + round)`:

| cell | input | route |
|---|---|---|
| `wiki_t10` (**primary**) | Wikidata ×4 (838,800,784 B, 1,724 blocks) | pool, 10 threads (9 workers): PSHL |
| `wiki_t4`, `wiki_t20` | Wikidata ×4 | pool, 4 and 20 threads: worker scaling |
| `text_t10`, `random_t10`, `records_t10`, `runs_t10` | the registered guard corpora ×1 (`runs` ×32: one 2.5 MB block alone decodes in a few ms) | pool, 10 threads |

Before timing, every arm must decode Wikidata ×4 (pool) and ×1 (`seq`) and every guard (pool)
byte-identical to libbzip2, and reply exactly as `S` does (exit, error and partial fold) on 24
deterministic damaged inputs (truncations and payload bit flips of text and the first Wikidata
stream, so damaged BWT columns reach every inversion) through both `seq` and the pool. An arm that
fails any of these is **DISQUALIFIED** and not timed; `S` failing voids the run. Then an IMC panel:
3 rounds, each arm one child of 1 + 8 primary decodes under `perf stat -a`
(`uncore_imc/data_reads,data_writes`), corrected by an idle reading of its own; bytes per decode.

## Frozen decision rule (`physical.py score`)

**VOID** on an incomplete grid, any pool fallback, any output or fold different between arms or
from the registered Wikidata parity, an unreadable package temperature or an arm whose median
primary temperature differs from `S`'s by more than 5 °C, or an incomplete IMC panel.

For each candidate X (and the reference), on `wiki_t10`: the paired X/S wall ratio's geometric
mean and 95% t-interval. **PAID-WIN** if the interval is wholly below 1 **and** every cost holds:
median paired CPU ratio on the primary cell (both `ticks` and `cpu`) ≤ 1.00, its peak RSS ratio
≤ 1.02, IMC bytes ratio ≤ 1.02, and no scaling or guard cell charged. A cell is charged only on
evidence: its paired wall ratio's geometric mean is past the tolerance (1.00 for `wiki_t4` and
`wiki_t20`, 1.02 for a guard) **and** its interval is wholly above 1. CPU and RSS ratios are
computed on the Wikidata cells only (a guard's decode is too short for 10 ms CPU ticks); a
primary cell whose counters read zero voids the run. A wall win
failing a cost is **WIN-WITH-COST(costs)**; an interval wholly above 1 **PAID-LOSS**; otherwise
**UNRESOLVED**.

**Overlap (never added):** the leader is the PAID-WIN candidate with the lowest median primary
wall; every other PAID-WIN candidate is compared with the leader directly (paired wall ratio and
interval): **BEHIND-LEADER** if wholly above 1, else **TIED-WITH-LEADER**. Only the leader and its
ties advance to an adoption port. One attempt; no unchanged rerun of a VALID result.

**Budget.** Builds about 4 min, verification about 3 min, timing about 9 min, IMC about 2 min on
the i9: `expect=25m`, hard cap 40 min (`timeout` in `physical.sh`).

## Result (i9, 13 December 15:52Z): VALID, `OSF` the only PAID-WIN

Bundle `pshl-flat-tour-i9/run-20261213T155242Z.tar.gz` on the evidence branch (evidence commit
3a51d045, SHA-256 eefe9ee0…4709dd, verified), receipts
`receipts/bench-pshl-flat-tour-i9/20261213T155237Z-5650ef3a273f/` (exit 0), clean i9-10900K checkout
at the pin. The grid is complete: 672 timed children, 48 exact decodes, 48 damaged-input replies,
24 IMC readings. No arm was disqualified. The frozen `physical.py score` at 5650ef3a, re-run
offline from the bundle's records, reproduces `outcome.txt` byte for byte
([`results/i9/outcome.txt`](results/i9/outcome.txt)).

Primary cell (Wikidata ×4, pool, 10 threads; `S` = PSHL on today's decoder, 152.86 ms):

| arm | verdict | wall ms | wall/S [95%] | CPU | peak RSS | IMC GB/decode (/S) | 4T | 20T |
|---|---|---|---|---|---|---|---|---|
| `OSF` (#3200) | **PAID-WIN** | **130.58** | **0.8563 [0.8491, 0.8636]** | 0.859 | 1.002 | **2.60 (0.903)** | 0.864 | 0.894 |
| `CFPT` (#3202) | WIN-WITH-COST | 139.02 | 0.9139 [0.9035, 0.9245] | 0.918 | 1.045 | 3.52 (1.224) | 0.866 | 1.018 |
| `SLF` (#3201) | WIN-WITH-COST | 139.01 | 0.9152 [0.9049, 0.9256] | 0.918 | 1.030 | 3.54 (1.232) | 0.869 | 1.018 |
| `FT` (reference) | WIN-WITH-COST | 141.33 | 0.9318 [0.9188, 0.9448] | 0.942 | 1.136 | 3.82 (1.329) | 0.857 | 1.030 |
| `G32` (#3194) | WIN-WITH-COST | 141.63 | 0.9347 [0.9235, 0.9461] | 0.938 | 1.138 | 3.86 (1.343) | 0.859 | 1.044 |
| `IFPT` (#3199) | WIN-WITH-COST | 146.41 | 0.9601 [0.9509, 0.9694] | 0.968 | 1.078 | 4.07 (1.415) | 0.862 | 1.054 |
| `CF` (#3203) | UNRESOLVED | 150.83 | 0.9964 [0.9809, 1.0122] | 1.000 | 1.017 | 3.36 (1.168) | 0.963 | 1.042 |
| `S` | baseline | 152.86 | 1 | 1 | 1 (131.0 MiB) | 2.88 | 418.32 ms | 220.08 ms |

Every other arm's costs are RSS, IMC and `wiki_t20`. No guard was charged for any arm: every guard's
wall ratio is between 0.966 and 1.015.

**Overlap, directly against `OSF`** (descriptive; the rule compares only PAID-WIN arms with the
leader, and `OSF` is the only one):

| | 4 threads | 10 threads | 20 threads |
|---|---|---|---|
| `CFPT`/`OSF` | 1.0021 [0.9953, 1.0090] | 1.0673 [1.0524, 1.0823] | 1.1389 [1.1344, 1.1434] |
| `SLF`/`OSF` | 1.0047 [0.9975, 1.0120] | 1.0688 [1.0584, 1.0792] | 1.1394 [1.1309, 1.1479] |
| `G32`/`OSF` | 0.9938 [0.9863, 1.0013] | 1.0916 [1.0762, 1.1071] | 1.1674 [1.1612, 1.1736] |
| `IFPT`/`OSF` | 0.9972 [0.9887, 1.0059] | 1.1212 [1.1078, 1.1349] | 1.1796 [1.1692, 1.1900] |
| `CF`/`OSF` | 1.1143 [1.1040, 1.1247] | 1.1636 [1.1474, 1.1800] | 1.1661 [1.1549, 1.1773] |

**Reading.** The Tour compositions do the same worker work: at 4 threads, where the pool is
compute-bound, they all tie with `OSF` at about 0.86× stock. What separates them is memory
traffic. Every composition except `OSF` keeps per-worker tour tapes or a Flat arena outside the
buffers the pool already owns. Each moves 0.48–1.19 GB more DRAM a decode (+17–42%), so the gain
shrinks at 10 threads and turns into a loss at 20, where the i9's memory controller binds.
`OSF` builds its Flat spelling in the dead tail of the block's own output buffer. It evacuates the
tour into the dead `edges` array, so it retains 2 KiB of tour state and **cuts** DRAM 9.7% (2.60
against 2.88 GB) at unchanged peak RSS. That is why only `OSF` scales: 0.894× stock at 20 threads.

The cloud screen ranked `G32` and `SLF` level with `OSF`. A 3-worker VM is compute-bound, and only
the physical IMC panel and the 10/20-thread cells could separate them. `CF` alone has no wall gain
and +0.48 GB DRAM: inside the pool, the Flat half is worth nothing without the tour, and it is
harmful unless its arena is borrowed.

`OSF` at 130.58 ms is 6.42 GB/s on Wikidata ×4, 22.3 ms faster than PSHL on today's decoder, and the
fastest fully paid cell measured so far. The VM and i9 cells use different consumers from
[fully-paid-pool-x4](../fully-paid-pool-x4/README.md), so its 151.92 ms is context, not a pair.

## Pre-registration review (13 December)

An independent exact-head review of `e56921c4` reproduced the build, parity and tests and found
one blocking defect: a guard's CPU ticks can read 0 (the `runs` decode is a few ms), and the
scorer divided by them after the whole run. Fixed before any physical data: CPU and RSS ratios on
the Wikidata cells only, a zero primary counter voids, `runs` ×32, and a scaling or guard cost
needs its interval wholly above 1 as well as its point estimate past tolerance (otherwise noise on
four short guards would push every arm to WIN-WITH-COST). Also noted: `G32`'s campaign built with
`-Ctarget-cpu=native`; here every arm is baseline x86-64, so its physical result can understate
that campaign's own numbers. The screen's saved records include `QT` and so no longer rescore
under the current arm list; `results/screen1_outcome.txt` is the outcome as recorded.

## Running it

Workstation: `just submit bench-pshl-flat-tour-i9` at the ready pin. Cloud screen (no physical
verdict): `python3 -B research/composition-probes/pshl-flat-tour-i9/physical.py run DIR --vm`.
