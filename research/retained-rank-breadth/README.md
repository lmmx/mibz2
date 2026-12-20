# Retained-rank constructor breadth check on the split worker

Claim `retained-rank-breadth` (`#3795`), following the `KEEP` screen in
`#3786` / `#3789` (`bench-retained-rank-i9`: `98.614 -> 94.494 ms`,
`8.877 GB/s`, `0.962879x` default / `0.955623x` jcc32 on Wikidata ×4 at 10T;
preserved separately at `frontier/deltas/2026-12-20-retained-rank-transfer.md`).

This registration changes no decoder defaults on `master`. It tests whether the
direct retained-rank constructor (`retained-ranks`) passes
`docs/team/PERFORMANCE-POLICY.md` §§1–2c across all affected primary and guard
workloads and thread counts while holding the worker, route, `split-flatq`,
`worker-kernel-stack`, `par-fused`, Rust 1.99.1, and inputs strictly fixed.

## Frozen source pins

* **Baseline (`roles.baseline`):** `7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b`
  (`master` after `#3714`, `#3781` V6b, `#3778` `split-flatq`, `#3772`
  `worker-kernel-stack`, and `#3801` scoped `par_fused` default). Compiled with
  `--features par-fused,worker-kernel-stack,split-flatq`.
* **Candidate (`roles.candidate`):** `792b492424e7a0fdddfa8a9537839fb631deefc4`
  (branch `research/retained-rank-source`: the exact 6-file `retained-ranks`
  patch from `6efb039e..b607368c` ported cleanly onto `7adb4a0d8` with zero
  logic drift). Compiled with
  `--features par-fused,worker-kernel-stack,split-flatq,retained-ranks`.
* Both arms use locked Rust 1.99.1 (`58cf8f9c3 2026-10-13`), default release
  flags for `base`/`rank` and
  `-C llvm-args=-x86-branches-within-32B-boundaries` for `base32`/`rank32`.
  [child.sh](child.sh) archives each role commit via `git archive` and compiles
  the identical [clock.rs](clock.rs) binary under `target/`.

## Matrix and budget

Use [bench-retained-rank-breadth-i9.json](../../bench/cooperative/bench-retained-rank-breadth-i9.json)
(schema 2, `purpose = "transfer-confirmation"`):

* **Corpora (6):**
  * Primary: `corpora/wikidata.bz2` (×4 = 838,800,784 B, 1,724 blocks),
    `text.bz2` (×8 = 63,501,400 B, 64 blocks).
  * Secondary guards: `runs.bz2` (×8 = 20,003,552 B, 8 blocks),
    `pattern.bz2` (×8 = 39,200,000 B, 48 blocks),
    `records.bz2` (×4 = 9,600,000 B, 12 blocks),
    `random.bz2` (×4 = 8,000,000 B, 12 blocks).
* **Thread counts (4):** `1, 6, 8, 10` (`--unpinned`, `--settle 0`,
  `--prespin-ms 100`, `--sysfs-state`).
* **Arms (4):** `base`, `rank`, `base32`, `rank32` in global rotate-and-reverse
  order across 2 batches × (1 discarded warm-up + 6 scored rounds) = 12 paired
  rounds per `(build, corpus, threads)` cell.
* **Budget:** `batch_seconds = 900`, `budget_seconds = 1800`,
  `investigation_budget_seconds = 1800` (`expect=25m`).

## Frozen decision rule (`score.py`)

Score complete, verified final cooperative bundles at the exact registration
digest and ready pin only:

1. **Hard gates (§1):** every cell must return exact output byte length, exact
   block count, `!stats.fallback`, positive `cpu` (measured via microsecond
   `getrusage(RUSAGE_SELF)`), positive integer `rss_kb`, and the exact
   independent `bzip2`-derived reference digest. Any failure -> **STOP**.
2. **Primary gain (§2 rule 1):** in each build (`default` and `jcc32`)
   independently, at least one primary cell improves beyond noise (95% log-t CI
   upper bound `< 1.00`).
3. **Primary non-regression (§2 rule 2):** delegated to
   `bench/primary_tradeoff.py::assess` — no Wikidata cell regresses beyond
   noise (`ci95[0] > 1.00`), and any `text` regression beyond noise stays
   within the workload-weighted delegated envelope (`text` point `<= 1.05`,
   some Wikidata cell `<= 0.95` beyond noise with conservative gain
   `1 - hi >= 3x` worst `text` loss).
4. **Secondary guards (§2 rule 3):** judged on point estimate per cell — no
   secondary cell (`runs`, `pattern`, `records`, `random`) exceeds `+10%`, and
   any loss in `(+5%, +10%]` requires `>= 2x` primary gain at that same thread
   count.
5. **Peak memory (§2 rule 4):** any cell with peak RSS ratio `> 1.10` requires
   `>= 5%` primary wall gain beyond noise (`point <= 0.95` and `ci95[1] < 1.00`)
   and `<= 64 MiB` absolute peak RSS growth (allocation is bounded per worker).

**Verdict:** **PROMOTE** iff both `default` and `jcc32` pass rules 1–4;
otherwise **HOLD** (reporting every failing cell and rule).

## Contract and safety verification

On the rebased candidate `792b492424e7a0fdddfa8a9537839fb631deefc4` against
`7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b`:
* `cargo clippy --all-targets --features par-fused,worker-kernel-stack,split-flatq,retained-ranks -- -D warnings`: PASS (0 warnings).
* `cargo test --lib --features par-fused,worker-kernel-stack,split-flatq,retained-ranks -- retained`: 6/6 PASS.
* `python3 -B research/retained-rank-transfer/checks/mutate.py`: 4/4 B5 mutations killed.
* Exact byte, block-count, `!fallback`, and digest parity verified on all 5 tracked corpora (`text`, `runs`, `pattern`, `records`, `random`) between `7adb4a0d8` and `792b49242`.
* `just validate-bench-retained-rank-breadth-i9`: validates plan schema, file digests, pin consistency, policy decision boundaries, and `ab validate run` on both batches.
