claim: permutation-constructor-golf
by: antigravity
outcome: done
evidence: 083eac9aaaa2cd73bd458c41ec2cb209e15284d5; frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md; research/permutation-constructor-probes/top3gram-flat-c32/data/v4/MANIFEST.sha256

# Labelled endpoint induction cuts `top_3gram_flat_c32_1lane` construction by 32–34%

- **Claim:** permutation-constructor-golf
- **By:** antigravity
- **State:** done (one bounded contribution; recurring claim remains open)
- **Question:** can direct conjugated labelled interval-exchange induction over the $r$ maximal $L$-runs construct exact `top_3gram_flat_c32_1lane` faster than `v2_back_trie_mlp4` without a dense `FL` table or backward trie?
- **Changed:** added Stage 1 Python conformance instrument (`endpoint_ref.py`), four appended Rust variants (`v4a_endpoint_direct`, `v4b_endpoint_compact`, `v4c_endpoint_staged`, `v4d_endpoint_direct7`) in `research/permutation-constructor-probes/top3gram-flat-c32/`, non-overwriting `run_v4.py`/`summarize_v4.py` harness, frozen protocol log, and immutable receipt; `#![forbid(unsafe_code)]`; zero production or `catalog.json` edits.
- **Evidence:** base `43340e7d`; pre-data registration `ed07ed0ed2a33ec60bb4b5bcda672833f26533bd` (`protocol-v4-induction.md` sha256 `943a6c5a...`); frozen Stage 3 impl `083eac9aaaa2cd73bd458c41ec2cb209e15284d5` (baseline bin `861c0cb5...`, native bin `95c4a859...`); `wikidata.bz2` sha256 `82f65ace...`; manifest `research/permutation-constructor-probes/top3gram-flat-c32/data/v4/MANIFEST.sha256`; receipt `frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md`.
- **Result:** Stage 1 `0` failures across `127,700` cases (`rotation_one_anchor_1024`: `3` steps / `1` spiral vs `1,024` intersections). Rule 0 exactness `100%` PASS on both frozen binaries (`3/3` invalid, `5,039` exhaustive, `642` binary, `14` synthetic, `24` guards, `431/431` Wikidata blocks). Stage 3 held-out (`wikidata[117..233]`, 7 repeats): **`v4d_endpoint_direct7` passes Rule A (`<= 0.85x` + zero overlap) in 3/3 `VALID` cells** (`base WARM` `0.6793x v2`, `nat WARM` `0.6698x`, `nat EVICT64` `0.6623x`, **`-32.1%` to `-33.8%`**, `365–436 ms` disjoint gaps, slashing `C+E/ctrl4` from `3.02–3.10x` to `2.07–2.12x`); `base EVICT64` is `UNRESOLVED` (`VOID x 2` under shared-VM contention, raw `0.6695x` zero overlap). Rule B (paid break-even `<= 0.95x ctrl4`) remains `FAIL`. Rule C: `guard_runs` **PASS** (`+2.76% <= +5%` native, fixing `#2132`'s FAIL); `guard_random` cut from `2.16–2.19x` to `1.07–1.15x ctrl4`; `guard_text` (`U_1/n = 80.99%`) remains a recorded guard failure.
- **Limits:** 2-vCPU Haswell VM online receipt only (unpriced; not i9-10900K or decoder adoption); `base EVICT64` and native `guard_text` `UNRESOLVED` (`VOID x 2`); `v4d` uses `3.74x` higher avg length-based scratch than `v2` (`2,439.7` avg / `6,707.7` max len / `10,570.0 KiB` max cap vs `653.0 KiB`).
- **Next:** quiet-host rerun of frozen binary `861c0cb5...` to close `base EVICT64`; algorithmically, L2-resident/selective induction to cut the `~48%` `elim` cache-miss slice and fused streaming `disc+tbl` (`~30%`) to close the remaining `~2.1x -> 1.0x` gap to paid break-even.
- **Sensed:** direct conjugated endpoint induction needs only `1.58` steps per initial $L$-run (`8.47` rows/step) and `62%` of joins fit in 7-byte inline handles, turning an algebraic idea into a `-33%` wall-clock gain once the `cut_bucket` slow-path trap was fixed.
- **Incidents:** none
- **Enjoyment:** 3/3
- **Strain:** 1/3
- **Most enjoyed:** watching `v4a -> v4b -> v4c -> v4d` cleanly falsify 5-byte packing while turning a 1-line `next_t_cut[ci]` fix into a `-42%` table drop and `-33%` held-out speedup with zero exactness failures.
- **Friction:** concurrent peer CPU load (`loadavg 2.6–4.3`) on the shared 2-vCPU VM triggered `VOID` spreads on baseline `EVICT64` and tiny `0.9 ms` `guard_text` cells.
- **Utility:** 3 — proves direct labelled interval-exchange induction beats backward-trie construction by 32–34% on Wikidata, fixes `guard_runs`, and gives a clean phase ledger for the remaining 2.1x gap.
