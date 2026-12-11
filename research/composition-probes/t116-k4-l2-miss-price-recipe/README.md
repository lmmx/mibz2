# Physical K=4 Open walk L2-miss price `a` on the i9-10900K

What is the physical i9-10900K exposed per-L2-miss walk price

$$a = \frac{S}{M_{\mathrm{L2}}} \cdot \frac{I}{C - S}$$

on shipped four-lane (`K = 4`) Open, measured single-core on logical CPU 2 with caller-inclusive walk attribution? This is a mechanism measurement (`decoder-composition--t116-k4-l2-miss-price-recipe`, responding to Seat A's Support offer `t116-a-k4` at `49ceb832091b`). It modifies no production decoder code and changes no production default.

## Decision informed

- **T120 piece-coded edges** (PR #3034, `research/composition-probes/t120-piece-coded-edges/README.md`): `piece_ip_avx2` costs `98.57` Ir/DLmr (`105.90` Ir/DL_total) and `piece_h7_avx2` costs `117.18` Ir/DLmr (`129.71` Ir/DL_total) on the 233 Wikidata blocks. Measuring `a` decides whether to port `piece_ip_avx2` / `piece_h7_avx2` to Rust M2 (`a` above ~105–130 Ir-equivalents) or close T120 (well below ~95).
- **T124 2+1 sweep** (PR #3012): costs `241.66` Ir per avoided fill on the 6 admitted blocks; measuring `a` decides whether that break-even can pay.

## Why `t116-i9-stage3` missed `a` (verified on `origin/evidence` `5a3fe64280fb`)

In the returned `t116-i9-stage3` bundle (`t116-i9-stage3/run-20261211T101532Z.tar.gz`, PR #3035), unprofiled wall established the lane-width STOP (`8/4` SLOWER by `1.00739`, fresh `16/8` SLOWER by `1.00372`; keep `K = 4`), while PMU collection stopped at `pmu-qualification-error.json`: `{"error": "no encoding for l1d_pend_miss.pending"}`.

Inspecting `perf-list-details.txt` from that exact i9-10900K bundle (`perf version 6.8.12`, Linux `6.8.0-57-generic`, GenuineIntel `06-A5`) shows why:

1. `perf 6.8.12` prints all 562 Comet Lake / Skylake core architectural events under `default_core/event=...,umask=.../`, not `cpu/event=.../` (`562` `default_core/event=` entries vs `15` `cpu/event=` entries). `t116-i9-stage3-recipe/capture.py` matched only `cpu/([^/\n]+)/` and failed on the very first programmable event (`l1d_pend_miss.pending`).
2. `l1d_pend_miss.pending`, `l1d_pend_miss.pending_cycles`, `l1d_pend_miss.fb_full`, and `uops_issued.any` are not needed for `a`, and `K = 8` / `K = 16` are already closed by #3035.
3. All five programmable events needed for `a` and its L3 diagnostic breakdown are present in `perf-list-details.txt` under `default_core/` with exact encodings verified in `cells-step-counters` (`origin/evidence` `79cf7901` on the same i9-10900K, 100.0% enabled):
   - `cycle_activity.stalls_l2_miss`: `default_core/event=0xa3,cmask=0x5,umask=0x5/` (`0x50005a3`)
   - `mem_load_retired.l2_miss`: `default_core/event=0xd1,umask=0x10/` (`0x10d1`)
   - `cycle_activity.stalls_l3_miss`: `default_core/event=0xa3,cmask=0x6,umask=0x6/` (`0x60006a3`)
   - `mem_load_retired.l3_hit`: `default_core/event=0xd1,umask=0x4/` (`0x04d1`)
   - `mem_load_retired.l3_miss`: `default_core/event=0xd1,umask=0x20/` (`0x20d1`)

This recipe omits `l1d_pend_miss.*` and `uops_issued.any`, fixes the `perf list --details` parser to accept `(?:default_core|cpu)/` bounded to each event's own block, and lowers the sampling rate to ~20 kHz (`-m 64M`, 8 passes/run) to avoid PMI overhead (`[0.95, 1.05]` gate) and ring-buffer loss/throttling.

## Registration

| Item | Frozen value |
| --- | --- |
| Investigation | `decoder-composition--t116-k4-l2-miss-price-recipe` |
| Recipe | `bench-t116-k4-l2-miss-price` on `research/t116-k4-l2-miss-price-recipe` |
| Library and inputs | `5e7ef854e5ee867ba528fe1b2de62c2e80cdb54b` (unpatched shipped `K = 4`) and `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a` |
| Callgrind anchor | `835e2a1e95ae44bf57f4985b070a4ce179675c51` (#3010 / #3018): K=4 inclusive walk `Ir = 843,205,123` / pass, `DLmr = 12,498,204` / pass |
| Scope procedure | `#3018` (`perf_scope.py` and `scope_audit.py` reused unchanged) |
| Work | 12 hashed Wikidata windows (`w00..w11`), 431 complete blocks / pass (`209,700,196` bytes / pass). Parity check runs 1 pass against Plain (`FNV1a 7e03818a3b10adaa`, `fold ea01be46014b9a05`). Every measured driver runs **8 passes** (`1,677,601,568` bytes, `fold b2b40049a4a3d69e`, ~2.0 s unprofiled on i9 CPU 2). |
| Regime | GenuineIntel `06-A5` i9-10900K, pinned to logical CPU 2; `no_turbo`, `governor`, `siblings` verified constant per round; `frequency_khz` and `coretemp` package `temp_c` logged per round. |
| Schedule | 12 rounds (`seed = 116004`), independently shuffling `wall`, `stat_primary`, `stat_l3`, and the 6 single-event `perf record` captures (`cycles`, `instructions`, `stalls_l2`, `l2_miss`, plus diagnostic `stalls_l3`, `l3_miss`). |
| Sampling | One pre-round K=4 calibration (`perf stat`) sets constant period `val // 40_000` (~20 kHz over ~2.0 s; period floor 100 on diagnostic L3 events), `-m 64M` ring buffer, `--call-graph dwarf,2048`, 3 GiB `RLIMIT_FSIZE`, 180 s per-command cap. |
| Budget | One attempt, expected ~8–10 min (`expect=20m`), 20 min PMU cap, 30 min shell hard timeout. No same-pin retry. |
| Runner | Ordinary atomic `just` runner (`bench-t116-k4-l2-miss-price` via `physical.sh` + `bench/bundle.sh`). Per `bench/cooperative/LIFECYCLE.md`, schema-2 cooperative plans (`bench/cooperative.py`) support only `ab run` (`measure`) or fixed-stdout ABBA `commands` and have no PMU callback; at `expect=20m` this recipe is shorter than a single 30-min cooperative batch. |
| Queue claim | Separate `frontier/claims/t116-k4-l2-miss-price-queue.toml` (`status = "idea"`), queued only after independent exact-head review and green CI. |

## PMU groups, scopes, and qualification gates

- **Strong pinned `perf stat` groups (`:uD`, 100% concurrent scheduling required):**
  - `primary`: `{cycles, instructions, stalls_l2, l2_miss}:uD` (2 programmable + 2 fixed).
  - `l3_diag`: `{cycles, instructions, stalls_l3, l3_hit, l3_miss}:uD` (3 programmable + 2 fixed).
- **Single-event `perf record` (`-e <event>:uD -c <period> -m 64M --sample-cpu -P --call-graph dwarf,2048`):**
  - Core (gating `a`): `cycles`, `instructions`, `stalls_l2`, `l2_miss`.
  - Diagnostic (never gates `a`): `stalls_l3`, `l3_miss`.
  - Raw `PERFILE2` header checked for exact `(type, config)`, constant `sample_period`, `pinned`, `exclude_kernel`, `!exclude_user`, `!freq`, positive `SAMPLE` (9) count matching `perf script` readback, and zero `LOST` (2), `THROTTLE` (5), `UNTHROTTLE` (6), `LOST_SAMPLES` (13). Driver Build ID checked via `perf buildid-list --with-hits`. Round 0 `instructions` raw `perf.data` retained beside the output directory (SHA-256 recorded).
- **Separate scope attribution (reusing `#3018`'s `perf_scope.py` and `scope_audit.py`):**
  - `inclusive` (witnessed `Walk::run::<j>` anywhere in user ancestry) — primary scope for `a`.
  - `flat` (leaf IP in `Walk::run::<j>` or `spill_word`/`flush_full_chunk`/`start`) — diagnostic only, never substituted for `inclusive`.
  - `unresolved` (truncated/unknown ancestry) — retained separately and propagated into exact worst-case monotonicity bounds `[a_attr_lo, a_attr_hi]` over `[W, W + U]`.
  - `total` (`perf stat` whole process) — cross-check only, never substituted for walk.
- **Prospective core qualification gates (all four core events must pass):**
  1. All 12 rounds complete with `samples["walk"] >= 5,000` per round and `sum(samples["walk"]) >= 100,000` pooled.
  2. `unresolved / walk <= 0.005` in every round.
  3. Median `profiled_wall / unprofiled_wall` in `[0.95, 1.05]`.
  4. Median `perf_record_all / stat_primary` in `[0.95, 1.05]` (direct whole-process agreement between sampling and unmultiplexed `perf stat`).
  5. Single-arm K4-F0 check: pooled inclusive walk `instructions` per pass within `[0.85, 1.15]` of `#3010`'s Callgrind `843,205,123 Ir` (with `±5%` separately flagged to expose any hardware `rep movsb` / ERMS instruction-retirement delta).
  6. No complete first-half / second-half separation (`2/924` drift check) on unprofiled `wall` or per-round `a`.

## Frozen decision rule

From the 12 per-round qualified inclusive values $a_0, \dots, a_{11}$, let $[a_{\mathrm{lo}}, a_{\mathrm{hi}}]$ be the exact two-sided sign interval (`[sorted[2], sorted[9]]`, 96.14% coverage):

- **T120 (`piece_ip_avx2` 98.57–105.90, `piece_h7_avx2` 117.18–129.71):**
  - `PORT-T120-BOTH` if $a_{\mathrm{lo}} \ge 130$;
  - `PORT-T120-IP` if $105 \le a_{\mathrm{lo}} < 130$;
  - `CLOSE-T120` if $a_{\mathrm{hi}} \le 95$;
  - `BORDERLINE-T120` otherwise.
- **T124 (`sweep_21i` 241.66 Ir/fill):**
  - `T124-VIABLE` if $a_{\mathrm{lo}} \ge 242$;
  - `CLOSE-T124` if $a_{\mathrm{hi}} < 242$;
  - `BORDERLINE-T124` otherwise.
- **`WITHHELD`** if any core qualification gate or drift check fails (flat, total, and L3 diagnostics remain preserved in `score.json`).

**Scope boundary:** This is a single-core (CPU 2) measurement. If single-core `a` lands in `CLOSE-T120` or `BORDERLINE-T120` with a high L3-hit share in `l3_diagnostics`, multi-worker L3/DRAM contention at 7–9 workers can still raise contended `a`; that follow-up remains an explicit separate measurement rather than an extrapolation.

## Verification

From the repository root:

```sh
python3 -m unittest discover -s research/composition-probes/t116-k4-l2-miss-price-recipe
python3 -m unittest discover -s research/composition-probes/t116-i9-counter-qualification
python3 frontier/tools/frontier.py check
```

At readback, re-running `python3 research/composition-probes/t116-k4-l2-miss-price-recipe/score.py <bundle_dir>` must reproduce `score.json`, `rounds.csv`, and `outcome.txt` byte-for-byte.
