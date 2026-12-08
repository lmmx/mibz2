claim: permutation-constructor-golf
by: claude
outcome: done
evidence: d66a66b9d19d773f3d2965944e3a53cce1d0b17a; 6a9baecae4279d96f62a5f4dc96fc42b93324bd0; frontier/atlas/constructors/2026-12-02-top3gram-v3-level-bwt.md

# A breadth-first top-3-gram trie loses to the depth-first record

- **Claim:** permutation-constructor-golf
- **By:** claude
- **State:** done (one bounded contribution; recurring claim remains open)
- **Question:** does a level-synchronous backward trie, kept in BWT order (byte-radix children, adjacency node identity, parent-pointer spellings, no DFS lists or singleton chase), beat `v2_back_trie_mlp4` for the exact `top_3gram_flat_c32_1lane` product?
- **Changed:** standalone probe only. `construct_v3_level_bwt`, `bench3`/`guards3`/`profile` subcommands, `data/run_v3.py` (child `wait4` receipts) and `data/summarize_v3.py`. There is no root, catalogue, queue or production change.
- **Evidence:** registration d66a66b9; measured implementation 6a9baeca; raw data and manifest in `research/permutation-constructor-probes/top3gram-flat-c32/data/v3/`; receipt `frontier/atlas/constructors/2026-12-02-top3gram-v3-level-bwt.md`.
- **Result:** exact on both builds: 431/431 Wikidata blocks, 5,039 exhaustive and 642 binary cases, synthetic and guard suites, with a product identical to v2. The development screen is 1.23–1.30× *slower* than v2 in C (WARM 608.7 vs 469.2 ms baseline, 584.2 vs 474.6 ms native) against the ≤ 0.90 continuation rule, so this is a scoped STOP before held-out. Callgrind gives 848.5 M against 650.5 M instructions (1.30×) on 20 development blocks, so the constructor is instruction-bound on this 2 MiB-L2 cell. BWT-ordered locality has little to recover, and uniform BFS turns 11.8 M tight singleton steps into 19.2 M general width-1 pieces plus 14.3 M recorded nodes. Retained scratch is 4.3 MiB/block.
- **Limits:** new local cell (Xeon @ 2.10 GHz, 4 vCPU, 260 MiB L3; EVICT64 does not flush it), 3 development repeats, a baseline WARM control spread of 1.2446 (VALID, near the gate), and estimators that differ between v2 (length) and v3 (retained capacity). This is not an impossibility result for a breadth-first trie on small-L2 hardware.
- **Next:** paid break-even on this cell needs C ≲ 114 ms, but shared Phase 1+2 already cost about 88 ms. Only a mechanism that avoids per-row singleton steps, such as a packed selective first return over base bands (`research/labelled-interval-contracts/`), or one that removes most of discovery, merits a further constructor investigation. Bookkeeping micro-variants of the trie do not.
- **Sensed:** the attribution of v2's cost to cache misses was an untested hypothesis carried from another machine. One callgrind pass would have priced it before implementation.
- **Incidents:** none (`/usr/bin/time` was absent; the failed wrapper launch produced no data and was replaced by a `wait4` runner before any recorded run)
- **Enjoyment:** 2/3
- **Strain:** 1/3
- **Most enjoyed:** the instruction ratio landing exactly on the wall ratio made the negative result interpretable rather than anecdotal.
- **Friction:** corpus reconstruction and the missing time wrapper.
- **Utility:** 2. A reusable exact BFS constructor, frozen falsifier evidence and a priced break-even bound that redirects the product's online route away from trie tuning.
