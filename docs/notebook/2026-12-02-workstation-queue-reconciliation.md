# Workstation queue reconciliation, 2 December 2026

One batch under `workstation-duration-pressure` (#2253), on master `e27bb464` and origin/evidence `1a52aaaa`, read with `frontier.py`'s own exact-pin ledger (`pin_runs`, `cited_runs`). It records which terminal queue entries were removed and which ready tags may be retired. It is the readback citation for the runs listed below. No benchmark was run or rerun, and no evidence, commit or verdict was changed.

**Why.** On a fresh start, the runner's first pass sent every queue line to its waiter. Each waiter then refused a pin that had already run on the workstation. That came to 54 refusals before any new work started. The runner now skips attempted exact pins mechanically on every pass. This batch removes the terminal lines themselves.

**Rule applied.** A line is terminal when its ready pin has an exact-pin bundle on the evidence branch and that bundle's run is read back: either its run identity is cited on master, or the verdict is recorded under another name (the right-hand column says where). Evidence that has returned but has not been read back is not retired. Two lines stay:
- `bench-ideal-screen` at `3d91c2f5` is outstanding: no evidence yet.
- `bench-low-thread-open-i9` at `d7335292` has returned its STOP bundle (`low-thread-open-i9/run-20261201T191440Z`, evidence commit `f8b82d0c`). Its claim disposition and the parked #1940 hold belong to their holder. Both lines gained `expect=` estimates for the new overrun watcher.

**Removed from `bench/workstation-queue.txt` (54 lines).** The history keeps every line.

| recipe | ready pin | run(s) on evidence | read back in |
|---|---|---|---|
| `bench-miss-cost` | `5291bf2d5fdc` | `miss-cost/run-20261117T104648Z` | docs/site/blog/2026-11-17-raising-the-knee.md |
| `bench-eager-trim` | `8426934abb7d` | `eager-trim/run-20261117T114640Z` | docs/journal/release-attribution.md |
| `bench-fused` | `27c39f9f8447` | `fused/run-20261117T115747Z` | disposition: docs/journal/2026-11-26-open-prs-triage/README.md |
| `bench-knee` | `710c52a43270` | `knee/run-20261117T230729Z` | docs/journal/2026-11-18-astra-investigation-2-discussion.md |
| `bench-unpinned` | `ee6ae471b285` | `unpinned/run-20261117T130353Z` | CHANGELOG.md |
| `bench-imc-ten` | `d0d942665846` | `imc-ten/run-20261118T090842Z` | bench/moonshot/calibration.json |
| `bench-admit` | `bb0041305264` | `admit/run-20261118T100717Z` | CHANGELOG.md |
| `bench-recalibrate` | `cee992969fd9` | `recalibrate/run-20261118T122744Z` | disposition: docs/journal/2026-11-26-open-prs-triage/README.md |
| `bench-sustain` | `3b8aa41d474e` | `sustain/run-20261118T170613Z` | disposition: docs/journal/2026-11-26-rhizome/09-smooth-striated-trajectories.md |
| `bench-open-return` | `8045ce811358` | `open-return/run-20261118T210422Z` | bench/moonshot/README.md |
| `bench-opend-sweep` | `23b7ae315ff8` | `opend-sweep/run-20261118T225038Z` | disposition: docs/journal/2026-11-26-open-prs-triage/README.md |
| `bench-astra-e-lookahead` | `-` (no tag) | under `astra-e/` (f039a7a9) | disposition: docs/journal/2026-12-01-legacy-pr-closure-receipt.md (#609 closed) |
| `bench-open-port` | `-` (no tag) | `open-port/run-20261119T125538Z` | docs/journal/2026-11-19-open-port-registration.md; CHANGELOG.md |
| `bench-open-port-3` | `db004d00c171` | `open-port-3/run-20261119T171047Z` | CHANGELOG.md |
| `bench-recalibrate-057` | `9ba4416acc99` | `recalibrate-057/run-20261119T185157Z` | CHANGELOG.md |
| `bench-open-vec16` | `df4accbbe72b` | `open-vec16/run-20261121T004904Z` | disposition: ADOPT read in docs/site/blog/2026-11-21-sixteen-at-a-stroke.md (shipped in 0.5.8) |
| `bench-recalibrate-058` | `c695b930687a` | `recalibrate-058/run-20261121T020723Z` | CHANGELOG.md |
| `bench-open-lanes` | `6173c14b2eaf` | `open-lanes/run-20261121T023127Z` | docs/team/research-charter/CONTEXT.md |
| `bench-open-r4` | `2d56f627ea3b` | `open-r4/run-20261121T092824Z` | docs/team/research-charter/CONTEXT.md |
| `bench-open-diet` | `ad512470518b` | `open-diet/run-20261121T121714Z` | CHANGELOG.md |
| `bench-recalibrate-diet` | `d62890fb765f` | `recalibrate-diet/run-20261121T124719Z` | CHANGELOG.md |
| `bench-open-relay8` | `69f9f988ba56` | `open-relay8/run-20261121T224806Z` | docs/team/research-charter/CONTEXT.md |
| `bench-open-stack` | `be71c41d76b3` | `open-stack/run-20261122T022924Z` | CHANGELOG.md |
| `bench-open-r5` | `ef8e9d88c084` | `open-r5/run-20261122T103311Z` | docs/site/blog/2026-11-22-correctness-is-uniform-cost-is-not.md |
| `bench-recalibrate-stack` | `4792f7fc65f6` | `recalibrate-stack/run-20261122T030603Z` | CHANGELOG.md |
| `bench-emit-cost` | `1aa8757501ca` | `emit-cost/run-20261122T034734Z` | disposition: docs/journal/2026-11-26-open-prs-triage/README.md |
| `bench-parscan-c37` | `d022f2b66b82` | `parscan-c37/run-20261122T082138Z` | docs/journal/2026-11-22-parscan-c37-registration.md |
| `bench-wormhole-plateau` | `3dd05e450e8f` | `wormhole-plateau/run-20261122T085156Z` | disposition: docs/journal/2026-11-26-open-prs-triage/README.md |
| `bench-block-reader-on-wormhole` | `c3718eb19264` | `block-reader-on-wormhole/run-20261122T093349Z` | docs/site/blog/2026-11-22-correctness-is-uniform-cost-is-not.md |
| `bench-recalibrate-plateau` | `1bc8c8b8a35c` | `recalibrate-plateau/run-20261122T200518Z` | disposition: docs/journal/2026-11-26-open-prs-triage/README.md |
| `bench-parscan-stream` | `584d0c2e090c` | `parscan-stream/run-20261123T005713Z` | docs/journal/2026-11-24-algorithm-level/pooled-scan/registration.md |
| `bench-block-symbols-tiled-zero-fill` | `a257fe1a8e20` | `block-symbols-tiled-zero-fill/run-20261123T091653Z` | docs/journal/2026-11-23-block-symbols-tiled-zero-fill.md |
| `bench-squared-trace-prescreen` | `7aea9ffae957` | `squared-trace-prescreen/20261123T093340Z` | docs/journal/2026-11-23-emit-cost-sq.md |
| `bench-emit-cost-sq` | `92a09f1473fa` | `emit-cost-sq/run-20261123T110350Z` | bench/census_fit.py |
| `bench-four-arm` | `5731db1908d5` | `four-arm/run-20261124T204154Z` | docs/journal/2026-11-24-algorithm-level.md |
| `bench-scan-profile` | `a02e59e711fc` | `scan-profile/run-20261124T223748Z` | docs/journal/2026-11-24-algorithm-level.md |
| `bench-character` | `94cb742dfb21` | `character/run-20261125T001135Z` | docs/journal/2026-11-24-algorithm-level.md |
| `bench-ideal-matrix` | `e9d5e778251d` | `ideal-matrix/run-20261125T125334Z` | docs/journal/2026-11-24-algorithm-level.md |
| `bench-zero-copy-floor` | `1e27e46f972f` | `zero-copy-floor/run-20261126T112751Z` | docs/journal/2026-11-24-algorithm-level.md |
| `bench-pooled-scan` | `1f6a578ce3c1` | `pooled-scan/run-20261126T133034Z` | docs/journal/2026-11-24-algorithm-level/floor-and-pooled-scan-outline.md |
| `bench-scanner-seam-window` | `3ae44390ade2` | `scanner-seam-window/run-20261127T070349Z` | docs/journal/2026-11-24-algorithm-level/pooled-scan/hybrid-registration.md |
| `bench-a6b-endpoint` | `bdcfeeeb2154` | `a6b-endpoint/run-20261127T081357Z` | frontier/dead-ends.tsv |
| `bench-scanner-coalesced` | `96e574a7b3b1` | `scanner-coalesced/run-20261127T082548Z` | CHANGELOG.md |
| `bench-jcc-aligned-release` | `256566b7ceaa` | `jcc-aligned-release/run-20261127T135104Z` | docs/journal/2026-11-27-explore/parallel-lifecycle-ramp-drain-teardown.md |
| `bench-scanner-adaptive-seam` | `0fda23812aec` | `scanner-adaptive-seam/run-20261127T192609Z` | docs/notebook/2026-11-27-synthesis-eighteenth-pass.md |
| `bench-runs-front-i9` | `18d4d6c41ada` | `runs-front-i9/run-20261128T030132Z` | docs/notebook/2026-11-28-synthesis-twenty-fourth-pass.md |
| `bench-a6b-zero-rss` | `b741d123031a` | `a6b-zero-rss/run-20261129T121858Z` | frontier/dead-ends.tsv |
| `bench-input-window-rss-trim` | `523525ab02e7` | `input-window-rss-trim/run-20261129T212504Z` | docs/notebook/2026-11-29-input-window-rss-trim-i9-readback.md |
| `bench-text-walk-l3` | `829ff1c72964` | `text-walk-l3/run-20261130T065145Z` | docs/journal/2026-11-30-text-walk-l3/verdict.md |
| `bench-text-walk-snoop` | `fdddc67303dd` | `text-walk-snoop/run-20261130T102024Z` | docs/journal/2026-11-30-text-walk-snoop/verdict.md |
| `bench-stream-split` | `e719be13ee74` | `stream-split/run-20261130T071447Z` | docs/notebook/2026-11-30-multistream-head-split-verdict.md |
| `bench-pinned-trim-cliffs` | `53501ba93c32` | `pinned-trim-cliffs/run-20261130T125114Z` | frontier/deltas/2026-11-30-editorial-pinned-worker-counts.md |
| `bench-a6b-overlay-dict` | `2a9ba07bcb5a` | `a6b-overlay-dict/run-20261130T150015Z` | docs/notebook/2026-11-30-synthesis-fifty-second-pass/README.md |
| `bench-segmented-scratch` | `0e422376d2ab` | `segmented-scratch/run-20261130T180042Z` | docs/notebook/2026-11-30-segmented-scratch-rescue-readback.md |

**Ready tags to retire (97).** These are bare tags (or tags made bare by this batch) whose exact-pin evidence has returned and been read back. Retire them with one dispatch of `run-signal.yml` with `signal=retire` once this merges. The workflow deletes a tag only if all four hold: it still names the listed commit (a compare-and-swap, so a newer pin survives); the recipe has no `hold/` tag; the recipe has no queue line; and some branch still contains the commit. The commits, the bundles (which record their pins) and this list remain.

```
bench-a6b-endpoint@bdcfeeeb2154a90dda0f24ea8069cb8710168184 bench-a6b-overlay-dict@2a9ba07bcb5a749719975983b3902b9df9e4f082 bench-a6b-zero-rss@b741d123031a1ea469f35c7de178c605da2db8f4 bench-admit@bb0041305264beb35451c10446824579072d93d9 bench-block-reader-on-wormhole@c3718eb192649e76214eff54b3b480ef742996b8 bench-block-size-route@80dc353478f38c16e9d9cc4561dc9d18ee807831 bench-block-symbols-tiled-zero-fill@a257fe1a8e20aefd5b771049860de68d729a79aa bench-character@94cb742dfb2168c9b8aadd27246f43349e171a6d bench-character-stage2@1901c3bbc12f529eb16f2d4f1adc311d488727cf bench-character-stage2b@8423a82ba834d5838231932e31bf7851982e8a36 bench-clock-mechanism@1dfb11c88b0a456c6efce4b8b1641d1ddbedaa2b bench-clock-modes@91f4e61fb38d8d3a5e485a303b5d6cf7a33912eb bench-cores-less-one@53b0b2254d0c905b54e4b3279a88e208dd6b70bd bench-crossover@76f3a3ae8208501a0b73db6a90f485efc3deaea6 bench-eager-trim@8426934abb7dc196a23a38cd62b633f43e8fb193 bench-emit-cost@1aa8757501ca1887283e72af92c95fd03435d063 bench-emit-cost-sq@92a09f1473fa303029cbb158206b71e799cc131b bench-forward-adopt@9875c7129e2dfd75ffd09234050956e6e7fbc753 bench-forward-adopt-rescue@575fa98a9e80701c4a42c0799017cdc75691fe46 bench-forward-lanes@022e94dc73badc31ca765347b4ceea91bb93030f bench-four-arm@5731db1908d58fa4a51d22baf473d2f61ccd670e bench-fused@27c39f9f8447917b9bff678868f1adf1a884d0ee bench-ideal-matrix@e9d5e778251d4cba3d51922d29688318ef23eca6 bench-ideal-parts@23e11fef35d100910f19d9c453f17b3e92785ff4 bench-imc-ten@d0d9426658464df803a5b577f8b6660ca4433899 bench-input-window-rss-trim@523525ab02e7ec451663ade8a2bbb7eedf2f0416 bench-jcc-aligned-release@256566b7ceaa45913b0615199e6ef69d02c00603 bench-kernel-choice@55a4a81d90866b1f60c76aaa95e5666bfe595766 bench-kernel-count@97d5cfa6e69e32456e9b98c7682549e63d21da67 bench-knee@710c52a43270fef945d658147e8ff5b45730537e bench-lazy-cap@67905f2d2ce9104ea83513baad07f1113a49925b bench-lazy-crossover@809515d550bce621f0a64e99c765631f2b50cbc9 bench-lazy-hint@2e1aa39c058ac45268157a66ec3ba723bb6c0d7f bench-lazy-occupancy@c2d1c68244a21396159b261e8bc0558f2920e0a8 bench-lazy-place@f40eb4cc1d74d24c13f57736db5d443cda8b20c0 bench-lazy-ring@6d59769dbec09612c1ba1674ffada1ffdd2c78eb bench-miss-cost@5291bf2d5fdc81aa4aca92a902e2f5e3f547aaa0 bench-open-diet@ad512470518b06362b781f14a9580663e236de73 bench-open-lanes@6173c14b2eafb1c69404f020c8ca80fcbc1412d1 bench-open-port-3@db004d00c1715d65f541184f9eb92eb85b200f7b bench-open-r4@2d56f627ea3bd7d0fe28dff3dc4808c9175feed1 bench-open-r5@ef8e9d88c084072977d9b53b8cec05d8720e8954 bench-open-relay8@69f9f988ba5664b75dc18c4d79786ef8ce3cc677 bench-open-return@8045ce811358070fa47afbb4c055a58aecc4ccd6 bench-open-stack@be71c41d76b3d38e1ecf95a70e5c28ede4ea09c9 bench-open-vec16@df4accbbe72b7f06879115fe44656b8cd4135154 bench-opend-sweep@23b7ae315ff82e7738889c45a1b849b9f7c1a8c5 bench-parscan-c37@d022f2b66b82f9ccc13c9de61467e98e071f2d4e bench-parscan-stream@584d0c2e090c7845de002a94da542746ef653a35 bench-pinned-trim-cliffs@53501ba93c3203e3f454580e305a22adb3d3fe82 bench-pooled-scan@1f6a578ce3c1d48c0e1ff67e43c7c87a4aa11186 bench-recalibrate@cee992969fd92736abb2c5aa2431b789eb391647 bench-recalibrate-0518@b4d25f64b787132f7a354ad3ea775b24fd78fd84 bench-recalibrate-0519@98cdd74ef6827bc0b48a22301d4cc83cbb2dd891 bench-recalibrate-0520@acf32bccdde9aeec0030698608e3e0e6ea0cad1a bench-recalibrate-0522@d966f73c59ac63f9029c6045e72bbd04bd2c515b bench-recalibrate-0523@d491f02072483f805952ca1aa3efc264e1ca6072 bench-recalibrate-0523-r2@a1e58ca221a6d90d6921643ecb86cbfabe61941a bench-recalibrate-0523-r3@7a3fdfb92d12fd01f8aa9f5e7ef9952581fad765 bench-recalibrate-057@9ba4416acc9911f2dbd668e6d9895be52c485a76 bench-recalibrate-058@c695b930687aac71fcedcd338511f84ce330af2c bench-recalibrate-diet@d62890fb765f79b5c7a1ad1d083d1c86713a67fd bench-recalibrate-plateau@1bc8c8b8a35cf38102e1f996f9e571d765a02fca bench-recalibrate-stack@4792f7fc65f66ad73e95e36fdd9a80c6b805018b bench-release-preflight@58a0dd2d7feee721b19decff44f4606cdb152ecb bench-release-scaling@76f3a3ae8208501a0b73db6a90f485efc3deaea6 bench-scan-profile@a02e59e711fc18c21df2ba38fa0238417da66456 bench-scanner-a2-fast@40a1616520d7fddbc1fb3f156b9cb48fd9af5fee bench-scanner-a3-k3@d978dddd19fe4e0784f81bd45b5394283f565938 bench-scanner-adaptive-seam@0fda23812aecd8e170a88cb226933cf0fe318630 bench-scanner-coalesced@96e574a7b3b12d3dfa86e85f02538851e5a1e6e7 bench-scanner-contention@8346e392a6f6b73660107308812570b1e897df09 bench-scanner-plumbing@a86e5d86f937cf76e060cb09d237e5aa7c409398 bench-scanner-seam-window@3ae44390ade27cf105fc301b702e2eca9ab25fe2 bench-segmented-scratch@0e422376d2abf3317c20c05d1ec106402bc8cdf5 bench-split-051@02b6fb56c042a85da334c26e6ffbc494636d9f58 bench-squared-trace-prescreen@7aea9ffae957cac931fb15893c41a9ddce708ab1 bench-stop-walk@f3baa922a25c2144b82d98c3d88c8ec298d1333b bench-stop-walk-counters@bef10e07ef6cce6cd43d713045e8977b9f373160 bench-stream-split@e719be13ee74772055180bfce4cf08b9f95a265a bench-supplied-codes@5e5495c5ea1bcc33ce5f9f27ba1c958e5333d989 bench-sustain@3b8aa41d474e1fa3a95cc7f5bb59060e0d7f542b bench-text-knee@af7ff4829277a1687c692c5eb8c2f9f5208958c4 bench-text-walk-l3@829ff1c72964e6833024c6c51ac9f912ccafc404 bench-text-walk-snoop@fdddc67303dd421542e2dbf513caf573a0587523 bench-unpinned@ee6ae471b2853008d70434668872955602b099c5 bench-w12@ad59af9464b55226b41d40175a699db98bf30755 bench-w12-at-7@cfadca1729ebe6fa0039ec4897c9f43d9ebe284b bench-w12-stores@30515bd307a02951b7ab55918a4562af11318947 bench-workers-at-cores@a6ab8ceeee0be604a68e688f8651c05efe0f0c61 bench-workers-confirm@8a364322aa06e28ba6e04ddbe07fe4dc489d7f8c bench-workers-level3@b0ccb40ebb2d4b53235bfc2a573818f46f78ff92 bench-workers-low@c23fcb19fedeb6c44a05aa4b6ded1af91f2114bf bench-workers-sweep-low@b336315a88271193133df5f098f33c0e0bfb8793 bench-workers-window@6bb93e2195d1fb4dfa3cc947df1dfd40d794bf9f bench-wormhole-plateau@3dd05e450e8fff361d431a50abbf8395c1ee0bed bench-zero-copy-floor@1e27e46f972f37cf25678c1ba43c936453d772ba
```

**Ready tags kept.**
- `ready/bench-astra-e-cap-counter` at `a7e314a6f433`: no exact-pin evidence (may be in preparation)
- `ready/bench-astra-e-cap-counter-dry` at `a7e314a6f433`: no exact-pin evidence (may be in preparation)
- `ready/bench-astra-e-edge-budget` at `e00b27865683`: no exact-pin evidence (may be in preparation)
- `ready/bench-astra-e-edge-budget-dry` at `e00b27865683`: no exact-pin evidence (may be in preparation)
- `ready/bench-astra-e-narrow-short` at `8c9640d8ab18`: no exact-pin evidence (may be in preparation)
- `ready/bench-astra-e-narrow-short-dry` at `8c9640d8ab18`: no exact-pin evidence (may be in preparation)
- `ready/bench-astra-e-scalar-cap` at `cafcab595600`: no exact-pin evidence (may be in preparation)
- `ready/bench-astra-e-scalar-cap-dry` at `cafcab595600`: no exact-pin evidence (may be in preparation)
- `ready/bench-runs-front-i9` at `18d4d6c41ada`: no branch keeps the commit reachable: tag kept for provenance
- `ready/bench-scalar-vs-open` at `9f867e69e5e7`: no exact-pin evidence (may be in preparation)
- `ready/bench-scalar-vs-open-dry` at `9f867e69e5e7`: no exact-pin evidence (may be in preparation)

`frontier.py workstation` regenerates this plan. A later batch should follow the same rule, not one PR per line.

## Reconciliation on 9 December 2026

The table and command above are the frozen 2 December proposal, not current dispatch
authority. Its queue removals were replaced by current master during #2253 integration.
The later receipt migration, first-pass filter and idle diagnostics remain intact.
The current rule and fresh observation are recorded in
[the integration delta](../../frontier/deltas/2026-12-09-workstation-duration-pressure-reconciliation.md).
Do not dispatch the old 97-pair list; the current guarded check is deliberately stricter
about recorded readback and rechecks every exact pin.

Queue batch (fresh exact ready values; evidence/readback classification at the observation pins above):

| Recipe | Ready pin |
|---|---|
| `bench-character` | `94cb742dfb2168c9b8aadd27246f43349e171a6d` |
| `bench-zero-copy-floor` | `1e27e46f972f37cf25678c1ba43c936453d772ba` |
| `bench-pooled-scan` | `1f6a578ce3c1d48c0e1ff67e43c7c87a4aa11186` |
| `bench-scanner-seam-window` | `3ae44390ade27cf105fc301b702e2eca9ab25fe2` |
| `bench-a6b-endpoint` | `bdcfeeeb2154a90dda0f24ea8069cb8710168184` |
| `bench-scanner-coalesced` | `96e574a7b3b12d3dfa86e85f02538851e5a1e6e7` |
| `bench-jcc-aligned-release` | `256566b7ceaa45913b0615199e6ef69d02c00603` |
| `bench-runs-front-i9` | `18d4d6c41ada9179b87420b2b81c78de239d50be` |
| `bench-a6b-zero-rss` | `b741d123031a1ea469f35c7de178c605da2db8f4` |
| `bench-input-window-rss-trim` | `523525ab02e7ec451663ade8a2bbb7eedf2f0416` |
| `bench-text-walk-l3` | `829ff1c72964e6833024c6c51ac9f912ccafc404` |
| `bench-text-walk-snoop` | `fdddc67303dd421542e2dbf513caf573a0587523` |
| `bench-stream-split` | `e719be13ee74772055180bfce4cf08b9f95a265a` |
| `bench-pinned-trim-cliffs` | `53501ba93c3203e3f454580e305a22adb3d3fe82` |
| `bench-a6b-overlay-dict` | `2a9ba07bcb5a749719975983b3902b9df9e4f082` |
| `bench-segmented-scratch` | `0e422376d2abf3317c20c05d1ec106402bc8cdf5` |
| `bench-ideal-screen` | `ebaec66307e554ae36789f83ec220ef1a539b6d6` |
| `bench-openlf-rescue-transfer` | `0ff7b640c45fded97a080d470c2910e4b99b39c1` |
| `bench-dense-anchor-crossover` | `1bed2f389ab0af1b38ea51362e5dea357ea3abb0` |
| `bench-oracle-crossing-2x2` | `8133626c253d0b32cdc62bd5198ac1dad9248b5c` |
| `bench-oracle-crossing-composition` | `dddc58079811cdf6008d23214ae8abe567510654` |
| `bench-oracle-crossing-timeline` | `fa25974a0aa88edc82facaeeb8c22427fe446844` |
| `bench-oracle-crossing-pooltrace` | `ba6faa7d63c45273686ed0ea968bb084675ef71e` |
| `bench-oracle-crossing-pool8` | `7e477d588b6e3c21dc3125b9e70e409b353dd391` |
| `bench-pool-admission-window` | `e2791500df3ccbd7db9b471cf75c56810c50f9b2` |
| `bench-pool-concurrency-sweep` | `9d445f31fbc98e0f12dddd315ec21eed2b94ed85` |
