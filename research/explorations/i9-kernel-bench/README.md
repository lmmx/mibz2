# `i9-kernel-bench`: fast standing cooperative copied-kernel loop on the i9

*Claim `i9-kernel-bench` (owner direction, 19 December 2026). Research tooling only: no `src/` changes, no production acceptance verdicts.*

## What it does

One standing cooperative recipe (`bench/cooperative/bench-i9-kernel-bench.json`, registered once in `bench/workstation-queue.txt` as `bench-i9-kernel-bench master expect=10m`) executes a short i9 batch (target < 10 minutes) over one or more copied-kernel harnesses (`elim-screen`, `spell-screen`, etc.):

1. **Builds** each target crate from its pinned branch/SHA in both `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`).
2. **Checks exactness** on all 233 Open Wikidata blocks (`corpora/wikidata.bz2`, SHA-256 `82f65ace...`) against the verbatim copy before timing; any mismatch aborts the batch.
3. **Times interleaved, rotated paired medians** against the verbatim copy in both builds (`rounds_per_batch = 15`).
4. **Reads per-variant hardware counters** (cycles, instructions, IPC, branch misses, Top-Down L1) via runtime PMU discovery (`research/explorations/stage-counters-i9/discover_pmu.py`, never gated by CPU model name) and `perf stat --delay=-1 --control fifo:CTL,ACK` so dump loading, warmup, and teardown are excluded.

Input dumps (`elim.dump`, `prog.dump`, `tour.dump`) are cached under `${XDG_CACHE_HOME:-~/.cache}/mibz2/kernel-bench/<corpus_sha12>/` so subsequent batches skip capture and run in ~1–3 minutes.

## Running a new batch (one line per variant, no new recipe or review)

1. Edit `bench/cooperative/bench-i9-kernel-bench.json`:
   - State the batch's frozen `question` and `decision_rule` before running (enforced by `validate_kernel_bench`).
   - Update `targets` (set `branch`, exact 40-hex `pin`, `crate`, and add/remove a variant — one line in `variants`).
2. Commit on `master` (or merge a tiny config commit).
3. Signal the standing recipe under the standing queue authorisation (`frontier/OPERATIONS.md`):
   ```sh
   gh workflow run run-signal.yml -f signal=ready -f recipe=bench-i9-kernel-bench -f sha=<40-hex-master-commit>
   ```
4. Read back the archived bundle from `origin/evidence`:
   ```sh
   python3 bench/kernel_bench/score.py <bundle.tar.gz>
   ```

## Validation batch (frozen before i9 execution)

- **Question:** Do the VM copied-kernel wins on Open Narrow elimination (`A, B, V1, V3, V6` from `research/elimination-chain` @ `d06cfb99a13c`) and `hot-loop-chain-spelling` keepers (`P6, P7` vs `P0`; `T5` vs `T0` from `master` @ `6282379f327a`) transfer to the i9-10900K in both `default` and `jcc32` builds, and what do per-variant hardware counters (cycles, instructions, IPC, Top-Down L1) show on the i9?
- **Decision rule:** Every variant must pass byte/state exactness on all 233 Open Wikidata blocks in both builds before timing. A variant confirms on i9 if its paired median ratio vs the verbatim baseline is `<= 0.90` in both `default` and `jcc32` builds and its cycles ratio tracks the wall gain; report all i9 medians and HW counters against the VM screen numbers.

### VM reference numbers (15 interleaved rotated rounds, 233 Open Wikidata blocks)

| Target / Track | Variant | VM `default` med ms (paired vs base) | VM `jcc32` med ms (paired vs base) | Source |
|---|---|---:|---:|---|
| `elim-chain` | `A` | 59.19 (1.0000) | 53.56 (1.0000) | `research/elimination-chain` |
| `elim-chain` | `B` | 50.28 (0.8518) | 47.81 (0.8905) | `research/elimination-chain` |
| `elim-chain` | `V1` | 43.38 (0.7304) | 41.11 (0.7674) | `research/elimination-chain` |
| `elim-chain` | `V3` | 41.09 (0.6891) | 37.99 (0.7108) | `research/elimination-chain` |
| `elim-chain` | `V6` | 41.66 (0.7011) | 38.65 (0.7232) | `research/elimination-chain` |
| `spell-chain` (P) | `P0` | 98.45 (1.0000) | 86.97 (1.0000) | `hot-loop-chain-spelling` (#3721) |
| `spell-chain` (P) | `P6` | 80.10 (0.8139) | 74.52 (0.8570) | `hot-loop-chain-spelling` (#3721) |
| `spell-chain` (P) | `P7` | 82.07 (0.8313) | 76.41 (0.8776) | `hot-loop-chain-spelling` (#3721) |
| `spell-chain` (T) | `T0` | 92.61 (1.0000) | 84.99 (1.0000) | `hot-loop-chain-spelling` (#3721) |
| `spell-chain` (T) | `T5` | 79.16 (0.8550) | 75.08 (0.8831) | `hot-loop-chain-spelling` (#3721) |

*(i9 results will be appended here once the validation batch bundle returns on `origin/evidence`.)*
