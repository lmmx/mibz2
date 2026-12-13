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
| `QT` | #3204 (open PR, `79c9a6bf`) | `QuantumTag` literal-coalesced paged tour + shared-pool compact flat (`QT_FlatComp`) |
| `CFPT` | #3202 | `CompactFlat` + shared-arena paged `u16` tour (`CF_PT16S`) |
| `CF` | #3203 | `CompactFlat` alone, stock walk (`cf`) |
| `G32` | #3194 | guarded 32-byte pool + Tour (`Flat-G32-Tour`) |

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
| `text_t10`, `runs_t10`, `random_t10`, `records_t10` | the registered guard corpora ×1 | pool, 10 threads |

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
median paired CPU ratio (both `ticks` and `cpu`) ≤ 1.00, peak RSS ratio ≤ 1.02, IMC bytes ratio
≤ 1.02, `wiki_t4` and `wiki_t20` wall ratio ≤ 1.00, every guard's wall ratio ≤ 1.02. A wall win
failing a cost is **WIN-WITH-COST(costs)**; an interval wholly above 1 **PAID-LOSS**; otherwise
**UNRESOLVED**.

**Overlap (never added):** the leader is the PAID-WIN candidate with the lowest median primary
wall; every other PAID-WIN candidate is compared with the leader directly (paired wall ratio and
interval): **BEHIND-LEADER** if wholly above 1, else **TIED-WITH-LEADER**. Only the leader and its
ties advance to an adoption port. One attempt; no unchanged rerun of a VALID result.

**Budget.** Builds about 4 min, verification about 3 min, timing about 9 min, IMC about 2 min on
the i9: `expect=25m`, hard cap 40 min (`timeout` in `physical.sh`).

## Running it

Workstation: `just submit bench-pshl-flat-tour-i9` at the ready pin. Cloud screen (no physical
verdict): `python3 -B research/composition-probes/pshl-flat-tour-i9/physical.py run DIR --vm`.
