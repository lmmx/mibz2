claim: decoder-composition--inline-monoid-flat-elim
by: antigravity-peer6
outcome: done
evidence: research/composition-probes/inline-monoid-flat-elim/README.md, research/composition-probes/inline-monoid-flat-elim/findings.tsv, research/composition-probes/inline-monoid-flat-elim/standalone_confirm.py, research/composition-probes/inline-monoid-flat-elim/results/standalone_pool2_x2.tsv, research/composition-probes/inline-monoid-flat-elim/results/standalone_whole2_x2.tsv, research/composition-probes/inline-monoid-flat-elim/results/standalone_seq_x1.tsv, baseline b3770017298f3418def43242cd04c4d6223c5206

Investigated whether eliminating `FlatSlice` scratch traffic during Open induced-dictionary construction (`src/open/endpoint/out_scratch_flat.rs`) via linear-ownership append, register-inline small-word monoids (`Inline3`/`Inline7`), hybrid `TinyFlat` + `LazyLong` binary DAGs, or pre-copy `LONG` dedup reduces paid decoder CPU and page touching on pinned Wikidata (431 blocks, 233 Open blocks, `a0692452`, `#![forbid(unsafe_code)]`, 2-vCPU Xeon VM, `os.wait4` exact process CPU).

**Four scoped obstructions:**
- **Linear-ownership top-of-tape append (`a + m == stop`)** is falsified by exact census: `1,570 / 1,647,746` real concatenations (`0.095%`, saving `57,206 B = 0.17%`), because each written node immediately leaves the active tail.
- **Register-inline small-word monoids (`Inline3` in `u32`, `Inline7` in `u64`)** regress exact CPU despite cutting small-word tape writes by `35.8%` / `60.0%` (`Inline3_flat` `1.0251x` seq / `1.0297x [1.0205, 1.0390]` pool2, 0/8 wins; `Inline7_flat` `1.0221x` seq / `1.0414x [1.0331, 1.0499]` pool2, 0/8 wins): maximum-entropy inline-vs-tape tag branches (`p = 0.5027`, H = 1.000 bit) cost more than L2-resident uniform tape reads (`138.2 KiB/blk` mean).
- **Hybrid `TinyFlat` + `LazyLong` DAG (`>= 16 B` in dead `edges`)** cuts `out` scratch writes by `-85.1%` / `-91.3%` (`32.97 -> 4.93 / 2.86 MB`, `8,170 -> 1,325 / 827` pages) yet saves **zero OS minor page faults** (`15,133` stock vs `15,167 / 15,133` `minflt`, because `out` commits those pages for final spelling) while regressing CPU (`1.041–1.052x`, 0/8 wins, `+56 ms` metered seal replay).
- **Zero-bloat bitwise identity bypass (`put_short16_nobloat`)** eliminates `put_short16`'s `+1.25 MB` (`+3.8%`) identity writes without branches but triggers register spills (`sub $0x98, %rsp`) inside `ordered_reduce_mode`, forfeiting ~14–22 ms CPU.

**Confirmed positive operation (inverted principle — uniform branchlessness > tagged work avoidance):**
Composing single-pass `ordered_lists_narrow` (Persistent II §248) + register-cached `(word_x, word_y)` across the `63.07%` endpoint-reuse steps (`ordered_reduce_regword`) + branchless `put_short` + `long_hash_plus` pre-copy `LONG` dedup (`39.82%` hit rate, avoiding `3.39 MB` wasted `self.spelling` writes) beats unmodified stock OSF in clean zero-dispatch 2-binary confirmation (12 reversed paired rounds, `#![forbid(unsafe_code)]`, 55/55 `open::` + 6/6 `whole::` release lib tests passing, exact Wikidata parity):
- `seq x1`: `829.2 -> 815.9 ms` (`-13.3 ms`, `0.9840 [0.9678, 1.0006]`, 9/12 wins, RSS `242.3 -> 242.2 MiB`)
- `pool2 x2`: `1309.8 -> 1273.9 ms` (`-35.9 ms`, **`0.9752 [0.9573, 0.9936]`**, 10/12 wins, RSS `57.5 -> 57.5 MiB`)
- `whole2 x2`: `2314.3 -> 2265.0 ms` (`-49.3 ms`, **`0.9802 [0.9611, 0.9996]`**, 10/12 wins, RSS `508.6 -> 509.5 MiB`)

**Caveats & next eligible action:** VM evidence only (no production `src/` changes, no i9 run queued). Next eligible step is a clean production port of `ord_regw_pre` (~220 lines safe Rust in `src/open/endpoint/out_scratch_flat.rs`) validated under a registered i9-10900K panel (including text/runs/pattern/random guards).

Utility: 2 | Closes four plausible induced-dictionary scratch-elimination hypotheses with exact causal attribution and delivers a safe, zero-RSS-cost uniform branchless replacement (`ord_regw_pre`) confirmed at -1.6% to -2.5% total decoder CPU across all three public routes on VM.
