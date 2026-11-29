# `input-window-rss-trim`: i9-10900K C6 adoption run against its master merge base (registration)

*Frozen 29 November 2026, before any workstation data, under the claim [`input-window-rss-trim`](../../../frontier/claims/input-window-rss-trim.toml) (PR #1660). This is a C6 adoption registration (RULES C6; `CLAUDE.md`). It decides whether PR #1660's compressed input-window trim merges into the default decoder, so one independent review by an agent other than this registration's author is required before `ready/bench-input-window-rss-trim` is set and queued. C2 is never relaxed after the data is seen.*

## 1. What is compared

- **Control (`BASE`):** `8904c6a975ea277feaafdbc34109408e7a56fb41`, PR #1660's master merge base (v0.5.20 plus changelog; zero decoder changes landed on master between `8904c6a9` and `f883e955`). Input window constants: `CHUNK = 4 << 20` (4 MiB), `COMPACT = 4 << 20` (4 MiB), `LOOKAHEAD = 2 << 20` (2 MiB), draining only when `drop_n >= COMPACT`.
- **Candidate (`HEAD`):** the ready-tagged commit of PR #1660 (`build/input-window-rss-trim-v2`). Under every decoder/harness path (`src/`, `Cargo.toml`, `Cargo.lock`, `build.rs`, `examples/`, `benches/`), it differs from `BASE` in exactly four files (commit `7997b311`, cherry-picked unchanged from preserved prototype `d72a1b96`):
  - `src/read.rs`: `CHUNK = 512 << 10`, `COMPACT = 512 << 10`; O(1)-amortised pre-growth drain in `ReadSource::view` (`drop_n >= COMPACT || (drop_n > 0 && drop_n >= self.buf.len() / 4 && self.buf.len() + CHUNK > self.buf.capacity())`).
  - `src/parallel.rs`: `COMPACT = 512 << 10`; matching O(1)-amortised pre-growth drain in `ChannelSource::view` (`drop_n >= COMPACT || (drop_n > 0 && drop_n >= self.buf.len() / 4 && self.buf.len() + chunk.len() > self.buf.capacity())`).
  - `src/stream.rs`: `LOOKAHEAD = 1 << 20` (auto-doubling up to `MAX_ITEM = 64 MiB` unchanged).
  - `src/trace.rs`: `LOOKAHEAD = 1 << 20`, `CHUNK = 512 << 10` footprint constants synced.
  - Zero new `unsafe`; zero `src/runs.rs` changes.
- **Source isolation (VOID if violated):** `bench/input_window_rss_trim.py` refuses to run unless the working tree has no tracked changes, `BASE` is an ancestor of `HEAD` (on non-shallow checkouts; on `--depth 1` checkouts `BASE` is fetched at depth 1 and `shallow`/`ancestry_checked` are recorded in `provenance.json`), the diff under `("src", "Cargo.toml", "Cargo.lock", "build.rs", "examples", "benches")` is exactly `("src/parallel.rs", "src/read.rs", "src/stream.rs", "src/trace.rs")`, and the source constants match `BASE` (`4 MiB / 4 MiB / 2 MiB`) and `HEAD` (`512 KiB / 512 KiB / 1 MiB`). The control is built from a detached `git worktree` at `BASE`, the candidate from `HEAD` itself.

## 2. Correctness, safety and identity (VOID if any fails; never STOP)

- **Before this run:** PR #1660 head `964a09a7` passed all CI checks including `rust`, `fuzz-smoke`, `python (3.10..3.15)`, `linux`/`macos`/`windows`, `no-ai-attribution`, `check`, and `pre-commit.ci`, plus local Gate 1 (fmt, 3-matrix clippy `-D warnings`, unit + integration tests, 560/560 C `libbzip2` SHA-256 parity) and Gate 2 (4-vCPU VM, `n = 10`, base & JCC-32B: wikidata-x4 1W RSS 0.470x / 0.448x, 8W RSS 0.667x / 0.663x, 0/28 CPU regressions; `docs/notebook/2026-11-29-input-window-rss-trim-gates-1-2.md`). An independent code review of `7997b311` verified zero new `unsafe`, O(1)-amortised drain bounds (<= 3 bytes moved per byte consumed), and all 4 new unit tests.
- **On the workstation, the run is VOID if any of these fails:**
  - **Exact output:** untimed `AB_SHA256=1` `ab child` on every cell in both arms matches C `libbzip2` byte length and SHA-256 before timing; every timed sample checks exact size and 64-bit hash with empty `err`.
  - **Distinct binaries & source identity:** `base_ab` and `cand_ab` have different SHA-256 digests (`binaries.json`), and `check_source()` confirms the exact 4-file decoder diff and constant transition (`identity.json`).
  - **Prerequisites:** physical i9-10900K with unrestricted 10C/20T CPU affinity and unlimited cgroup `cpu_quota`; Rust `1.99.1`; no ambient `RUSTFLAGS` / `CARGO_BUILD_RUSTFLAGS` / `CARGO_ENCODED_RUSTFLAGS` (baseline x86-64); clean tracked tree; complete grid with no missing or duplicate rows.

## 3. Grid and arms

- **Pairing:** `ab run --arms <arm>,<arm>@<cand>`, `16 paired rounds` per cell (fresh process per sample), `arm_order` rotated each round (each arm goes first in 8 rounds), `2 s` settle (per i9 clock-modes evidence `d5658cfb`), `100 ms` prespin, `max_busy = 1.5`, `--pin` on core 0's first CPU, `--machine-state`.
- **Wikidata x4** (`0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`, primary):
  - `1W` (`k = 1`, `mibz2-workers-lazy`): parallel 1-worker path (`ChannelSource` + feeder `CHUNK`), matching Gate 2 and the claim's `1W` bar.
  - `1T-seq` (`k = 1`, `mibz2`): production sequential `BzReader::new` (`ReadSource`), directly guarding `src/read.rs`'s `ReadSource::view` changes on the i9.
  - `6W, 8W, 10W, 12W` (`k = 6, 8, 10, 12`, `mibz2`): production `BzReader::parallel` (`ChannelSource` + feeder).
- **6 guard corpora (`ab gen` scale 4):** `text` (primary), plus `records`, `random`, `runs`, `pattern`, `onebyte` (secondary), each at `1W` (`k = 1`, `mibz2-workers-lazy`) and `8W` (`k = 8`, `mibz2`).
- **Size and cost:** `18` cells, `576` timed processes, roughly `24–27 minutes` on the i9-10900K plus two release builds (under the 30-minute threshold of `PERFORMANCE-POLICY.md` §4a).
- **Prediction (diagnostic, not gating):** wikidata `1W` RSS ~`0.40–0.48x` (-18 to -22 MiB), `8W` RSS ~`0.65–0.72x` (-18 to -21 MiB), `1T-seq` RSS ~`0.55–0.75x`, guards `text`/`records`/`random` `-10%..-40%`, `pattern` ~`1.00x`; wall ratios within ±1% across all 18 cells.

## 4. Decision rule (frozen before data; C2 never relaxed)

For each cell, `wall_ratio` and `[wall_lo, wall_hi]` are the paired geometric-mean `cand / base` wall ratio and its 95% Student-t interval (`mtf_fold.paired_ratio_ci`); `rss_ratio` is the paired median `median(cand_rss / base_rss)`, and `[rss_lo, rss_hi]` is the paired geometric-mean 95% Student-t interval for `rss_kb`.

The verdict is **PASS** iff all five clauses hold, **RERUN** if only clause 4a fails, otherwise **STOP** (and **VOID** on any §2 failure):

1. **Wikidata 1W RSS gain:** `wikidata/1` (`mibz2-workers-lazy`) has paired median peak RSS ratio `<= 0.550` AND 95% t-interval upper bound `< 0.900` (claim stop_test clause 3 + `PERFORMANCE-POLICY.md` §2 memory-gain rule 1).
2. **Wikidata 8W RSS gain:** `wikidata/8` (`mibz2`) has paired median peak RSS ratio `<= 0.750` AND 95% t-interval upper bound `< 0.900` (claim stop_test clause 3 + `PERFORMANCE-POLICY.md` §2 memory-gain rule 1).
3. **No RSS regression on any cell:** every cell of all 18 has paired median peak RSS ratio `<= 1.050`.
4. **No wall regression** (amended by the C6 review before any data, §7):
   - **4a, primary cells** (`wikidata` at `1W`, `1T-seq`, `6W`, `8W`, `10W`, `12W`; `text` at `1W` and `8W`): `wall_ci95[0] <= 1.000`, no primary slower beyond noise (`PERFORMANCE-POLICY.md` §2 memory-gain rule 2).
   - **4b, secondary cells** (`records`, `random`, `runs`, `pattern`, `onebyte` at `1W` and `8W`): `wall_ci95[0] <= 1.020` (verbatim from claim stop_test clause 3).
   - **The policy's single re-run:** a run whose only failures are under 4a is **RERUN**, not STOP (`PERFORMANCE-POLICY.md` §2: "Only a flagged primary regression gets one re-run; if it shows again, it stands"). The recipe is then run once more, unchanged, as a deliberate repeat recorded in a delta, and that second bundle alone decides: PASS or STOP as above, with a RERUN on it read as STOP.
5. **Bounded secondary wall loss (`PERFORMANCE-POLICY.md` §2 rule 3):** no secondary cell (`records`, `random`, `runs`, `pattern`, `onebyte` at `1W` or `8W`) has point `wall_ratio > 1.050` (a memory-only gain claims no wall speedup to trade against a 5–10% secondary slowdown; secondary point losses up to `1.050` with `wall_ci95[0] <= 1.020` are accepted and listed).

*C6 policy note (resolved by the review, §7):* the author's draft applied the claim's `1.020` ceiling to every cell, against `PERFORMANCE-POLICY.md` §2 memory-gain rule 2's `wall_ci95[0] <= 1.000` on primary cells, and asked the reviewer to decide. The review requires the policy's rule on primary cells (4a) with the policy's own single re-run, and keeps `1.020` on secondary cells (4b). Primary cells with `wall_ci95[0] > 1.000` are still listed in `primary_slower_beyond_noise`.

Position-stratified wall CIs, bootstrap median CIs, and `cycles_per_ref` are recorded per cell as diagnostics and gate nothing.

## 5. What each outcome does

- **PASS:** PR #1660 merges into `master` under the normal exact-head merge gates (green CI, `coord.py head-sha`, `expectedHeadSha`, no AI attribution) with a verdict delta updating `frontier/surface.tsv` and `frontier/ledger.tsv`; because it changes the default path, the next release's `RELEASING.md` §3.5 i9 gate covers it.
- **RERUN:** run the recipe once more at the same tagged commit (a deliberate repeat, said in a delta); that bundle decides, a RERUN on it being read as STOP.
- **STOP:** PR #1660 is closed unmerged (preserving the branch and ready tag), and a scoped dead-end row is recorded in `frontier/dead-ends.tsv` naming this registration and the evidence digest. This parameter set is never rerun unchanged.
- **VOID:** fix the named prerequisite, re-pin and re-tag if needed, and rerun with a delta explaining the void.

## 6. Why cheaper evidence won't do (§4a)

Gate 2 on the 4-vCPU Xeon VM already proved the peak RSS reduction (`0.470x` at 1W, `0.667x` at 8W) and parity, but its CPU confidence intervals are ±5–10% on small corpora and it cannot measure 6–12-worker parallel contention or target-machine page-fault/allocator wall cost. Only a paired physical i9-10900K run settles wall-time neutrality across 1/6/8/10/12 threads and validates the 8–12W RSS reduction on the target machine.

## 7. C6 review (29 November 2026, before any workstation data)

*Reviewer: a Claude Code session, a different agent from this registration's author (antigravity). Delta `frontier/deltas/2026-11-29-input-window-rss-trim-c6-review.md`.*

- **Verdict: PROCEED, with clause 4 amended as above.** Everything else stands as the author froze it.
- **Control:** `8904c6a9` is PR #1660's merge base with `origin/master` (`064c7aa1` at review), and no file under `src/`, `Cargo.*`, `build.rs`, `examples/` or `benches/` changed on master since, so the comparison is against what master ships.
- **Harness against text:** cells, rounds (16), arm rotation, settle (2 s), pinning and `max_busy` match §3; `ab child mibz2 1` is `BzReader::new` (`examples/ab.rs`), so `wikidata/1-seq` exercises `ReadSource`; clauses 1-3 and 5 are implemented as written, including the policy's `rss_ci95[1] < 0.900`.
- **Clause 4:** a memory-only change has no speed gain to trade against a primary slowdown, and Louis's rule for memory gains is "no perf regression". Accepting up to `+2%` beyond noise on `wikidata` would be a merge outside the policy, with no reason given beyond the claim's own wording. Tightening before data is not a relaxation (C2). Eight primary cells at 95% each would, under a true null, flag at least one about one run in seven to one in five; the policy's single re-run is what keeps that from killing a real memory gain on noise, so it is encoded as RERUN rather than left to judgement after the data.
- **Checks run by the reviewer:** `python3 bench/test_input_window_rss_trim.py` (14 tests, including the RERUN, combined-miss and clause-4b cases); `python3 bench/input_window_rss_trim.py run --smoke` end to end on the 4-vCPU VM (both release builds, libbzip2 parity on every smoke cell, timing and scoring; its verdict decides nothing).
