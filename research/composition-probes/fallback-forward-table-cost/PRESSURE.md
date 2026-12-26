# Exploratory i9 check for `cand1` (`front-hist-strip-shared`)

Proposed exploratory recipe `bench-front-hist-psi-i9` (NOT queued, NOT signalled, NOT merged). This document freezes the question, contract, inputs, and decision rule before any i9 observation.

## Distinctness from PR #4077

This check **does not duplicate PR #4077** (`forward-psi-i9-queue` / `bench-forward-psi-i9`):

| Aspect | PR #4077 (`strip`, #4037) | This check (`cand1`, `front-hist-strip-shared`) |
|---|---|---|
| Base commit | `10ffe9de12b672823eb9a4553def8b89d1656371` | `a60552acc7deef25c68515f50932acc87cb3634f` (0.5.38) |
| Per-tile histogram | Standalone second scan over `entries` (`u16`, ~7.6 ms/20 blocks) | Emitted directly inside `runs::front_avx2_u8` (lazy `Box<[[u16; 256]; 19]>`) |
| Table backing | Separate `arena`/`ramp`/`tag` (`2.38 MB` pure hit, **`5.98 MB`** mixed) | Shared inside `Segmented::tt` (`tt.0: Vec<u32>`) + `try_reserve_exact` (`2.38 MB` pure hit, **`3.68 MB`** mixed) |
| `tag` clearing | Full 64 KiB `tag.fill(0)` per block | Sparse clear (~550 tagged lines per block) |
| Text & Wikipedia inputs | Training journal + `e00..e11` | Strictly non-overlapping `text-fresh` + `f00..f11` (`enwiki-fresh`) |
| Mixed-stream RSS cell | None | `A B A C B A B A` at `w10` |

If PR #4077 runs first and fails on **constructor overhead** or **mixed-stream RSS**, this check tests whether `cand1` directly remedies both. If PR #4077 succeeds on memory and speed, this check tests `cand1` on the current `0.5.38` base with non-overlapping inputs before any production port.

## Preconditions before queueing

1. Independent B5 safety review of the two changed `unsafe` blocks:
   - `forward_shared.rs::words_mut` (`&mut [u32]` → `&mut [[u8; 2]]`).
   - `src/runs.rs::front_avx2_u8` raw pointer `cur` into `Box<[[u16; 256]; 19]>` bounded by `tile < 19` and `c < 256`.
2. Queue admission via the exploratory lane (`lane=exploratory`, `expect=20m`), behind release work, under an exclusive run hold.

## Frozen scope and cells

- Pin: `a60552acc7deef25c68515f50932acc87cb3634f` + `build_arms.py` `cand1` overlay (`research/composition-probes/fallback-forward-table-cost/`).
- Toolchain: Rust locked release, no extra `RUSTFLAGS`, natural workstation affinity, 100 Hz process ticks.
- Inputs (verified by [results/corpora.sha256](results/corpora.sha256) and [results/fresh-enwiki-windows.tsv](results/fresh-enwiki-windows.tsv)):
  - `text-fresh` (`49,600,000 B`): `w6`, `w10`, `10` (default planner)
  - `enwiki-fresh` (`95,400,000 B`, 106 blocks, secondary target reported separately): `w6`, `w10`
  - `mixed` (`A B A C B A B A`, `6,399,636 B`, genuine refusal between hits): `w10`
  - `wikidata` (`209,700,196 B`, 431 blocks, primary guard): `w10`, `10` (default planner)
- Arms: `base` (`a60552acc`), `aa` (identical `base` binary), `cand1`.
- Design: 12 paired rounds per cell, shuffled order from fixed seed `20261226` reversed every second round, 1.5 s settle between processes, fresh process per call, full output verified byte-for-byte after timing and resource readings. Report wall, aggregate CPU, peak RSS, minor faults, paired geometric means, and two-sided 95% log-t intervals (`df = 11`).

## Frozen decision rule

- **Primary guard (`wikidata`, `w10` and `10`)**: PASS requires no demonstrated wall loss (95% lower bound ≤ 1.00) and no peak RSS increase above 1.05 (upper bound ≤ 1.05). Any demonstrated primary wall loss (lower bound > 1.00) stops advancement.
- **A/A sanity**: A/A wall or CPU 95% interval lying wholly outside `[0.95, 1.05]` on `text-fresh w10` or `wikidata 10` marks the run `INCONCLUSIVE`.
- **Speed signal (`text-fresh w10`)**: `cand1 / base` wall **and** CPU point estimates both ≤ `0.95` with both upper 95% bounds `< 1.00`.
- **Memory signal (`text-fresh w10`)**: `cand1 / base` peak RSS upper 95% bound `< 0.90`.
- **Mixed-stream retention guard (`mixed w10`)**: `cand1 / base` peak RSS upper 95% bound `≤ 1.05` (confirming shared `tt.0` + `try_reserve_exact` prevents the `+2.38 MB/worker` bloat seen in unshared `strip`).
- **Secondary target (`enwiki-fresh w10`)**: reported separately; never substitutes for a primary failure or regression.
- **Outcome**:
  - `ADVANCE` to a separate reviewed production build claim iff primary guard passes, A/A is clean, mixed-stream guard passes, and at least one of speed or memory signal passes.
  - Otherwise `STOP` (no tuning, no retry, no parameter sweep on the same pin).
  - Production adoption additionally requires the ordinary paired CI, full unit/lib/integration tests (updating the two observer assertions expecting non-zero `TT` on forward hits), and [PERFORMANCE-POLICY.md](../../../docs/team/PERFORMANCE-POLICY.md) gates.
