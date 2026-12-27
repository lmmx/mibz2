# Evidence log · 2026-12-27 UTC

| Time | Evidence |
|---|---|
| 09:37–10:19 | Pinned b1ae85b5 and the superseding [Anneal receipt](CHECKPOINTS.md#anneal). Matched 21,590 retained sets and 72,818 marked reads. Lean checked the weighted path, common cut, retained mark and FIFO. |
| 10:21–11:08 | Rebuilt the [six reference families](CHECKPOINTS.md#published-reference-modules) by SHA. Joined their item, inversion, checksum and stream interfaces without editing their branches. |
| 11:09–11:55 | Found [eight error-kind differences](comparison.tsv) in 1,577 observations and no byte differences. Checked 476 more table cases. A [60-byte stream](compact.py) has a separately valid block inside the outer payload. |
| 11:56–12:12 | Separated range and whole errors, per-call and drained readers, and equal-gap identities. A gap swap changes the first of 213 output bytes. |
| 12:13–12:35 | Proved [labelled Open](Marked.lean), the [cyclic preimage criterion](Cycles.lean) and equal [mirror slots](Mirror.lean). Checked all 26 primary indices on the three balanced nonimage witnesses. |
| 12:36–12:46 | Derived [placement and clean retry](PlanCheck.lean) and the [canonical payload grammar](PayloadCheck.lean). No body parser reconciles the whole-input truncation policies at byte 15. |
| 12:47 onward | Rebuilt from detached 4adfa051. Cross-checked the [35-node graph](GRAPH.md#full-theorem-dependencies) and the pinned inventories. Detailed replay and remote receipts follow. |

<details>
<summary>Time-stamped observations, commands and checkpoint IDs</summary>

- 09:37 · Pinned origin/master b1ae85b5fc506e857441ca9871f6a59bf9b482ae (crate 0.5.38). Independent audit only. Frontend hold 3795cea1 records an intention, no proof. I use read-only snapshots of other work.
- 09:40 · Generated small streams directly from chosen columns. Python bz2 and both Rust whole-input APIs decode AB at origin 0 to AA. Rust decode_blocks accepts the nested block at [950,1126) as A inside a 27-byte-output stream. Different five-byte results share c9421a8c.
- 09:42 · Built LeanBwt on Lean 4.37.1 with pinned dependencies. Audit.any_sort and Audit.ranked checked with only propext, Classical.choice and Quot.sound. Compared the external 18-body Anneal receipt c0ead177 and mirror. No MIR replay attempted.
- 09:43 · First push verified at 099b6fcc49e23708300118fb79e9cd19519ad48c.
- 09:45 · Independent open-complement model agreed on 21,590 binary column/mask pairs and 72,818 marked reads. First wrong join and LIFO discrepancies at n=3. Twenty targeted shipped tests passed.
- 09:48 · Weighted excursion proof checked including empty terminal words. 602 blocks from all binary column/origin pairs through n=6 with complete RLE1 matched in a single stream. Forty unfinished cases excluded from this success test. Direct placement left 41 hex on refusal for two blocks at capacity one. Forced retry returned 4142.
- 09:49 · Verified the pinned receipt against the trial Rust source and all eight local Lean files named in receipt.py. No research/lean-bzip2-* remote checkpoint at this check.
- 09:50 · Second push verified at d883e4686405261db2917b61d30986f84f729ff3.
- 09:53–09:57 · Rebuilt the separate decoder-algebra path. SettlementBridge checks its two RLE specifications agree, reduces program to the walk and checksum, proves ordered success and first failure, and repairs the image gaps attributed to witnessL2. This broadens the post-Huffman boundary beyond the stage pages.
- 09:58–09:59 · Audit.exactCut, band and open_read checked. Common prefix boundaries suffice for exact cut. The three initial row equations and scatter suffice for byte readout, including empty terminals. No single-cycle assumption.
- 10:01 · Added threshold-16 reversal and compared 34 fixtures via libbz2 1.0.8 directly and Python bz2 plus Rust decode, parallel(2), Plain, Segmented, Cells and ForcedOpenCells. The six Rust API results agreed, including error kinds. A kernel selection still permits internal refusal.
- 10:03 · Third push verified at dee1f24c1982929a3930fcea22bb87430898145f. Added BA raw-flip separator (35 named fixtures total) and exercised all 40 unfinished cases, not just the successful fold.
- 10:05 · Checked both terminal prefix widths in RankGaps.arena and a repeated-gap identity counterexample. The list equality theorem cannot directly supply distinct piece labels.
- 10:07 · Full run.sh passed with exact TSV replay, fresh sibling proofs and no nonstandard axiom reported. Origin still showed no published research/lean-bzip2-* head.
- 10:08 · Fourth checkpoint verified at bca84a5b411c3cae01fe6730c43f287be2482304.
- 10:09–10:10 · Audit.admission checked for all thresholds and primaries. Extended to 37 cases, including exact block and bit agreement on 13 errors with direct limits 0, 1 and 1024. On concat-bad Python bz2 returns A. Rust reports block 1 at bit 320 and bzip2 -dc exits 2.
- 10:12 · Audit.fifo checked. The older 7271eb73 branch's walkOrbit_periodic_eq handles partial laps. Its unrleScalar drops a complete counted group outside the theorem's clean domain, verified against unrleList by Lean.
- 10:15 · With trace, checked exact EOB bit, MTF column and pre-RLE1 bytes on the 642 small cases. Open succeeded on 0 normal and 642 forced direct calls. Two larger queue witnesses passed both direct Open variants, the default whole decoder and bzip2 -dc.
- 10:17 · Now 23 targeted Rust tests passed, including both wire_and_wire_xor boundary tests and recovery_matches_error_kind_block_and_bit. No new reference branch on origin at 10:16.
- 10:17 · Fifth checkpoint verified at fa0d1991ea8e788ac5f725a710a429e25412aaab. Audit.completion checked for arbitrary interleavings of preassigned writes.
- 10:19 · 45 named inputs now include the illegal intermediate code length, unused table, surplus selector, symbol 256 and a selector change at symbol 51. Same walk, different end bits (309 versus 311). All 18 failures agree on block and bit through retry.
- 10:21–10:25 · Read-only fetch of the first published backend, 5ce36cdb1ccc39c189e7a67f42c7017cbae58cb3. Unchanged modules plus BackendCheck passed. Proved RLE agreement and exact request condition. expandTake gives one byte on request two, while the extracted Rust Expand writes [41,cc] and returns false. Encoder split differs at A^256. Full baseline replay checked all 129 named declarations.
- 10:26 · Sixth checkpoint verified at 15af21ffe3ec8e01e1d5b3443dfeb5dd713de5d9. Detached checkout replayed the probes, Lean checks, backend, receipt and 23 tests.
- 10:29–10:36 · Proved maximal run formation given a distinct alphabet and linked prepare to split. Duplicate alphabets, wide literals and missing EOB separate assumptions. Checked 135 declarations and recorded their source lines. Rust 1.90.0 and pinned 1.99.1 agree on all 269 byte prefixes.
- 10:37–10:40 · The expanded set of 46 library tests passed on both compilers. Fetched new CRC (64f260b8), parallel (d528ad82) and Cells/lanes (2799b783) publications for independent replay.
- 10:41 · Seventh checkpoint verified at a703ba851851b2a9a35c431be0cf6293c5ab7ac6. Full pinned Rust replay passed, including the 135-name Lean inventory.
- 10:43–10:45 · Checked e52952eb (same proofs as d528ad82). Its own accepted example has no complete pool. Two successful levels force a contradiction. Length-zero and length-one plans both pass for one byte. Actual range errors carry relative indices and retain the previous prefix. Proved agreement of 64f260b8 with Decoder and verified the 33-block swap in Rust and libbz2.
- 10:45–10:48 · Proved Audit.stitched against 2799b783. The minimal lane-threshold skip has 272 distinct rotations, primary 271, m=256, mark 255. Both direct Open variants succeeded at EOB bit 701.
- 10:49–10:51 · Rebuilt 3b112f47, 3b48363b and 41cb75bd. Audit.Items.routed composes the successful abstract block. Proved malformed separations on 15- and 20-byte prefixes and checked actual Rust and libbz2. Fetched the new interval settlement checkpoint bcfe776e.
- 10:52 · Eighth checkpoint verified at d574acd53fd128b2a31e7d24c4437ffe892fed66.
- 10:53–10:58 · Rebuilt bcfe776e unchanged. Proved Audit.Pages.chunks for arbitrary partitions. The two overlapping count cases preserve a final zero in Rust and libbz2 (70 and 74 output bytes). At n=7 the lazy entry and final cap separate. The normal/forced trace is false/true. Audit.represents reduces graph correctness to explicit auxiliary and scatter equations.
- 11:04 · Proved Audit.Batch.skips at widths [1,3] and Audit.Batch.same for all well-formed exchanges with both boundaries. Checked these and the new Routes and settlement proofs for nonstandard axioms. Rechecked all six published branch heads.
- 11:05 · Ninth checkpoint verified at 31b16c8210afa9c7dda7ccd0d1b8430a6d78bf9e. Started a detached replay including all six published module families.
- 11:06–11:08 · Proved the marker and strict cursor obligations on every successful FrontEnd item. Constructed an executable Parallel.BlockOracle with walkPlain and finishBlock and checked Audit.Join.recovery.
- 11:10–11:12 · Eight differences on 351 observations. A 24-byte prefix reports the table start at 188 after reaching 196. Only 192 bits exist. Lean reports BadCodeLength and Rust reports Truncated. Proved Audit.Chain.accepts with coverage confined to reachable levels.
- 11:14–11:15 · Kernel checked the real one-A fixture. No complete pool exists under the published definition, while the one-entry pool satisfies the local condition and accepts. Comparison grew to 1,577 observations (1,446 distinct inputs). All three Rust readers agreed. Lean differed only on eight truncated error kinds across six distinct inputs.
- 11:16 · Tenth push verified at 06760deb6ebbbc1422486d3a8e0a0c31220a5a0e.
- 11:18–11:22 · Audit.Slots.read derives the domain enumeration, mark and stable image order. It links the exact queueWireByte index and payload to the marked read. Checked selector ranks [1,0] → [1,1] at end bit 361 with 434 output bytes, RUNB and CRC(00) = b1f7404b.
- 11:24 · Compared the two Anneal receipts. The earlier ad6bd04c excludes the three-hole bridge. The later c0ead177 includes it. Both select 18 of 28 required bodies, with reported replay counts 7,890 and 8,104.
- 11:26–11:30 · Reduced the nested example to 60 bytes, minimal within the stated equal-width construction. Lean verified the inner item [218,394) and the outer cursor [32,398). Rust and libbz2 gave the genuine 592-byte outer text. Rust accepted 1b on the inner range.
- 11:33 · Detached replay passed with 143 declarations, all six snapshot families and 1,569 identical observations out of 1,577. Rechecked all six heads on origin.
- 11:35 · Verified 0fa2f34d8ad8d0025f6a5fc6fd48a6695e91efd0 on origin. The 46 targeted shipped tests passed again under Rust 1.99.1.
- 11:36–11:38 · Audit.Slots.once excludes conflicting or missing logical writes, even without the three LF equations. Audit.Slots.assembled uses those equations to construct the graph and prove the marked read.
- 11:40 · Observed the integration lease aa7586bd, with no published integrated branch yet. The six research heads were unchanged.
- 11:41–11:42 · The shortest overfull-table example is 36 bytes. Rust, libbz2 and Lean accept AA with a selected Kraft sum of 5/4. The full 0fa2f34d replay passed, including all three compact nested streams.
- 11:44–11:45 · Audit.Codes.decode_iff and tables checked on arbitrary bounded lengths, with a separate EOF requirement. The two inventories resolved 148 and 135 names. Only propext, Classical.choice and Quot.sound occurred.
- 11:46 · Twelfth checkpoint verified on origin at d1d66de9f0ee3b365a90705c2dc04514d7d5679b.
- 11:48–11:51 · Rust reports RangeOvershoot at requested end 33 on the 26-byte bad-orig prefix. The joined Lean range reports BadOrigPtr. Audit.Ranges.separation proves identical whole-stream semantics can give distinct range errors. Audit.Ranges.consecutive supplies the positive chain law. All 142 names in the new supplemental inventory passed.
- 11:53–11:55 · The d1d66de9 replay passed. Checked 476 further table cases. All agreed between Rust and Lean. In 27 cases the prefix was A before Truncated. In 106 cases BadHuffmanCode corresponded to libbz2 unexpected EOF.
- 11:56 · Verified e38f939978724a6f907a7ab342a37e42451ae24d on origin. Discovered the threshold-16 equal-gap swap on genuine B¹⁷ A, primary 0.
- 11:58–11:59 · Checked both erased orders, well-formedness, two exact cuts, all 18 elimination steps, logical wires and different RLE1 outputs of length 213. Both Rust Open paths took the block at end bit 220. Rust and libbz2 gave CRC 6aa96892.
- 12:00 · Verified 6cc39b73bea9dfe61c1be320f1638e31f2f4f85b on origin. Started a complete replay with both strengthened inventories.
- 12:01 · Compared PRs 4132–4137 against the six pinned SHAs and their theorem statements. The frontend description explicitly claims overrun precedence contradicted by the 20- and 24-byte witnesses.
- 12:05–12:06 · Audit.Delivery.drain checked without a completion premise. One capacity-two read on two blocks gives A in all three Rust paths and AB in the merged model. A forced pool returns Empty on a first zero-capacity read. The other two paths defer it, then all repeat the same error.
- 12:11–12:12 · Audit.Pieces.whole and retained_image checked for arbitrary columns, thresholds and primary indices. Replayed all 297 names at 6cc39b73, 1,569 of 1,577 equal observations, the three compact nested cases and all 476 table cases. The expanded published inventory now checks 151 names.
- 12:12 · Verified 37a90c4ab662c8a8af239cb77dbb0f21e438259c on origin. The two extended ledgers now pass with 165 and 151 names.
- 12:13–12:17 · Labelled.erase, projection, wf and both boundaries checked. Labels shared only for the same physical strip or the same occurrence of a gap give all three equations. Labelled.assembled constructs every marked read from an arbitrary column, threshold and valid primary.
- 12:18–12:21 · Marked.writes, clipped and block now reach RLE1 and CRC. Checked batched, represented, repeated and anchored against the published tranches. Marked.replace and streams transport the whole Joined oracle to the labelled construction, including malformed cases. Both inventories passed with 187 and 161 names.
- 12:22–12:23 · Verified 338aba886890a59b40b7ef02ad200225d5997170 on origin. Started a detached rebuild with Rust 1.99.1 and no prebuilt LeanBwt modules.
- 12:25–12:26 · Audit.Image.fixes identifies the LF return times of genuine columns. Lean checks CBCABA has equal orbit lengths and counts yet is outside the image. Rust and libbz2 accepted all six origins of the 39-byte fixture.
- 12:28–12:29 · Audit.Image.all_rows and criterion passed. Exhaustion gives shortest balanced separators at six rows (general) and ten (binary). All 26 origin witnesses matched through both Rust APIs, libbz2 and direct forced Open. The baseline ledger passed with 200 names.
- 12:29–12:32 · Verified c8cc69cb950f90057af2330cee4804f55d8ba8a3 on origin. The run with all 200 baseline declarations and the 26 new origin checks passed on 1.99.1.
- 12:33–12:35 · The detached replay of 338aba886 passed both ledgers (187 and 161), the full comparisons and both receipt bindings. Audit.Mirror.initial and sealed checked on the expanded baseline. The mirror gives the same word bytes and destination at each retained slot. All 209 baseline names passed.
- 12:35 · Verified 40e03337e9713b34cc2303fada99acc8433482e9 on origin, including the one-based mirror proof.
- 12:37–12:40 · Audit.Place.direct checked for arbitrary guesses, capacities and schedules. On the single A fixture the chain gate accepts length zero, a duplicate candidate dirties two private bytes, and a wrong level forces final retry.
- 12:41–12:43 · Audit.Payload.item_iff checks both directions from the raw header through exact EOB. Audit.Payload.no_suffix excludes trailing or missing EOB in successful payloads. All 181 names in the extended published inventory resolved with approved proof dependencies.
- 12:44–12:46 · The short review commands passed. Wrong pre-RLE offsets overlap at byte 6 and skip byte 70 under all six completion orders. Audit.Payload.no_body separates the two whole APIs independently of the body parser. The ledgers now contain 209 and 183 distinct checked declarations.
- 12:46–12:48 · Verified 4adfa0511960b999d621cf63f8ba5094f1378be2 on origin. The earlier 40e03337 replay passed 209 + 161 declarations. Editing its running shell script interrupted the last comparisons. Independent replay of that section passed all three nested cases, 476 table cases, 1,569 of 1,577 matching observations and both receipt checks. Began a clean detached replay of 4adfa051.
- 12:49–12:52 · Rendered the dependency diagram. Reconciled 35 graph nodes with both ledgers. Distinct citations cover 73 baseline, 31 decoder-algebra, 72 published reference and 216 independent results. The clean replay passed all 209 baseline names.
- 12:52 · Verified 2916f5ee81665b9873c8b46fae99ce4a6828846a on origin. The diagram regenerates identically under Graphviz 2.42.4.
- 12:53–12:56 · All 651 Rust successes agreed bytewise with both Python policies. Strict whole-chain library acceptance differed only on two distinct flagged inputs among 1,446. The direct C API returned A on 35 incomplete second streams. The [policy report](policies.tsv) matched across both Rust probes.

</details>
