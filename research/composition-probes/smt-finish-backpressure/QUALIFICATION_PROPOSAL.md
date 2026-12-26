# Minimal Frozen Qualification Proposal: `10P + F_smt` (`14–20` Logical Threads)

Status: **PROPOSAL ONLY — NOT QUEUED, NOT DISPATCHED, NOT A PR.**
Scope: Distinct **14–20 logical-thread** frontier (`10` full `OpenCells` `Plan` workers + `F ∈ {6, 10}` zero-`Decoder` `Finish` helpers on otherwise-idle SMT siblings). Does **not** replace or conflate with the primary 10-worker `83.88 ms` (`10 GB/s`) objective, and does **not** resurrect full extra `OpenCells` workers (`#3296` lost at `192.89 ms`, `1.709×` RSS).

## 1. Prerequisite & Scope Boundary

- Do **not** queue ahead of active `#4104` (`ten-worker-memory-traffic-i9`) or `#4105`/`#4106` (`strip-constructor-lb64-i9`).
- Re-base the staged candidate onto the then-current `master` SHA before any future physical attempt; zero `src/` production edits until validated.
- **No CPU-model-specific production dispatch:** Production gating may use only portable signals (`available_parallelism()` and input-size/budget bounds, e.g., `T >= 14`). Explicit Linux sibling pinning (`0..9` / `10..19`) is **diagnostic only** to separate scheduler placement from microarchitectural SMT contention `(α_P, α_F)`.

## 2. Minimal Admissible Cell Matrix (One Bounded Attempt, ~18–22 min, 16 Paired Rounds)

Fresh process per child, exact SHA-256 parity vs `libbzip2` / `mibz2::decode_parallel`, both `default` and `jcc32` builds, primary corpus `wikidata-x4.bz2` (`838,800,784 B`, 1,724 blocks):

| Cell | Candidate | Threads | Mode | Backpressure | Purpose |
|---|---|---:|---|---|---|
| `ctrl` | shipped `decode_parallel` (`base`) | 10 | homo (`OpenCells=10`) | `W=40` | Exact baseline (`125.77 ms` on v0.5.38) |
| `v2_ge_6F_unpin` | `candidate_smt_v2` (`GlobalFifo`, elastic, waiter-counted) | 16 (`10P+6F`) | unpinned `all` | `W=40, B=4 MiB` | Primary portable candidate (4 solo `P` cores + 6 shared) |
| `v2_ol_10F_unpin` | `candidate_smt_v2` (`OwnerLocalSteal`, elastic, `thr=2`) | 20 (`10P+10F`) | unpinned `all` | `W=40, B=4 MiB` | Primary zero-xfer candidate (portable worker-index affinity) |
| `v2_ge_6F_pin` | same as `v2_ge_6F_unpin` | 16 (`10P+6F`) | diagnostic pin (`P=0..9`, `F=10..15`) | `W=40, B=4 MiB` | Separates `(α_P, α_F)` from Linux CFS co-location |
| `v2_ol_10F_pin` | same as `v2_ol_10F_unpin` | 20 (`10P+10F`) | diagnostic pin (`P=0..9`, `F=10..19`) | `W=40, B=4 MiB` | Measures true L2-local sibling handoff (`cross_xfer → 0`) |

**Mandatory telemetry per child:** `api_ms`, `in_api_core_ms`, `user_ms`, `sys_ms`, `minflt`, `VmHWM`, `Plan` vs `Finish` per-role CPU time (immediately pins Scenario A vs B vs C on current `master`!), `sched_getcpu()` distribution, `imc_rd/wr` bytes, `local_owner_hits`, `cross_owner_handoffs`, `steal_hits`, `peak_pending_bytes`, `condvar_wakes`.

**Dropped from `PLAN_I9.md` to shrink runtime:** drop `split_strict(6P,4F)`, `split_strict(7P,3F)`, `fused_scan`, `10P+4F`, and `10P+8F` from the first qualification screen (`global_strict 10P+4F` is dominated by `+35 ms` in replay; `10P+6F` + `10P+10F` bracket the entire `14–20T` frontier). Keep `candidate_smt_v2`'s byte-bounded `W=40, B=4 MiB` (`peak <= 4.5 MiB` vs `candidate_smt.rs`'s `13.4–22.2 MiB` open residency at unbounded `W=40`).

## 3. Guard Corpora (No Regression Gate)

Run `ctrl` vs the winning candidate (unpinned) on:
- `wikidata-x1` (431 blocks, 209.7 MB)
- `wikidata-distinct` (1,200 distinct blocks)
- `text` / `text-x8`
- `records`, `random`, `runs`, `pattern` (verifies zero regression when `Plan` dominates or when non-Program blocks trigger `shrink_pre_over`).

## 4. Frozen Decision Rule & Exact Falsifiers

From the event-driven priced replay (`sim_smt_protocol.py`, `W=40, B=4 MiB`, `c_xfer=15 µs`, `l3_lambda=0.04`, `T_serial=4.85 ms`, measured `base=125.77 ms`; calibrated `homo_10=127.10–127.35 ms`):

| Outcome | Criterion (paired geo-mean ratio vs `ctrl`, `default` & `jcc32`) | Implied SMT regime / Action |
|---|---|---|
| **PROMOTE (portable unpinned)** | `unpin` upper 95% CI **< 0.95** (`<= 119.48 ms`, ≥ 6.3 ms gain), peak RSS **≤ 1.03×**, no guard upper 95% CI **> 1.02** | Corresponds to **`η_smt >= +0.11..+0.15`** (symmetric `α <= 1.72–1.80`, or `α_P <= 1.45` with `α_F <= 1.65`) **under OS scheduling**. Advance to ordinary production review/CI. |
| **DIAGNOSTIC-ONLY (CFS-blocked)** | `pin` upper 95% CI **< 0.95**, **but** `unpin` fails (e.g., upper 95% CI `>= 0.98`) | Microarchitecture works, but unpinned Linux CFS collides two `Plan` workers on one core. Do **not** ship CPU-model pinning; only pursue portable OS-neutral scheduling (or park until scratch shrinks). |
| **SMALL GAIN / COMPOSE** | best cell upper 95% CI in **`[0.95, 0.98]`** (2–5% gain) | Hold standalone ship; re-check after `ten-worker-l3-residency` shrinks `OpenCells` (which lowers `α_P` directly). |
| **STOP (falsified)** | **both** `unpin` and `pin` have lower 95% CI **> 0.99** (`>= 124.5 ms`) | Directly measures **`η_smt <= +0.02`** (symmetric `α >= 1.96`, or severe `α_P`/`α_F` from minor page-fault traps + shared L1/L2/ROB). Close zero-`Decoder` SMT Finish-split on Comet Lake with shipped `OpenCells`. |

## 5. Honest Relation to `83.88 ms` (`10 GB/s`)

SMT Finish-split adds **zero** reduction in `Plan` instructions and **cannot** reach `83.88 ms` alone under Scenarios B (`800P/409F`) or C (`920P/289F`) unless `Plan` itself drops first (via `#4104`/`#4105`/`#4106` or `ten-worker-l3-residency`). At realistic `α_P = 1.25, α_F = 1.50` (`η_smt = +0.467`), replay predicts **`98.5–101.4 ms`** on Scenario B (a large `-24 to -27 ms` step from `125.77 ms`, still `+15–18 ms` above `83.88 ms`) — and **hypothetical fungible compute** (`14.7` core-equivalents → `87.3 ms`) overstates actual wall speedup by **`~11–14%`** because `Finish` helpers cannot execute `Plan`.
