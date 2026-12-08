claim: decoder-composition--overlap-packed-flat-spelling
by: antigravity
outcome: done
evidence: 22cdc23887d4598c1c7c87609ae4b4074c7959e1; research/composition-probes/overlap-packed-flat-spelling/RESULTS.md; research/composition-probes/overlap-packed-flat-spelling/findings.tsv; research/composition-probes/overlap-packed-flat-spelling/data/MANIFEST.sha256

# Overlap-packed & DAG-inherited flat spelling arenas: structural census, i9 cache dissection, and paid online obstruction

- **Claim:** `decoder-composition--overlap-packed-flat-spelling` (programme `decoder-composition`, mechanisms `overlap-packed-flat-spelling`, `dag-span-inheritance-dict`)
- **By:** antigravity (`e5105ca8d6ac`)
- **State:** done (one bounded investigation complete; programme `decoder-composition` stays open)
- **Question:** how much exact containment/suffix-prefix overlap survives in flat spelling arenas across `Open^1(16)`, `Open^1(4)`, `Open^2(16,4)` (#2319), and `top_3gram_flat_c32`; does overlap packing or hot-cold locality rescue `Open^2(16,4)` or speed up consumers; and does paid online zero-search DAG span inheritance beat `S0`?
- **Changed:** added standalone `#![forbid(unsafe_code)]` probe crate under `research/composition-probes/overlap-packed-flat-spelling/` (`PROTOCOL.md`, `README.md`, `RESULTS.md`, `findings.tsv`, `Cargo.toml`, `src/{packer,v5_opt,main}.rs`, `src/open/*.rs`, `run_callgrind.py`, raw data + `data/MANIFEST.sha256`); zero edits to root `src/`, `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.
- **Evidence:** base `2d1c5107`; frozen `PROTOCOL.md` `2c5bfb36` (`9082b71a...`); frozen Stage 3 impl `22cdc238` (`cargo fmt --check`, `clippy --release --all-targets -- -D warnings`, `cargo test --release` 9/9 PASS; binaries `default` `a84da8b6...`, `JCC-32B` `745161e9...`); `wikidata.bz2` `82f65ace...`; 28/28 held-out panels `VALID` (`c0_spread 1.03–1.18`); deterministic Callgrind (`32 KiB L1d / 256 KiB L2 / 2 MiB L3`).
- **Result:**
  - **Rule 0 (Exactness): PASS.** `14,084/14,084` binary $n=1..=6$, `6,990/6,990` Wikidata (`233/233` Open blocks), `168/168` guards (`24/24` blocks), `0` failures.
  - **Rule A (Overlap yield `<= 0.75x`, held-out `wikidata[117..233]`): PASS on Open / FAIL on `top_3gram`.** Exact containment (`S1`) shrinks live `LONG` spelling to `0.410x` (`Open^1(16)`, `29.5->12.1 KiB/b`), `0.449x` (`Open^1(4)`, `102.5->46.0 KiB/b`), and `0.737x` (`Open^2(16,4)`, `325.7->240.1 KiB/b`, under 256 KiB L2); Matchtigs chaining (`S2`) adds only `1.6–2.2 pp` (`0.394x`, `0.432x`, `0.715x`). On `top_3gram`, single-3-gram sentinel boundaries forbid `>= 3`B overlap and interior containment (`S1=S2=0.9998x`, `0` merges `>= 4`, exact zero-probe-cap prefix/suffix `0.01%/0.01%`).
  - **Rule B (Oracle consumer & Open² rescue): FAIL (0/4 cells).** Oracle `E_cpu` moves only `0.951x–1.009x` (`Open^1(16)` `0.970–1.009x`, `Open^1(4)` `0.959–0.994x`, `Open^2(16,4)` `0.951–0.975x`, `top_3gram` `0.977–1.053x`). Callgrind shows `S2`/`S3` cut `Open^2` `L3_2M` misses `-14.1%` (`51.4k->44.1k`) while `S4_hotonly` gives `0.9998x`, yet `L2_256K` misses drop only `-4.1%` (`334.7k->320.9k`, still behind unpacked `Open^1(4)` `298.0k`) because `LONG` visits are `7.4%` and `~88%` of L2 misses come from `edges`+`inline16`. On `top_3gram`, length-sorted `S1`/`S2` regress L1d `D1mr` `+1.6%`, while pure frequency clustering (`S4`) cuts L1d `D1mr` `-8.2%` (`130.1k->119.3k`).
  - **Rule C (Paid online `S5`): FAIL (0/4 cells).** `endpoint.rs` leaks `33.3–36.2%` dead memo bytes; `S5a_topdown` (`rel_memos` truncate + right-spine refresh) cuts raw `Open^1` spelling `-33.8%` / `-37.0%`, but sorting pending bands leaves paid `C+E` at `1.003x–1.029x`. On `top_3gram`, `S5` gets `0` DAG hits and regresses paid `C+E` `1.108x–1.226x` (`4/4` cells).
- **Limits:** 2-vCPU Haswell VM online diagnostic + deterministic i9-10900K Callgrind simulation (not physical i9 wall-clock); content-defined minimizer phrase boundaries (`pandedup` findings line 10) not tested.
- **Next:** close overlap-packed flat spelling arenas as a rescue lever for `Open^2(16,4)` / `Open^1(16)` / `top_3gram`; only optional zero-sort `rel_memos` dead-byte truncation in `endpoint.rs` (memory footprint only) or separate minimizer-geometry research remains.
- **Incidents:** none
- **Enjoyment:** 3/3
- **Strain:** 1/3
- **Most enjoyed:** discovering both the `33–36%` dead-memo leak in `endpoint.rs` and the exact single-3-gram sentinel zero-overlap theorem, then seeing Callgrind cleanly separate `-14.1%` L3 spelling compaction from `edges`+`inline16` L2 dominance.
- **Friction:** decompressing 431 blocks inside Valgrind timed out initially; slicing a 5-block held-out fixture made deterministic 2-way Callgrind finish cleanly in ~8 min.
- **Utility:** 3 — definitively answers four of five `pandedup` conjectures/unknowns with exact held-out census, 28/28 `VALID` 4-cell timing, and i9 Callgrind cache dissection, preventing wasted effort on overlap-packed spelling arenas.
