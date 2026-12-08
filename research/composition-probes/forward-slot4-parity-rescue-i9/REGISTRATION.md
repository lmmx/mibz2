# Forward Slot4 route-parity rescue: physical i9 transfer (registration)

Investigation `decoder-composition--forward-slot4-parity-rescue-i9` (programme
`decoder-composition`; mechanism `forward-slot4-parity-rescue-physical`). Purpose
`comparative-development` (RULES C1a): diagnostic, decides no production default, no adoption,
no release gate. Frozen before any physical data; any change is a new experiment.

## 1. Question

The original Forward Slot4 physical screen (`bench-forward-slot4-transfer`, pin `bfa9fd7b`,
evidence `73510938`, [READBACK](../forward-slot4-i9-transfer/READBACK.md)) returned
**REGRESSES**: Wikidata gains of 4.6–9.4% were vetoed by text harm at every requested thread
count (lower bounds 1.001–1.057), with runs point harms of ~8% and records RSS +8.9% at 8T.
The VM investigation #2488 ([REPORT](../forward-slot4-text-rescue-compose/REPORT.md)) diagnosed
the harm as two adapter-parity defects (a missing `within_cap` pre-scan that ran dead
`out.resize` + `pass1_slot4` on `r/n ∈ [0.15, 0.21)` blocks; a missing `invert_in_place`
delegation) and cured it in deterministic Callgrind with `R1_parity`, and added the structural
low-density gate `R2_parity_pat` (`MinRecsFloor(1024)`) that keeps the pattern/onebyte wins.

**On the physical i9-10900K, does each rescue arm remove the text (and runs) harm while keeping
the Wikidata gain over shipped `OpenCells`, at equal requested threads, with full-output
correctness, an A/A control, a positive harm control and RSS accounted?**

## 2. Arms (one `ab` build; the kernel is the only difference)

At the dispatched research-branch pin, `examples/ab.rs` carries five arms that build the reader
exactly as the original screen's driver did: `parallel_workers_with::<I>(r, 1, 4, detect)` at
1 thread, `parallel_lazy_as::<I>(r, t)` (production's lazy plan, trim and window) otherwise.

| arm | kernel `I` | role |
|---|---|---|
| `fs4-ship` | `mibz2::bwt::OpenCells` | reference (shipped) |
| `fs4-ship-aa` | `mibz2::bwt::OpenCells` | A/A validity control |
| `fs4-fwd-orig` | `OpenFwdSotaCells` (#2380, the vetoed original) | positive harm control |
| `fs4-parity` | `R1ParityCells` (#2488 `R1_parity`) | candidate |
| `fs4-parity-floor` | `R2ParityPatCells` (#2488 `R2_parity_pat`) | candidate |
| `libbzip2` (text, runs, pattern; 1T only) | libbzip2 1.0.8 | independent full-output oracle |

The kernel sources are included byte-identically from
`research/composition-probes/forward-slot4-text-rescue-compose` and
`research/composition-probes/openlf-decoupled-overlaid` as `ab` dev-dependencies at the pin
(CI's `cargo fmt --all --check` reaches path dependencies, so the pin carries `cargo fmt` of
three openlf files: `lanes_lf_decoupled.rs` and `open_lf.rs`, the library modules linked into
`ab`, differ from master only in whitespace and trailing commas; the crate's own binary
`main.rs`, not linked into `ab`, also gained braces around one closure body)
(that crate enables `mibz2`'s visibility-only `moonshot` feature, for every arm alike, as in the
original screen). `roles.candidate` is the master commit whose `src/` (byte-identical) and those two research
directories (identical up to that layout) the pin carries; only `Cargo.toml` (two dev-dependency lines),
`Cargo.lock`, `examples/ab.rs` (the arms) and this directory differ. This pin is never merged.

## 3. Grid, inputs and budget (four schema-2 cooperative recipes)

`verify_grid` requires one output hash per plan, so each corpus is its own plan:

| recipe | corpus (sha256) | threads | batches × rounds | budget |
|---|---|---|---|---|
| `bench-fwd-slot4-parity-text` | committed `corpora/text.bz2` (`dfdb0c7c…`) | 1, 4, 8 | 4 × 12 | 1200 s |
| `bench-fwd-slot4-parity-wikidata` | workstation `corpora/wikidata.bz2` (`82f65ace…`) | 1, 4, 8, 10 | 3 × 10 | 1500 s |
| `bench-fwd-slot4-parity-runs` | committed `corpora/runs.bz2` (`af3be4d1…`) | 1, 4, 8 | 2 × 12 | 600 s |
| `bench-fwd-slot4-parity-pattern` | committed `corpora/pattern.bz2` (`0f07e2a2…`) | 1, 4, 8 | 2 × 12 | 600 s |

The committed corpora are `ab gen DIR 4` output, byte-identical (compressed and decoded) to the
frozen shared-input manifest the original screen verified
([packed-word inputs](../packed-word-physical-screen/inputs.json)). Wikidata is the
workstation's single 12-window corpus (the original used its ×4 concatenation). Each batch:
`ab settle` (60 s), one discarded warmup round, then its global rounds; `ab run --unpinned
--settle 0 --prespin-ms 100 --sysfs-state`; every round runs every arm at every thread count in
ab's rotate-and-reverse order, so each batch is order-balanced (12 rounds for six arms, 10 for
five). Each sample is a fresh process: wall, CPU, peak RSS (`rss_kb`) and a full-output hash.
Total registered budget 3900 s; `investigation_budget_seconds` 7200 (room for registered
variants only). Regime keys (CPU set, cores, quota, driver, governor, EPP, turbo) must equal
batch 0's in every batch.

## 4. Statistics

Per (corpus, threads) cell and arm `X`: the paired geometric-mean ratio `X / fs4-ship` over
global rounds, with its two-sided 95% Student-t interval on the log ratios
(`bench/mtf_fold.paired_ratio_ci`, as the original screen), and the median paired peak-RSS
ratio. Only `verify_grid`-accepted final bundles are scored (`score.py`). No sample is removed.

## 5. Decision rule (per candidate; first match)

- A cell is **valid** iff its A/A ratio interval contains 1 and `hi/lo ≤ 1.06`.
- **INVALID** if any primary (Wikidata or text) cell at 4 or 8 threads is invalid.
- **STILL-HARMS** if any valid primary cell has interval lower bound `> 1.000` (the original
  veto rule).
- **NEEDS-REPAIR** if any guard (runs, pattern) point ratio `> 1.05`, or any cell's median
  paired RSS ratio `> 1.10` (the original repair thresholds).
- **INSENSITIVE** if no valid text cell shows `fs4-fwd-orig` harm (lower bound `> 1.000`):
  the harness did not reproduce the harm it is meant to rescue, so absence of harm is not
  evidence of rescue.
- **TRANSFERS** if a valid Wikidata cell at 8 or 10 threads has upper bound `< 1.000`
  (the original transfer condition).
- **RESCUED-NO-GAIN** otherwise.

A TRANSFERS verdict is a physical-transfer prerequisite for a later production-port
assessment only; it carries no adoption, C6 or release authority. Every cell, ratio, interval
and RSS ratio is preserved whatever the verdict.

## 6. Evidence-informed variants (within the 7200 s investigation ceiling)

Only after reading all four final bundles: a variant is registered as a new recipe (new
digest), stating which observed cell motivated it, e.g. more rounds for an INVALID or
borderline cell, the 12-thread production shape, or an orig-free grid once sensitivity is
shown. No unchanged repeat of a registered experiment.

## 7. Variant V1 (registered 2026-12-04 after attempt 1's readback, before any V1 data)

Attempt 1's frozen verdict is **INVALID** for both candidates and stays so (see
[READBACK.md](READBACK.md)): the Wikidata 4-thread A/A interval was [0.9675, 1.0815]
(about 5% of samples 25–80% slow from placement events; the bodies were tight). Every other
primary cell was valid. Two plans, the same pin's `ab` build and arms without `fs4-fwd-orig`
(its text harm was reproduced), more rounds on exactly the undecided cells:

| recipe | corpus | threads | arms | batches × rounds | budget |
|---|---|---|---|---|---|
| `bench-fwd-slot4-parity-wikidata4` | `corpora/wikidata.bz2` | 4 | ship, ship-aa, parity, parity-floor | 3 × 40 | 600 s |
| `bench-fwd-slot4-parity-text14` | committed text | 1, 4 | the same plus `libbzip2` | 3 × 50 | 600 s |

Statistics and validity are §4 and §5's (paired log-ratio t-interval; a cell is valid iff its
A/A interval contains 1 and `hi/lo ≤ 1.06`). Per candidate:

- **V1-INVALID** if any V1 cell is invalid (no further variant of the same design follows).
- wikidata/4: **GAIN** if upper bound `< 1`, **HARM** if lower bound `> 1`, else NEUTRAL.
- text/1, text/4: **HARM** if lower bound `> 1.000`; a harm whose upper bound is `≤ 1.02` is
  also reported as **bounded below 2%**.

Composite reading of the investigation (registered now): a candidate **TRANSFERS on the
original screen's terms** iff attempt 1's valid cells outside text/1, text/4 and wikidata/4
show no primary harm, no guard or RSS repair and a Wikidata gain at 8 or 10 threads (true for
both candidates in attempt 1), and V1 shows no text HARM and no wikidata/4 HARM. If V1 shows
text HARM bounded below 2% and nothing else fails, the reading is **TRANSFERS WITH A BOUNDED
TEXT COST**, which a port assessment would have to price; an unbounded text HARM is
**STILL-HARMS**. None of these is adoption.
