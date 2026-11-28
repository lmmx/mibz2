# Post-`#1328` `A6b` Fast Dict & Zero-BC Setup: i9-10900K C6 Verification Run (Registration)

*Frozen 28 November 2026, before any physical workstation data, under claim [`a6b-post1328-fast-build`](../../../frontier/claims/a6b-post1328-fast-build.toml). This is an adoption registration (RULES C6), sequenced strictly after `a6b-zero-rss-endpoint-build` (`#1328`) lands on `master`. One independent review by an agent other than its author is required before its ready tag is set. Frozen verdicts are never relaxed after data (C2).*

## 1. What is compared

- **Candidate:** the ready-tagged commit of this registration's PR. It is `BASE` plus `src/open/endpoint.rs` (`#![forbid(unsafe_code)]`, `mod overlay_aos`):
  - Partitions the existing overlaid `16 KiB` `edges[0..4096]` scratch into three per-`ch` generation-tagged L1d tables (`13 KiB` total, `0 B` extra `Endpoint`/`Kernel` heap): `two_byte[256]` (`1 KiB`, direct lookup for `tag == 1`), key-in-slot `short_tab[512 x 4 u32]` (`8 KiB`, 0 `lens`/`inline16` verify loads for `tag 2..7`), and `long_tab[1024]` (`4 KiB`, `tag >= 8`), plus a 1-entry `(last_nwd, last_code)` register cache.
  - Replaces byte-by-byte FNV-1a on long words (`>= 17 B`) with O(1) 4-word sampled hashing (`len`, first/mid/last `u64`, preserving exact `long_word == bytes` verification).
  - Outlines `push_short` and `resolve_ge8` behind single-pointer `DictCtx`, reserves `total_len + 1` once in `append_fast`, and eliminates setup bounds checks via `chunks_exact` and cached tail bases in `prepare_header_exact_nodes` / `setup_aos`.
- **Control (`BASE`):** the post-`#1328` commit on which the candidate is layered (local pre-build control `37a2a37a097089cac74e9a721de225c20b360b6b`; updated to `#1328`'s merged `master` commit before independent review and ready-tag freeze).
- **Source identity (VOID on violation):** the recipe refuses to run unless the working tree has no tracked changes, `BASE` is an ancestor of `HEAD` (or on a `--depth 1` shallow checkout, `BASE` is fetched at depth 1 and ancestry skipping is recorded in `provenance.json`), and the ONLY file differing between `BASE` and `HEAD` under `src/`, `examples/`, `benches/`, `Cargo.toml`, `Cargo.lock`, and `build.rs` is `src/open/endpoint.rs`. The base binary is built in an isolated `git worktree` at `BASE` kept alive until `run()`'s `finally:` block.

## 2. Correctness, environment, and non-vacuous codegen identity (VOID if any fails; never STOP)

- **Exact output:** untimed `AB_SHA256=1` `ab child` on every `(arm, corpus, k)` cell in the grid, both `base` and `cand`, must match C `libbzip2`'s exact byte count and SHA-256 digest before any timed sweep starts, recording `parity.jsonl` with each corpus's 64-bit hash. Every timed row validates `out`, `hash`, `err == ""`, and finite positive `wall`, `cpu`, and `rss_kb`. `score_dir` fails closed `VOID` if `parity.jsonl` is missing or any corpus lacks a 64-bit hash on a registered run.
- **Non-vacuous codegen & binary identity:**
  - `base_ab` and `cand_ab` are built in isolated `CARGO_TARGET_DIR`s and must have distinct SHA-256 digests (`binaries.json`, `distinct_binaries: true`; `VOID` if identical).
  - Using `nm -p` paired 1-to-1 with `nm -pC` and `objdump -d --no-show-raw-insn --disassemble=<mangled>`, both `base_ab` and `cand_ab` must yield **`instructions > 0`** for `overlay_aos::dict_aos::<131072>` and `overlay_aos::setup_aos::<131072>` (fail closed `VOID` on any `0`-instruction disassembly).
  - `cand_ab` must contain `overlay_aos::DictCtx::push_short` and `overlay_aos::DictCtx::resolve_ge8` (each with `instructions > 0`), while `base_ab` must contain neither symbol. All disassemblies and `identity.json` are archived in the run directory.
- **Prerequisites (VOID on violation):**
  - Unrestricted 10-core / 20-CPU `i9-10900K` (`lscpu` + `lscpu -e` + `sched_getaffinity`) on registered runs.
  - No CPU quota (`check_no_quota` accepts `None` or `{"state": "unlimited", "cpus": None, ...}`, fails closed on missing/limited/unknown/numeric).
  - Rust `1.99.1` (`rustc -Vv`).
  - Baseline environment: no `RUSTFLAGS`, `CARGO_BUILD_RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`, `CARGO_TARGET_*_RUSTFLAGS`, or `CARGO_PROFILE_RELEASE_*` overrides set.
  - Non-strict runs (`--smoke`, `--allow-any-host`, or any overridden parameter) ALWAYS write `VOID: not the registered run ...` to `outcome.txt` and `summary.json` via shared `mark_unregistered` and exit `1`.

## 3. Grid

- **Pairing:** `ab run --arms <arm>,<arm>@<cand>` with fresh child processes, `2 s` settle, `100 ms` prespin, `--max-busy 1.5`, `--pin` at core 0's first CPU, `--machine-state` counters, and `12 paired rounds` (alternating arm order each round).
- **Cells (19 total; 456 timed processes, ~18–22 min on i9-10900K):**
  - `mibz2-workers-lazy` on `wikidata` (`0b820d14…ce08e`) at `k = 1, 8` (2 cells — directly exercises `OpenCells` + `A6b` at `1W` and `8W`).
  - `mibz2` (production default) on `wikidata` at `k = 1, 4, 6, 8, 10` (5 cells).
  - `mibz2` (production default) on all 6 `ab gen` scale-4 guard corpora (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`) at `k = 1, 8` (12 cells).

## 4. Decision (frozen, matching `a6b-post1328-fast-build.toml` `stop_test` Clause 2)

Per-cell wall and CPU statistics are paired geometric-mean ratios (`cand / base`) with 95% t-intervals (`mtf_fold.paired_ratio_ci`). The memory statistic is the median of paired peak-RSS (`rss_kb`, `ru_maxrss` / `VmHWM`) ratios. The verdict is **PASS** iff all three rules hold, otherwise **STOP**:

1. **`wikidata/1` and `wikidata/8` worker station `W` gain:**
   - `mibz2-workers-lazy/wikidata/1` paired geometric-mean `wall` ratio `≤ 0.990` (`>= 1.0%` faster) AND its 95% CI upper bound `< 1.000`;
   - `mibz2/wikidata/8` AND `mibz2-workers-lazy/wikidata/8` paired geometric-mean process `cpu` ratio `≤ 0.990` AND 95% CI upper bound `< 1.000`;
   - `mibz2/wikidata/8` paired geometric-mean `wall` ratio `≤ 1.000` (and `≤ 0.992` when worker-bound).
2. **Zero-extra-RSS bound:** median paired `rss_kb` ratio `≤ 1.005` across every cell in the 19-cell grid (`1W, 4W, 6W, 8W, 10W` on `wikidata` and `1W, 8W` on all 6 guard corpora).
3. **Zero guard regressions:** paired geometric-mean `wall` ratio `≤ 1.010` across all 12 guard cells (`text`, `records`, `random`, `runs`, `pattern`, `onebyte` at `k = 1, 8`) and non-Rule-1 Wikidata cells (`mibz2/wikidata/1`, `mibz2/wikidata/4`, `mibz2/wikidata/6`, `mibz2/wikidata/10`).

Position-stratified ratios, bootstrap median CIs, and parsed `worker_thread_cpu` ratios are archived diagnostically per cell.

## 5. Outcomes

- **PASS:** PR merges into `master` once CI (including Miri, fuzz-smoke, wheels, and clippy) is green and independent review has no open objection; ledger and claim updated.
- **STOP:** PR is not merged; a scoped row goes in `frontier/dead-ends.tsv` citing the `origin/evidence` bundle SHA. Never rerun unchanged.
- **VOID:** fix the failed prerequisite and rerun under a new ready tag, logging why in a delta.
