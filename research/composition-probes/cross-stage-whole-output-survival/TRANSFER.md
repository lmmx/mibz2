# Frozen Physical i9 Qualification Protocol: Safe `B3_movups` Spelling × `#3528` Direct Placement (`bench-cross-stage-spell-direct-i9`)

**Status:** Frozen pre-data (2026-12-15)  
**Investigation:** `decoder-composition--cross-stage-whole-output-survival`  
**Cooperative recipe:** `bench/cooperative/bench-cross-stage-spell-direct-i9.json` (`purpose: "transfer-confirmation"`, no production adoption authority)

## 1. Objective & Release Coordination

Owner direction (15 December 2026, `frontier/deltas/2026-12-15-release-0-5-31-owner-priority.md`): the objective metric is the complete public `decode_parallel` call returning a fresh contiguous `838,800,784`-byte `Vec<u8>` on **Wikidata ×4** on the i9-10900K at ten unrestricted threads (`--unpinned`), charging full elapsed time (API return + full byte verification wall + CPU + peak RSS). Other corpora are correctness and regression guards.

- On the 2-vCPU VM (`README.md` §3.4), **Stage E (`#3492 B3_movups`)** — a 100%-safe (`#![forbid(unsafe_code)]`, zero new `unsafe`, zero RSS overhead) self-describing 16-byte OSF spelling improvement — delivered an additional **`-9.65%` API-time reduction** (`0.9035x`, CPU `0.9451 [0.9376, 0.9527]`, 6/6) when composed with `#3486` bounded direct placement on Wikidata ×4, with zero interference on CPU (`I_cpu = 0.9904`) and super-additive API leverage (`I_api = 0.8994`).
- **Release 0.5.31 coordination:** `release-0-5-31` (held live by PR `#3528`) carries the direct contiguous placement port on its own critical path. This screen runs **behind release work** on the workstation queue and never blocks or delays 0.5.31. Include `B3_movups` in 0.5.31 **only** if physical qualification and independent review complete in time without materially delaying 0.5.31; otherwise preserve it as the leading **0.5.32** candidate.

## 2. Exact 2×2 Factorial Arms & `#3528` Placement Semantics

Four external arms in one cooperative recipe, executed by **two cached release `ab` binaries** (`stock-ab` and `spell-ab`, sharing one Cargo `--target-dir` during compilation so dev-dependencies build once):

| Arm | Binary | `examples/ab` arm | Semantics |
|---|---|---|---|
| `stock` | `stock-ab` | `mibz2-whole` | Unmodified 0.5.30 `mibz2::decode_parallel` (parallel copy assembly) |
| `direct` | `stock-ab` | `direct` | `#3528` corrected production placement (`pool_workers_here(threads, Kernels::detect()).is_some()`, passing requested `threads` into `attempt_budget`, using measured worker counts **10/10/8/8/3** — never 9 — with whole-attempt refusal fallback to `decode_parallel`) |
| `spell` | `spell-ab` | `mibz2-whole` | `#3492 B3_movups` safe `SelfDesc16` spelling alone on shipped `decode_parallel` |
| `spell-direct` | `spell-ab` | `direct` | `#3492 B3_movups` safe spelling composed with `#3528` direct placement |

Post-API width verification (outside the API clock): at `10` unrestricted threads, both `direct` and `spell-direct` assert exact observed placement worker counts `10` (`wikidata-x4.concat`, `wikidata.bz2`), `8` (`text-x8.bz2`, `text.bz2`), and `3` (`random.bz2`). Before any timed samples on the workstation, `child.sh` executes `check-x4` on **both** `stock-ab` and `spell-ab` (asserting compressed SHA-256 `0b820d14...`, `838,800,784` output bytes, SHA-256 `02949df2...`, FNV-1a `0bb184f44d120804`, and `width == 10`).

## 3. Safety & B5 Surface

- **Stage E (`ws_b3movups.rs` + `open.rs`/`out_scratch_flat.rs`/`out_tail_tour.rs`):** 100% safe Rust (`#![forbid(unsafe_code)]` on `ws_b3movups.rs`, **zero new `unsafe`**).
- **`#3528` placement overlay (`linear.rs`, `budget.rs`, `zero.rs`, `tests.rs`):** verbatim pinned copies of `#3486` (SHA-256 verified by `transfer.py`). The sole `unsafe` surface (`zero.rs::try_zeroed`, `e6a813d1...`) already passed independent B5 review in `#3516` (`6360241562`) and `#3528` (`PASS`).

## 4. Calibrated Grid & Duration Budget

- **Grid:** `4 arms × 1 thread count (10T, --unpinned) × 5 pinned files` (`wikidata-x4.concat`, `wikidata.bz2`, `text-x8.bz2`, `text.bz2`, `random.bz2`) = **20 cells per round**.
- **Rounds:** `2 batches × 8 measured rounds + 1 warmup/batch` = `16` paired measured rounds per cell (`320` measured samples total; `180` child invocations per batch).
- **Calibrated i9-10900K timing** (from `origin/evidence` `bench-prefix-budget-placement-i9` receipts `e9ed6ca9` & `02f06ceb`: `270` invocations + `60 s` settle took `620.9 s` cached, `660.2 s` cold with 1 build -> `~2.08 s/invocation`, `~39.3 s` for 1 fat-LTO `ab` build):
  - Per-batch measurement (`180` invocations × `~2.20 s` + `60 s` settle): **`~456 s`**.
  - Batch 0 cold build (2 binaries sharing one `--target-dir` + untimed `check-x4`): **`~75–95 s`** -> **Batch 0 projected `~535–555 s`**.
  - Batch 1 cached build (`$cache` hit, `x4-ok` present): **Batch 1 projected `~456 s`**.
  - Total projected effort: **`~991–1,011 s` (~16.5–17 min)**.
- **Registered limits:** `batch_seconds = 1000` (>44% headroom over Batch 0), `budget_seconds = 2000`, `investigation_budget_seconds = 2000`, queue `expect=34m`.

## 5. Frozen Decision Rule (`score.py`)

Verified exclusively from the complete final cooperative archive (all 320 samples, exact corpus hashes, consistent `read_s + api_s + verify_s <= wall + 0.000052`, zero batch overruns, exact source carry via `score.py --carry PIN`):

1. **`SCREEN-PASS-COMBINED`:**
   - `spell-direct / direct` (incremental safe spelling on top of `#3528` direct placement) achieves **95% CI upper bound `< 1.000` on BOTH `api_s` and `wall` on Wikidata ×4 at 10T**, passes `primary_tradeoff.assess` on BOTH `api_s` and `wall` across `(wikidata-x4, wikidata, text-x8, text)` with no `owner` status, clears the random guard (`<= 1.05`, or `<= 1.06` exception / `2×` gain rule; `> 1.10` is `OWNER`), AND keeps strict zero-bloat RSS (`rss <= 1.05` and `worst Δ <= 8.0 MiB` on all 5 corpora); **AND**
   - `spell-direct / stock` clears the same focal Wikidata ×4 API+wall and guard checks with `#3486`'s bounded rule-4 memory allowance (`worst Δ <= 64 MiB`).
2. **`SCREEN-PASS-SPELL-ALONE`:** If `SCREEN-PASS-COMBINED` does not hold, `spell / stock` is checked against the **exact same full focal, primary guard, random guard, and strict RSS (`<= 1.05`, `<= 8.0 MiB`) gates**. It passes only if every single gate passes independently.
3. **`HOLD`:** Otherwise, with exact blocking gate labels printed for each route.

## 6. Validation & Replay Commands

```sh
# Dry-run compiled-child admission check (runs in CI ab-recipe-validation)
just validate-bench-cross-stage-spell-direct-i9

# Source carry verification at exact head PIN
python3 -B research/composition-probes/cross-stage-whole-output-survival/score.py --carry <PIN>

# Post-run frozen scoring of final verified archive
python3 -B research/composition-probes/cross-stage-whole-output-survival/score.py <FINAL_BUNDLE_DIR> <PIN>
```
