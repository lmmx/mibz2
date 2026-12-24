# Live and recent work to respect (map for `explore--paid-inversion-climb`)

Mapping worker report. Read-only. Snapshot times: hold refs 2026-12-24T14:54:46Z, re-listed 15:03:56Z; `origin/master` 9792490c (14:53Z); open PRs listed about 14:55Z.

**Sources and method.** Holds came from `git ls-remote origin 'refs/heads/hold/*'` (1,244 refs). I fetched each into FETCH_HEAD in explicit-ref chunks of 200 and parsed `git show SHA:lease.toml` with `tomllib`. A lease is live if `released` is not true and `expires` is after 2026-12-24T15:00Z. Deltas are every `frontier/deltas/2026-12-2{2,3,4}-*.md` on the local checkout 10ffe9de (85 files), plus the one delta that master 9792490c adds. PRs came from `gh api repos/lmmx/mibz2/pulls?state=open&per_page=100` (99 open; page 2 was empty) and `.../pulls/N/files` for each. Claim cards are `frontier/claims/*.toml` at 9792490c (460 cards). Unmerged PR-branch deltas are 61 `frontier/deltas/2026-12-2{2,3,4}-*.md` files present only at PR heads. I ran no `frontier.py` command, no timing and no write outside `map/`.

Citation forms:
- `D:<file>:<line>` means `frontier/deltas/<file>` on master.
- `PR#N:<file>:<line>` means the same path at that PR's head.
- `hold/<id>@<sha>` means the hold ref's `lease.toml`.
- `cards/<id>` means `frontier/claims/<id>.toml` at 9792490c.

---

## 0. What this means for the climb (read first)

1. **The baseline to beat is v0.5.36, which is master's `src/` today.**
   - Zero `src/` files differ between the tag commit 89156737 and 10ffe9de, or between 10ffe9de and 9792490c (`git diff --name-only`).
   - v0.5.36 is #3628's merge 8cc3954e (contiguous large output, decoded once) plus release commits (`git log 10ffe9de`, lines 9-41 of the last 400).
   - #3940 (`front-ranks`: the MTF front writes Open's Pass 1) is **not** on master. It is the strongest pending candidate: i9 SMALL GAIN, x4 0.960 [0.952, 0.967] default, 0.967 [0.951, 0.983] jcc32; distinct 0.987 [0.979, 0.995] / 0.988 [0.984, 0.992] (D:2026-12-24-overnight-i9-readbacks.md:15-17).
   - Its composition is held live (§1). A candidate that draws its budget from Pass 1, the run records or `ret_start` must be priced both on master and on #3940's head 3e28f5db. It must not build a second producer of those.
2. **No live hold covers arena, eliminate, seal, wire, chase, spell, RLE1 or CRC on the Wikidata x4 direct route.**
   - The one exception is `right-end-elimination-schedule-conjugation`, which is already STOP (#3996) and expires 2026-12-24T16:11:45Z.
   - The only live hold on a direct-route inversion stage is `decoder-composition--program-retained-ranks` (Pass 1 / `ret_start`, #3940).
   - Unheld open cards own the loops: `hot-loop-chain-wiring`, `hot-loop-chain-spelling-production` (owns `src/open/out_tail_tour.rs` and `src/open/out_tail_tour/program.rs`), `hot-loop-chain-induction-setup` and `branch-misprediction` (§4). A handoff that edits their files must say so.
3. **The fallback-route holds cannot move Wikidata x4.** These are `forward-psi-lines` (live to 25T08:32Z), `lf16-boundary-carry` (STOP) and `fallback-page-links` (released between 14:54Z and 15:03Z, after #4031 merged). The benchmark Wikidata corpus has no full block on the fallback walk (D:2026-12-23-shared-cache-residual.md:7).
4. **The dispatch, pool and scanner holds are not the 10-thread `decode_parallel` route.** They cover `BzReader::parallel`, the streaming and one-thread readers, and `decode_parallel` at 1 to 7 threads.
   - `low-thread-open-unification` owns `src/parallel.rs`, `src/lib.rs` and `src/read.rs`. Any production handoff touching those files collides until 2026-12-25T01:55:39Z.
5. **The budgets the recent STOPs leave, in whole-call terms:**

   | Lever | Bound | Source |
   |---|---|---|
   | Spelling control flow | 1.8-2.0% of the fresh x4 call | D:2026-12-22-long-visit-pmu-readback.md:8 |
   | All control flow free | 3.2-4.7% fresh | D:2026-12-22-long-visit-residual.md:7 |
   | Chase lane drain | <=1.3% | D:2026-12-24-decoder-composition--chase-lane-drain.md:7 |
   | i9 chase | ~0.98 ns a hop ("little left to take") | D:2026-12-24-two-latency-and-port-kernels.md:9 |
   | Scheduling | <=4.2 of 136.5 ms | D:2026-12-23-local-finish-schedule.md:8 |
   | First touch F+A | 17.3 ms (12.1%), unavoidable within 4 KiB and THP madvise | D:2026-12-23-contended-first-touch-readback.md:8 |
   | Huffman boundaries | 1.4-1.9% | D:2026-12-24-huffman-round-ceilings.md:7 |
   | Arena-free strip producer | <=0.9% | D:2026-12-22-long-visit-residual.md:7 |
   | Elimination schedules | ~0.5% | PR#3996:...elim-order-expensive-steps.md:9 |

   The two recorded holes with ceilings above the 10.58 ms x1 bar both come from #4010 (D:2026-12-24-explore--synth-operation-holes.md:9):
   - **`Strips -> Bands`**: 39.8 ms of x1 CPU after the 3% bar.
   - **LZ77 phrase copies**: 96.2 ms as a free oracle. They need ranks at phrase ends, and their constructor must cost under 85.7 ms.

   Every exact construction tried for either hole so far is 1.3x to 37.7x over budget (§5.2).

---

## 1. Live holds (15 at 14:54:46Z; 14 at 15:03:56Z)

Totals over 1,244 hold refs: 1,174 released, 55 expired but unreleased, 1 with no expiry (`selftest-cas`, released), 15 live. One ref changed between the two listings: `hold/decoder-composition--fallback-page-links` moved dbfe17ee to 5e6a0436 with `released = true` (§1.3).

### 1.1 Table

| id (ref) | holder / session | claimed -> expires (UTC) | mechanisms | owned paths | checkpoint (head now) | draws_on |
|---|---|---|---|---|---|---|
| `permutation-constructor-golf--elim-order-expensive-steps` (bfc171c4) | claude-code / be4be1b3db38 | 24T08:11 -> **24T16:11:45** | right-end-elimination-schedule-conjugation | research/permutation-constructor-probes/elim-order-expensive-steps/ | research/elim-order-schedules (c20bb8ad = PR #3996 head) | none |
| `opt-in-heavy-ci` (c92bac8d) | claude-code / 9e729e977d3e | 24T12:46 -> 24T18:46:15 | (none) | .github/ci_gate.py, ci_checks.json, coordination, many workflows, bench/release_inputs.py, docs/RELEASING.md, frontier/OPERATIONS.md, frontier/SWARM.md, tests | none | none |
| `release-0-5-36` (1b3f6504) | claude-code / 82dfc9ee4dca | 24T07:05 -> 24T19:05:15 | release-0536 | bench/release-chain.toml | none | none |
| `depart-latency` (3e57cccb) | claude-code / f1d92e77324d | 24T11:14 -> 24T19:24:54 | (none) | frontier/tools/swarm.py, tests/test_swarm.py | none (PR #4015) | none |
| `low-thread-worker-only-i9-queue` (663e1e43) | claude-code / 24b2f756aaad | 24T14:38 -> 24T20:38:04 | workstation-queue | bench/workstation-queue.txt | none (PR #4035 queues the 2-3 thread streaming i9 run at 79c7d558) | none |
| `decoder-composition--program-retained-ranks` (b53a809f) | claude-code / 431f0eef6520 | 24T06:38 -> 24T21:02:49 | program-interval-meta-in-retained-coordinates | research/composition-probes/program-retained-ranks/ | research/program-retained-ranks (3e28f5db = PR #3940 head) | none |
| `decoder-composition--settled-front-ranks` (3c851db5) | claude-code / 829717b3f81c | 24T12:32 -> 25T00:32:05 | settled-route-first-pass | research/composition-probes/settled-front-ranks/ | claude/project-thread-cp6up7 (8b062789 = PR #4027 head) | program-retained-ranks@3e28f5db |
| `decoder-composition--stream-source-pool` (cf992f08) | claude-code / cfb05f79c030 | 24T12:45 -> 25T00:45:51 | chunked-source-whole-block-pool, bzreader-parallel-dispatch | research/composition-probes/stream-source-pool/ | research/stream-source-pool (51ec555a = PR #3923 head) | none |
| `decoder-composition--scanner-window-composition` (cf79727d) | claude-code / cd930b0d90f7 | 24T13:34 -> 25T01:34:38 | scanner-window-pool-interaction | research/composition-probes/scanner-window-composition/ | claude/project-thread-2cx2br (6ee86d3d = PR #4025 head) | scanner-adaptive-seam-composed@371555799c; stream-source-pool@51ec555a |
| `low-thread-open-unification` (0c7fb361) | claude-code / 1667c06bdc1a | 24T13:55 -> 25T01:55:39 | low-thread-open-routing | **src/parallel.rs, src/lib.rs, src/read.rs** | none (PR #4028 on claude/project-thread-xl934h, 79c7d558) | none |
| `decoder-composition--decode-parallel-low-thread-pool` (3f946269) | claude-code / 40ef09120482 | 24T06:36 -> 25T06:36:28 | decode-parallel-low-thread-pool | research/composition-probes/decode-parallel-low-thread-pool/, .../decode-parallel-low-thread/ | claude/decode-parallel-low-thread-pool (60cb1b75 = PR #3965 head) | none |
| `decoder-composition--forward-psi-lines` (d4889046) | **codex** / d197ed7fafdf | 24T14:32 -> 25T08:32:39 | exception-free-padded-forward-psi-lines | research/composition-probes/forward-psi-lines/ | research/forward-psi-lines (**c16fa0ba**, moved from 5e8099b3 at 14:58:49Z) | ba94ff5c:src/c30.rs; lf-stop-distance@10ffe9de; 4922afd2:.../lf16-boundary-carry |
| `permutation-constructor-golf--lf16-boundary-carry` (ae29afa2) | **codex** / 97bc867f56ff | 24T13:38 -> 25T08:38:46 | source-slab-histogram-seam-recode | research/permutation-constructor-probes/lf16-boundary-carry/, frontier/atlas/constructors/2026-12-24-lf16-boundary-carry.md | research/lf16-boundary-carry (4922afd2 = PR #4033 head) | tiled-lf16@371555799c; f59ba1cd:.../fallback-page-links |
| `decoder-composition--fallback-page-links` (dbfe17ee, **now 5e6a0436, released**) | **codex** / 3463bfb266f7 | 24T12:39 -> 25T11:39:57 | paired-nibble-lf-page-links, lf-translation-lap-copy | research/composition-probes/fallback-page-links/ | research/fallback-walk-locality (dfc94dbf); merged as #4031 = master 9792490c | compact-lf-capability@371555799c; enwiki-fallback-route@371555799c |
| `explore--paid-inversion-climb` (4be068c9), ours | claude-code / 3c4e87b80f87 | 24T14:50 -> 25T14:50:56 | paid-hole-climb-rounds | research/explorations/paid-inversion-climb/ | claude/kind-davinci-g6kqat (local only; not on the remote) | explore--synth-operation-holes@e7c6cb45; research/cost-map/plan.py@10ffe9de; research/lean-bwt/LeanBwt@10ffe9de |

### 1.2 Questions and checkpoint state

The questions are quoted from each `lease.toml`. Process holds have empty questions.

- **elim-order-expensive-steps**: "Which exact equivalent elimination schedules (coordinate conjugations, block orders, end choice) of Open's auxiliary interval exchange reduce the expensive steps (bot-win/equal, intermediate word puts) under current V6b/BM8 prices ...?"
  - State: STOP in PR #3996. The ~30 against ~6 ns case prices are not causal. A step is expensive when its kind or the emptiness of a word is mispredicted (53% and 35% of modelled mispredicts).
  - Open question: a constructor that emits the (1,1) path contractions while it builds the lists, for under ~6 us a block. Its ceiling is "about 0.5% of a decode even then" (PR#3996:frontier/deltas/2026-12-24-permutation-constructor-golf--elim-order-expensive-steps.md:7,9).
- **program-retained-ranks**: "bench-front-ranks-i9 returned SMALL GAIN (x4 0.960, distinct 0.987, two unresolved jcc32 guards). Reconcile the shared ret_start supply of #3925, #3936 and #3940 into one implementation, price the composition with #3628 ... and carry the composed stack to a reviewed production-acceptance registration."
  - Checkpoint deltas: PR#3940:2026-12-23-program-retained-ranks.md:7 gives VM fresh whole call 0.901 [0.874, 0.928] default and 0.929 [0.911, 0.947] JCC-32B on Wikidata. PR#3940:2026-12-24-front-ranks-composed.md:6,14 composes with #3628 and #3925 and puts it forward as a default. PR#3940:2026-12-24-front-ranks-small-blocks.md:6,14 repairs a small-block loss (512 KiB a worker).
  - Next: `front-ranks-adopt-i9-queue` (cards/front-ranks-adopt-i9-queue, idea, P2).
- **settled-front-ranks**: "Production form of #3994's front (on #3940's producer) for BzReader::parallel at few threads and the readers sharing its worker ...".
  - Measured: 0.949 [0.911, 0.990] at one thread and 0.955 [0.916, 0.996] with two Open workers on Wikidata x1; 12-19% off 100 and 200 kB blocks; +3-4% on `runs`; +~1 MB a worker (PR#4027:2026-12-24-settled-front-ranks-candidate.md:7,10).
  - Default only after #3940 merges.
- **stream-source-pool**: "At which thread counts does BzReader::parallel take the whole-block pool over its source ...?"
  - VM: 0.892 [0.860, 0.925] on x4 (PR#3923:2026-12-23-stream-source-pool.md:7).
  - Gate: "ten back halves at once" cliff, pool CPU 300 to 660 ms on text (PR#3923:2026-12-24-stream-pool-gate.md:7).
  - i9 GUARD: text-x8 1.343, pattern 1.310; Wikidata x4 0.754 (D:2026-12-24-overnight-i9-readbacks.md).
- **scanner-window-composition**: "what does #4025's in-place scanner window ... save on the current scanner, and what is left of it when #3923's whole-block pool runs ... measured as a 2x2". No result recorded yet.
- **low-thread-open-unification**: card question (cards/low-thread-open-unification, open, P3). PR #4028 "BzReader::parallel's two and three workers use the Open decoder" (PR#4028:2026-12-24-low-thread-worker-0536.md:19: review, then the i9 row). The i9 row is queued by PR #4035.
- **decode-parallel-low-thread-pool**: "does decode_parallel gain by filling its own fresh contiguous Vec from that pool ... at low-thread placements".
  - Readback: `ADMIT(u2)`, `WHOLE_POOL_PINNED_TO = none`, `WHOLE_POOL_SHARED_TO = 2`; within 1% of the in-memory reader on Wikidata; peak RSS 0.67-0.89.
  - Unpinned 4-7 threads were 1.14-1.39 against a predicted 0.91-0.93 (D:2026-12-24-decode-parallel-low-thread-i9-readback.md:8,22-28).
- **forward-psi-lines** (Segmented fallback: text, pattern, English Wikipedia `e`): "Can the inverse orientation scatter whole Runs into exception-free one-line successor groups by padding the intersections of first letter and source tile ...? Price the builder and full consumer ... before any new kernel."
  - Checkpoint c16fa0ba, `REPAIR.md` ("Stop the first relay and bound the final design"). The first paid relay (5e8099b3) is exact.
  - Walk: 0.788 [0.666, 0.932] on journal text; 0.991 [0.760, 1.292] with the builder.
  - On `e`: C 2.276x stock, E 0.925, C+E 1.248 [1.073, 1.453], which misses 1.10. Pattern 1.025 (guard). Source: results/relay-paid.txt.
  - Remaining room: the 32-lane loop runs 20.44 instructions a row against a target of ~12 (REPAIR.md:5-7).
  - Repriced with +0.10 ns a row: joint 0.878 (text) and 1.095 (`e`) at a 25% E cut; 1.009 and 1.271 with none (results/repair-price.txt).
  - "This is the last paid design, regardless of the result." The frozen final design is two-byte arrays, one four-byte header window, and a dense local label strip of at most 49,278 positions (REPAIR.md:9-13).
  - An earlier `DIRECT.md` stopped direct exits: three `e` blocks need 65,568, 66,016 and 65,600 slots, over 65,536.
  - Budget stop by 07:30Z on 25 Dec.
- **lf16-boundary-carry**: "Can whole-record histograms and recoding just the source-tile overhang construct the existing 16-bit LF product ... more cheaply than #3513 dynamic spills ...?" STOP: 1.239x dynamic on text; monotone cuts 1.060 text, 1.025 Wikipedia (PR#4033:2026-12-24-lf16-boundary-carry.md:7,9).
- **fallback-page-links** (released): "Can 20-bit paired LF links with page-coded bytes and reserved terminal links, or exact repeated translation laps on long bands, cut the charged inversion and whole streaming call under contention ...?"
  - Merged record (master 9792490c, `D:2026-12-24-fallback-page-links.md`): 20-bit links save 35% of the table; all four designs miss; 10-worker ratios 1.164 text, 1.172 `e`. The packed arm stops.
  - Laps: pattern-only 0.238 [0.160, 0.355]. The idea card `fallback-laps-i9-queue` (P2) is new on master.
- **ours** (explore--paid-inversion-climb): question as in the campaign README.

### 1.3 Not live

- **Released during this mapping:** `decoder-composition--fallback-page-links` (5e6a0436, `released = true`, read at 15:03:56Z).
- **Expired but unreleased (55):** these are not live, and their mechanisms are free unless a card says otherwise.
  - Latest: `signal-admission-gate` (codex, expired 24T03:26:45Z) and `decoder-composition--factorial-stack-composition` (antigravity, 21T17:00:43Z).
  - Then `explore--atlas-hill-climb-2026-12-20` (antigravity, 20T23:34:58Z: "toward 10 GB/s ... from the 101.13 ms worker-kernel-stack"), `decoder-composition--worker-kernel-stack` (20T02:21Z: P6/T5 + literal-storm in fused spell_settle), `hot-loop-chain-spelling-production` (antigravity, 20T02:21:31Z), `decoder-composition--par-fused-10t` (20T02:17Z) and `decoder-composition--review-3612-qbase` (17T19:02Z).
  - About 35 antigravity `decoder-composition--*` leases expired on 12-13 Dec. Among them: action64-macrowindow-flat, checkpoint-regenerable-tour-short-dict, edge64-co-located-flat-walk, first-use-strip-island-origin, skeleton-collective-tour-inplace-flat, swct-reclaim-flat, selective-thin-island-elimination, striped-monoid-vpshufb-spliced-crc, unpermuted-action-phase-split and frontier-drain-action-fused-tour. Their questions are tour, flat-table and CRC representations; treat them as prior art, not as owners.

### 1.4 Holds claimed since 22 Dec and since released (90): mechanism-slug index

These slugs are what `draws_on` or a STOP check should match. Format: claimed (UTC), id, `mechanisms`. Process-only rows (workstation-queue, release, CI) are omitted from this list but counted in the 90.

- 22 Dec:
  - 00:25 `explore--reimagined-decoder` `reimagined-decoder-end-to-end`
  - 09:43 `explore--distinct-block-retention` `distinct-block-retention-census`
  - 09:58 `explore--first-call-output-memory` `first-call-output-cost-model-and-kernels`
  - 10:45 `explore--psi-closure-decay` `psi-closure-decay-census`
  - 11:39 `decoder-composition--direct-prefault-128k-i9` `chunked-mpw-128k-direct-i9`
  - 17:05 `whole-output-provisioning` `whole-output-provisioning-hugetlb-prefault-reuse`
- 23 Dec:
  - 10:20 `front-half-0535-stages` `front-half-rank-program-and-setup`
  - 10:21 `par-fused-lowt-breadth`
  - 10:22 `epoch-edge-scratch-ownership` `direct-route-worker-owned-scratch-release`
  - 10:23 `shared-cache-residual` `block-order-shared-cache-refetch`
  - 10:24 `local-finish-schedule` `early-length-local-finish`
  - 10:25 `direct-output-residency` `retire-finished-output-from-shared-cache`
  - 10:25 `retained-ranks-program` `retained-ranks-rle-meta-program`
  - 10:25 `tile-chain-zip` `bitmap-quotient-strip-paths`
  - 10:26 `explore--output-page-install` `uffd-copy-output-tiles`
  - 10:26 `radix-orbit` `quotient-digit-psi`
  - 10:27 `hot-loop-chain-induction-setup`
  - 10:28 `cost-map-reconciliation` `cost-model`
  - 10:28 `monotone-tier-cascades` `monotone-queue-tier-suffix-contraction`
  - 10:30 `open-admission-recrossover` `open-vs-segmented-density-cap`
  - 10:33 `branch-misprediction`
  - 10:34 `explore--mtf-bitmap-gated-pair` `pass1-gt16-gated-pair-mtf`
  - 10:40 `capture-refusal-reuses-construction` `refused-capture-walks-built-structures`
  - 10:41 `explore--cap-heads` `lean-cap127-head-sum`
- 24 Dec, 06:45-08:44:
  - 06:45 `suffix-cut-union` `mixed-rauzys-cut-merge`
  - 07:19 `owned-huge-first-touch` `extent-owned-huge-first-touch`
  - 07:35 `huff-run-end-rewind` `huff-run-overrun-nibble-rewind`
  - 07:41 `chase-lane-drain` `anchor-surplus-against-lane-drain`
  - 07:41 `crc-sparse-frobenius-fold`
  - 07:44 `recycled-front-ranks` `front-ranks-recycled-settled-readers`
  - 07:44 `explore--huffman-overshoot-rewind` `huffman-run-end-overshoot-rewind`
  - 07:45 `seq-rank-settle`
  - 07:46 `chase-prefetch-under-spelling`
  - 07:46 `difficult-block-fallback` `refused-block-fallback-inversion`
  - 07:47 `selector-shuffle-front` `selector-mtf-composed-shuffle`
  - 07:48 `radix-inline-wire` `radix-prefix-u32-during-wire`
  - 07:49 `heavy-tail-huff-tables` `per-table-long-code-route-by-kraft-tail`
  - 07:50 `call-scratch-acquisition` `direct-route-scratch-acquisition`
  - 07:50 `huff-stride-table` `huffman-byte-stride-table-off-chain-spelling`
  - 07:50 `symbol-counted-jumps` `huffman-symbol-counted-position-jumps`
  - 07:50 `wide-symbol-front` `vector-front-symbol-256; direct-rle1-finish-short-pieces`
  - 07:51 `flush-bitmap-handoff` `symbol-bitmaps-built-at-chunk-flush`
  - 07:51 `explore--selector-boundary-price` `selector-grouped-reencode-control; selector-boundary-bridge-step`
  - 07:52 `chunk-congruent-placement` `output-place-predicted-from-chunk-boundary`
  - 07:52 `ordered-phrase-column` `stable-parse-before-thin-shuffle`
  - 07:54 `literal-gap-packets` `chase-emitted-literal-gap-packets`
  - 07:55 `open-word-slack` `open-bm8-private-word-ends`
  - 08:01 `fixed-trip-group-lookups` `huffman-exact-stride-fixed-trip-group`
  - 08:01 `huff-boundary-quotient-automaton`
  - 08:02 `run-text-fold` `sibling-crossing-grammar`
  - 08:03 `open-build-once`
  - 08:04 `run-charged-table-arity` `per-table-arity-by-yield-and-run-length`
  - 08:06 `diagonal-settlement`
  - 08:11 `carried-rank-vector` `port5-free-rank-packets`
  - 08:12 `enwiki-fallback-route` `enwiki-segmented-route-stage-cost`
  - 08:32 `front-written-rank-table`
  - 08:38 `schur-strip-complement` `strip-complement-excursion-iet`
  - 08:44 `calling-thread-scratch-zeroing` `calling-thread-scratch-length`
- 24 Dec, 08:52-14:05:
  - 08:52 `fenced-prefix-links` `min-plus-prefix-code-closure`
  - 09:01 `review-3992-wide-symbol-front` `review-3992-b5`
  - 09:09 `open-one-side` `open-bm8-selective-unilateral-private-reservation`
  - 09:12 `explore--huffman-round-ceilings` `huffman-ceiling-reconciliation`
  - 09:17 `long-pair-replay` `unedited-long-pair-gap-replay`
  - 09:19 `long-phase-fold` `tile-phase-interior-fold`
  - 09:33 `lf-text-anchors` `cyclic-lf-spaced-text-anchors`
  - 09:43 `gap-unimodular` `adjacency-gap-unimodular-solve`
  - 09:47 `cell-return-trace` `tile-action-bundled-first-exit`
  - 10:01 `explore--synth-operation-holes` `typed-hole-operation-synthesis`
  - 10:09 `unit-price-drift` `per-unit-control-flow-price-by-block-structure`
  - 10:18 `alphabet-dag-literal-contraction` `alphabet-dag-literal-chain-contraction`
  - 10:28 `wired-link-encoding` `band-structured-link-encoding`
  - 10:33 `implicit-first-link` `predecessor-address-prefix-on-contracted-links`
  - 10:54 `one-sided-promises` `open-directed-promised-slots`
  - 11:17 `review-3923-stream-pool-gate`
  - 11:21 `suffix-quota-links` `selective-suffix-budget-wire`
  - 11:47 `psi-m-two-strand-closure-algebra` `two-strand-band-composition-and-nonlit-quotient`
  - 12:44 `input-arrival-window` `scanner-input-window-copy; first-chunk-arrival-latency`
  - 12:56 `full-window-scanner-decodes` `window-full-scanner-decodes-a-block`
  - 12:58 `scanner-adaptive-seam-composed`
  - 13:02 `prefix-group-decoder` `prefix-group-ordered-queue-decoder`
  - 13:06 `small-block-window` `runt-exempt-block-window`
  - 13:32 `sibling-span-tags` `lockstep-span-sibling-tags`
  - 13:41 `revisit-copy-tour` `first-visit-band-discovery-output-copy`
  - 14:05 `stream-pool-gate-i9-queue`

---

## 2. Deltas of 22, 23 and 24 December (85 on master 10ffe9de, plus 1 added by 9792490c)

Verdicts and numbers are quoted from the line cited. "VM" means the 4-vCPU research VM; "i9" means the workstation.

### 2.1 22 December (23)

| delta:line | finding (exact numbers) | verdict | stated next step |
|---|---|---|---|
| direct-prefault-128k-i9-readback.md:5,9-12 | 128 KiB first-call page requests: call time 0.9911 [0.9701, 1.0126] x4, 1.0103 [1.0012, 1.0194] distinct; block-sized 1.0249/1.0312; system CPU -33/-46 ms, user CPU +11/+33 ms; offcore store requests x1.3 | SLOWER (batched page requests on fresh output closed) | buffer reuse is a separate question (#3892); output huge pages remain open (:14) |
| explore--psi-closure-decay.md:7,9 | successor-class bitset written while wiring: exact 233/233 and 2,682/2,682; cuts 19.79%/17.75% of retained rows; wiring +0.242/0.196 ns/row (gate 0.325); saving 0.275 chase + ~0.107 spelling (19.8% fewer codes buy only 4.9% of spelling time); "Net 1.5 ms (Wikidata) and 1.9 ms (distinct) wall against a registered 2 ms threshold; free ceiling 4.2 ms of the 15.25 ms gap" | STOP | reopen only for a producer that already knows B-band extents, a spelling pair-code fast path (~0.3 ns/row) or measured chase scaling |
| explore--psi-closure-decay-2.md:6-7,9 | wiring is already one contiguous widen-and-OR a band; literal pairs rank-contiguous 99.4%; floor 0.309x/0.251x of the replica, so a wiring-internal change saves <=1.8-1.9 ms wall of the 3.2 ms stage; W1 width queues 0.63x locally, 1.003 whole | STOP | LiteralMonotone.lean to integrate; `hot-loop-chain-wiring` owns the loop |
| explore--psi-closure-decay-3.md:9,11 | seal = node (3,502.6 a block) x terminating-byte bucket (50.5 splits); 3,553.0 bands, 55.4% literal carrying 81.6% of rows; 918 literal continuation bands (25.8%); merging them makes wiring 13%/9% cheaper, 3.5-8 ns per removed band, 0.3-0.55 ms wall gross | resolved (no lever) | price a band-merging seal at 3.5-8 ns/band, not 17 |
| first-call-output-memory.md:5,15 | output kernels on the VM | K1 chunked MPW 128k KEEP (VM); K2 tile NT stream STOP | i9 follow-up (became #3884: SLOWER) |
| fresh-output-matched.md:8-17 | caller-owned buffer: repeat calls 0.77-0.80 x4, 0.86-0.88 distinct (~70 ms a call, >=76% of buffer+scratch+threads); first calls no resolved gain; `bench-direct-prefault-r2-i9` SLOWER 1.0373 [1.0181, 1.0568] x4, 1.0289 distinct; distinct corpus (2.67 GB) exceeds the 1 GiB direct limit | whole-block request arm closed | 128 KiB arm; matched i9 kept buffer; growable buffer |
| ground-up-decoder.md:7-9 | A (destination-first run-space tour) 1.77x (L1) / 3.52x (L2) of what it deletes; B (anchor lanes) ceiling 7.3% of CPU; C (inverse+RLE1+CRC fused) <=3.0%; ledger 241.7 against 267 ms measured; 83.88 ms needs -14.9% warm and -41.6% public fresh; LONG visits 6.4% of visits, 81% of bytes, 24.1 ms (10.0% CPU), 14.1 ns each against a 1.7 ns copy | STOP (no design survives) | price the 12 ns LONG excess; strip without an arena node (33 ns/strip); 49 ms fresh-vs-warm gap is `needs_louis` |
| huffman-mtf-handoff.md:7,9 | free finished (rank, run) pairs save 1.1-1.8% of the warm worker; ~1.7 of 256.95 ms of `decode_parallel`; wider entries cost 2.7-3.1 ms 1T; 3.0% of runs close in one lookup | STOP on the bound | reopen at <=0.12 ns a lookup with the 4 KiB table kept |
| long-visit-pmu-readback.md:8,10 | LONG visit 46 cycles = 8.5-8.8 ns = 15.1-15.7 short codes; split floor 0.42-0.45, ordering 0.44-0.49, bytes 0.06-0.15; whole visit 4.1-4.2% of the fresh x4 call; control flow 1.8-2.0%; first touch 3,049-3,163 kernel cycles per 4 KiB page, 15.2-15.6 ms wall = 10.6-10.9% of the fresh call | EXPLANATION_REJECTED (headroom recorded, nothing promoted) | none |
| long-visit-pmu-registration.md | registration of the run above (P1-P9 predictions) | registered | (read back above) |
| long-visit-residual.md:7-9 | production kernel visit 15.7-17.1 short codes; control flow 0.65-0.70 (entry 0.20, length 0.19, 0.65 together); free control-flow ceiling 4.8-7.2% warm, 3.2-4.7% fresh; uniform-64B kernel equal warm, -9% fresh at 1T, nothing at 4T; strip construction 33 ns x 755k = 10.6%/6.9% if erased; construction alone 3.7%/2.4%; arena-free producer <=0.9% | STOP | i9 PMU split (not queued) |
| output-articles-followup.md:6 | owner-directed blog follow-up | process | none |
| output-reuse-i9-design.md:12 | design of `bench-output-reuse-i9` | registered | review, then owner decision |
| output-reuse-i9-readback.md:5,9-14 | kept buffer: later calls 0.894 [0.892, 0.896] x4, 0.923 distinct; first calls 0.999/1.000; frees charged 0.729/0.815; buffer alone is 67%/75% of the full saving; text 7.9 MB guard 1.109; holds 866 MiB between calls (69 before) | MATERIAL WITH GUARDS | owner API decision (#3899 later parked) |
| output-tail-as-scratch-post.md:8 | blog; the 4T disagreement (0.854 against 0.985) compared two decoders (unpinned Open against pinned Cells) | process | none |
| release-0-5-35-chain-receipt / -done / -history-readback / -published (:4) | 0.5.35 release; x4 10T 0.962, 6.09 GB/s (history) | preflight-pass / released / history-recorded / published | none |
| release-0535-retuned-sweep-readback.md, release-0535-sweep-adopts.md | 0.5.35 section 5c worker-count sweep records | records | none |
| returning-the-whole-output-published.md:6 | blog "When returning the output becomes the bottleneck" published | process | none |
| single-thread-fused-settle.md:7,9 | exact; VM null 1.0083/0.9958 (stop line 0.97); appending finished bytes is 90 of 102 ms (page faults); with block page request 0.923/0.931; with reused output 0.797/0.807 | null (STOP row 243) | i9 1T test; reusable buffer API needs owner |

### 2.2 23 December (24)

| delta:line | finding | verdict | next |
|---|---|---|---|
| alphabet-dag-literal-contraction.md:9-13 | equal-word monotonicity / co-lex LF-iterate law (0 violations: 112,568 small cases, 533 blocks / 89.3M pairs); a frozen 256-byte order removes 45.18% of m (Wikidata held-out), 44.50% (c00), 45.25% (c07): 2.3-2.5x `bipartite1Elim`, above `oracleAltElim` 41.9-43.3%; post-wiring constructors +1.993 to +7.065 ns/m VM (+0.559 to +1.931 i9), 1.30-2.32x the 0.872 ns/m saving ceiling (W0 = 0.294 ns/m) | STOP | reopen only if (1) m is cut before Pass 1, (2) a SIMD gather goes well below 0.35 ns/m on i9, or (3) a <=4 B encoding avoids doubling and O(m) compaction |
| contended-first-touch-readback.md:8,12 | E -0.5 ms against TAU 3.0; F 12.5 ms (8.7% of 143.6 ms); A 4.9 ms; F+A 17.3 ms (12.1%); removing all leaves ~126 ms (6.6 GB/s) | NO_CONTENTION_UNAVOIDABLE, STOP | none |
| contiguous-large-output-estimate-overshoot.md:7,22 | analysis of #3628's 1 GiB clamp / double decode | records | (#3628 landed) |
| contiguous-large-output-v0535-reconcile.md:7,14 | `src/lib.rs:1277` `attempt_budget(..., MAX_OUTPUT)` double-decode defect still live in 0.5.35 | records | CI and review for #3628 (done) |
| cost-map-reconciliation.md:7,9 | the planner was a 0.5.33 price list; the `decode_parallel` anchor timed the output free (44 of 194 ms); first touch was priced per row; **0.294 ns/row wiring is a paper estimate**; streaming has 6 workers, not 8; fresh forecast error +40.4% to +6.5% | reconciled | new scripts pass `release="0.5.35"`; one `stage-counters-i9` run at 0.5.35 with the output moved out of the timer |
| decode-into-i9-readback.md:12; decode-into-r5-i9-readback.md:11; decode-into-r5-i9-run.md | `decode_parallel_into`, repeat calls only | readbacks | owner decision (parked 24 Dec) |
| epoch-edge-scratch-ownership.md:7,9 | free release 1.005 [0.991, 1.020] x4; perfect block order <=0.7% x4, 0.5% distinct, 1.8% x1; fresh pages slow only the emit half (1.579), not the plan half (1.005) | STOP | **open: on the i9, MTF-to-chase costs 490M more cycles on the direct route than on the stream route, ~10 ms a call, unexplained**; add a kept-destination direct arm to `bench-stage-counters-i9` (not queued) |
| gap-unimodular.md:8-18 | adjacent differences by solving for absolute positions (unimodular for a single cycle); Lean 4.37.1; 12,211 oracle cases; 431 CRCs; 129 parity columns a block; "16,010 and 1,375 CPU-ms respectively exceed 1,049 CPU-ms credit" | STOP (explicit 32-bit coefficients, Krylov) | none |
| grothendieckian-synthesis--suffix-cut-union.md:8-18 | ordered union of cut distances; link stores 17,987,564 -> 9,651,248 (eight names a side); "at most 1.183 ms on paper against 2.974 needed" | STOP (overlap alone) | none |
| i9-path-and-deferred-ci.md | process | process | none |
| local-finish-schedule.md:8-14 | i9 bound: 4.2 of 136.5 ms x4 (6.8 of 232.2 distinct); 10 GB/s needs 39% off x4, so CPU work; early length cuts cross-worker finishes 290 -> 122 of 932, 0.987 [0.958, 1.019]; oracle 0.969; worker-owned teardown 1.007; magic pre-pass ~1.1% wall at 4 workers | STOP (teardown); bound recorded | lower per-block CPU |
| one-construction-a-block.md:7,9 | direct route built a block twice when capture was refused (>=4,096 RLE1 runs); walking the first construction 0.74-0.77 of planning; the 0.27 n cap refuses 21 of 948 full blocks of the dump prefix (Open faster on all, median 0.62); the raised cap was 51% slower at 4T on `runs` (settle search), fixed | candidate (#3935) | review, then queue row |
| open-admission-reconciliation.md:35 | mechanisms A-D reconciled; none moves Wikidata x4 | records | named continuations |
| opt-in-heavy-ci.md:8,29 | 8,739 runner minutes on 23 Dec, 6,604 heavy at 94 never-merged heads | process | (landed as #3955) |
| output-page-install.md:5,7,11 | UFFDIO_COPY of finished pages: 0.953 [0.915, 0.993] x4, 1.007 [0.968, 1.047] distinct; with settle-in-planning 6.7%; route ~5% slower on i9 | STOP | "retained ranks together with the early block length" (program-retained-ranks) |
| overnight-i9-deferred-ci.md | process | process | none |
| par-fused-lowt-0535-transfer.md:8,21; par-fused-lowt-readback.md:30 | `par_fused` low-thread transfer and readback | scoped promotion | (0.5.36) |
| schur-strip-complement.md:7,9 | exact factorization; `Open.steps - SchurT.steps == empty_both == final_lit` (1,920.1 Wikidata, 2,284.9 distinct); puts invariant; removing 1-step excursions (17.59%/22.52% of m_nl) deletes only `empty_one` steps; removing all excursions 1..4 (39.92%) leaves puts and put bytes identical | STOP | "Do not retry `S_lit` or short-excursion (k <= 4) stripping"; must hit the k >= 5 puts core (`over15`) or remove `empty_one` moves (29.7% of steps distinct) without an O(s) pass |
| sensed-remedy-single-acquisition.md:8,14 | `pressure_relief.observe` stopped at 12 of 34 linked PRs | process | own steps (a)-(c) |
| shared-cache-residual.md:7,9 | benchmark Wikidata has no full block on the fallback walk; 32 of 3,532 distinct blocks refused at 0.270-0.302 n by the 0.27 n cap, costing 2-3x Open; Open built up to three times when capture is declined; walking the existing construction 0.79; cap 0.30 n: 11 held-out refused blocks 53.2 -> 26.5 ms | records | `open-build-once` PR and i9; **chase 4.4x the L2 read misses a block on distinct data in a cache model, while the cost map prices every hop alike** |
| unit-price-drift.md:7,9 | stage prices transfer; admission did not (c00: 19 of 361 full blocks miss 0.27 n, 12.3% of time in Segmented, Open 0.45 of it; refusing scan 2.7%); rows per run record separates win from loss | records | nothing owed; do not queue `bench-admission-rows-i9` |

### 2.3 24 December (38 on 10ffe9de, plus 1 on 9792490c)

| delta:line | finding | verdict | next |
|---|---|---|---|
| alphabet-dag-checked.md:8-17 | Lean check of `returnWord` order; 372,993 additional deletions reconciled; compact 8-byte links take 1.0965x the 4-byte link storage (0.7310x with ...) | STOP kept | none |
| calling-thread-scratch-zeroing.md:7,9 | re-zeroed scratch is 170 MB on x1 1T; removing it 0.987 x1, 0.996-1.002 held out; #3994 replicated 0.917 [0.907, 0.928] | STOP | #3994's i9 run could add a consumer that reads the output |
| cell-return-trace.md:8-20 | 12,072,613 representative actions on Wikidata x1; matches 827,858 band ends; left-origin packed 2.009/1.929x stock through seal; optimal 32-name schedule 2.521/2.481x; four streams 1.451/1.465x; 0.5.35 screen needs <=0.762x | STOP | none |
| chunk-congruent-placement.md:8-17 | matched output: direct route 1.082-1.088 of the in-memory reader; with #3940, 1.005-1.019; the rest is fresh pages, 9-15% of a call, all in spelling; run metadata 4.2% of block time against a 2.9% check; oracle never cleared 0.97; own page tape 1.014 | STOP | "#3940's i9 run, then #3936's" |
| contiguous-large-output-landed.md:8-33 | #3628 PASS: x8 0.640 [0.633, 0.647] at 10T (0.27 s instead of 0.55 s); x4 0.997 [0.980, 1.013] | landed (now in 0.5.36, 8cc3954e) | register #3940 on top; do not multiply isolated ratios |
| decode-into-parked.md:8 | #3899 parked by the owner | parked | only a new owner decision reopens |
| decode-parallel-low-thread-i9-readback.md:8-28 | see §1.2 | ADMIT(u2) | (hold continues) |
| decoder-composition--chase-lane-drain.md:7,9 | 26.8%/28.3%/28.7% idle lane-steps; 12 lanes, 96 segments; ~270 cycles a segment; 1.018 at 192; best 0.995 against 0.97 | STOP; free segments <=1.3% | price a wider chase with its drain `L (H_L - 1) / N`; reopen only to fill idle lanes without new segments |
| difficult-block-fallback.md:7,9 | 288 windows / 9,849 full blocks, none over 0.27 n; off-program work 0.25%; the dump start is twice as dense (0.224 n against 0.123); benchmark 0.127 n typical | STOP (no budget) | judge #3935's 0.30 n cap knowing its gain is ~0.1% over a whole dump |
| enwiki-fallback-route.md:7,9 | folding seven letters cuts walk steps to 0.715 a row, but inversion is 1.26x; fold 1.1 ns/B; free fold 0.93-0.95 | STOP | target open and unheld; Huffman+MTF (32% of the call) unexamined on enwiki |
| explore--synth-operation-holes.md:7-9 | **#4010:** nested strip composition builds bands and dictionary without elimination, exact 233/233, 48% of the nodes, 1.97x the shipped constructor (2.10 after rescue; 0.832 needed), 2.57x mispredicts; the pricer accepts #3940's signature and rejects #3993's bodies; twin copies exact but leave 76% of link reads, bookkeeping 3.21x the chase (71.7 ms against 17.6 allowed) | STOP (both bodies) | "`Strips -> Bands` is still worth 39.8 ms of x1 CPU after the 3% bar. LZ77 copies (42.5 B a phrase against 7.89 B a visit) would be worth 96.2 ms as a free oracle, but need ranks at phrase ends; a constructor for those must cost under 85.7 ms. Price per-visit bookkeeping and mispredictions beside steps before writing another body." |
| fenced-prefix-links.md:8-25 | min-plus prefix code closure; C cuts 26.84% of held visits; stable 0.318/0.336 ns per physical row; fresh direct x4 1.074 [0.947, 1.223] and 1.063 [0.915, 1.223] | STOP (misses <=0.97) | none |
| fixed-trip-group-lookups.md:7,9 | 25 two-symbol lookups a group; 2.98 pairs a group miss the 10-bit root (~23 ns each); 1.033/1.037 against 0.970 | STOP | do not use the 43-59 ns per-run price as a budget |
| flush-bitmap-handoff.md:8-15 | bitmaps built at Huffman flush (exact): 0.9923/1.0065 against 0.970; free symbols+bitmaps ~1% of a 1T worker on #3940's front | STOP | none |
| front-written-rank-table.md:7,9 | (English Wikipedia, LF route) the MTF front writes the backward table as byte and rank: 0.934 [0.893, 0.976] at 1 worker, 0.978 [0.948, 1.009] at 4 | small gain, not put forward | walk still ~40% of the call; count minor faults in both arms |
| huff-run-end-rewind.md:7,9 | 0.9962/1.0064; oracle with exact batch counts 0.974/0.973; perfect run-end knowledge ~2.6% of Huffman, ~0.3% of a 1T decode | STOP | none |
| huffman-round-ceilings.md:7,9 | a boundary costs ~30 ns (14-19% of Wikidata Huffman); every boundary free is 1.4-1.9% of `decode_parallel` 10T, 4.2% of streaming | no lever | #3988 claimable for review and i9 |
| implicit-first-link.md:8-17 | V+E+J = m, I+E = m; 33.33% saved; 2.523/2.529x against 2.431x allowed | STOP (charged queue constructor) | none |
| one-sided-promises.md:8-18 | one directed record per product; held VM 1.034341/1.080485 against 0.762307 | STOP (paid constructor) | none |
| opt-in-heavy-ci-landed.md:6,8 | #3955 landed (bd5281b7) | process | "after" latency |
| ordered-phrase-column.md:8-21 | a stable phrase column inverts the first-return permutation (Lean); all-rise column cuts held m by 39.39% and raises bands 44.81%; translation 8.77/10.08 ns a run against 3.64 allowed | STOP | none |
| overnight-i9-readbacks.md:10-17 | #3628 PASS; **#3940 SMALL GAIN x4 0.960 [0.952, 0.967] / 0.967 [0.951, 0.983], distinct 0.987 / 0.988**; #3923 GUARD (text-x8 1.343, pattern 1.310; Wikidata x4 0.754) | readbacks | composition (program-retained-ranks) |
| owned-huge-first-touch.md:5,7,11 | one owner per 2 MiB extent: 0.875/0.927 (0.893/0.920 aligned); no free 2 MiB blocks 1.159; admission repair 1.023; guard misfired in 59/64 calls | STOP; owner ruled out i9 time | a repair must beat the 2.4-3.2 ms contention ceiling of 143.6 |
| radix-inline-wire.md:8-17 | 16 symbols cut <=8.70% of visits; single-add pairs 26.53%; 1.811/1.763 ns extra a row against 0.489 allowed | STOP (all three) | none |
| release-0-5-36-chain-receipt (:4), -published (:4,19), 0536-8t-attribution (:19), 0536-candidate-8cc3954e (:25), 0536-preflight-fail (:4, 06f2cce2), 0536-sweep-and-lowt-readback (:8-21) | 0.5.36 released at 8cc3954e (tag 89156737); sweep adopts nothing; `PROMOTE_LOWT_SCOPED`; `PAR_FUSED_SPARE_TO_THREADS` may rise to 7; text CPU at unpinned 3T +57% for 11% less wall | released | none for inversion |
| review-3992-wide-symbol-front.md:7,9 | B5 PASS; no Wikidata or text gain | review | `wide-symbol-front-i9` after 0.5.36 |
| schur-terminal-coordinates.md:7,9 | 2f - I + s strict splits; best constructor 0.9605 against 0.7510 required | STOP | a new attempt must remove active meetings or joins |
| schur-terminal-pairs.md:7,9 | bypassed 58,313 copies (8,530,318 B; 466,504 B descriptors); 827,858 bands matched; 1.37121x through seal, 1.01788x whole decode | STOP | reuse the certificate only with cheaper terminal state |
| seq-rank-settle.md:7,11 | sequential reader 1T: 0.914 [0.894, 0.958] / 0.916 x1; distinct prefix 0.928/0.944; pattern missed (1.01563); only one of four comparisons isolates the settlement | no hardware request | only on a changed, accepted producer |
| suffix-cut-union-integration.md:8-16 | >=2 logical link stores per cell, tie and group; full geometry rewrite 1.430 CPU ms a copy after a 3% saving | STOP kept | none |
| symbol-counted-jumps.md:7,9 | AVX2 code-length-at-every-bit + 4-codeword jumps: 1.81-1.92x; dense arithmetic alone 0.61; a boundary producer has 0.38 to spend | STOP | price new boundary producers against 0.38 |
| two-latency-and-port-kernels.md:7,9 | CRC XOR-only fold 1.06-1.09x, i9 <=1.4% of a call; spelling under the next chase 1.14-1.20x (0.77-0.79 only if every hop leaves L2); i9 chase ~0.98 ns a hop | STOP (both) | "nothing here is worth an i9 run" |
| wired-link-encoding.md:8-22 | link code is a step function of the source row (58.6 rows a run; <=41 runs in 64 rows); 3-byte link `next | run mod 64` or 18-bit `next`; self-contained link needs 26-30 bits; +0.37-0.61 ns a hop (3 B), +0.82 (18-bit); table -5.2% of walk time; best net ~0.5% | STOP | reopen on an i9 free oracle showing >=15% for a 3-byte stride, or a consumer that already holds the source row |
| **(9792490c)** fallback-page-links.md | see §1.2: 20-bit links -35% table; four designs miss; 1.164 text / 1.172 `e` at 10 workers; laps pattern-only 0.238 [0.160, 0.355] | packed arm STOP | `fallback-laps-i9-queue` idea card |

---

## 3. Open pull requests (99; 72 touch `src/` or `research/`: 25 src, 65 research)

"Inv" says whether the PR concerns an inversion stage of the Open/direct route: P1 = Pass 1, A = arena, E = eliminate, S = seal, W = wire, C = chase, Sp = spell, R1 = RLE1, CRC, Adm = admission, FB = fallback LF walk, F = front (Huffman/MTF), Out = output provisioning, Disp = dispatch/scheduling. The state column gives numbers from each PR-branch delta.

| PR | S/R | head branch | title (abridged) | Inv | state / numbers (PR-branch delta) |
|---|---|---|---|---|---|
| #586 | S- | docs/owned-writer-notes | cells_owned safety premise (comments, test-only assert) | no (Cells writer) | old |
| #762 | S- | perf/rle1-zero-shift | in-place RLE1 with no upfront shift (owned route) | R1 (owned route) | old |
| #861 | S- | perf/scanner-combined | pooled symbol buffers + seam window | F (scan) | old; 0.987 at 9T in noise |
| #879 | S- | perf/scan-batched-bits | one bit-count subtraction a batch | F | old |
| #909 | S- | bench/ideal-matrix-next | ideal-parts harness | no | old |
| #917 | S- | bench/zero-copy-floor | zero-copy floor recipe (held open) | no | old |
| #2768 | -R | bench/pooled-division-i9-r2 | run pin (do not merge) | no | pin |
| #2900 | -R | claude/project-thread-6i0qqh | T18 zero-payment Horn program on 233 blocks (n = 209,697,662, r = 15,141,602) | E (theory) | census |
| #2983-#2986 | -R | brief/* (drafts) | writer briefs: RLE1 entry templates, pinned-compiler write cost, emission write events, Open memory lifetimes | R1/Sp/A (briefs) | drafts |
| #3317, #3340 | SR | research/pool-osf-production-dispatch, research/pool-adaptive-dispatch | whole-block pool for `decode_parallel` (drafts) | Disp | #3317 BLOCK stands |
| #3633 | SR | research/deferred-tour-parallel-in-memory | #3612 deferred tour does not transfer to `BzReader::parallel` | C | STOP |
| #3634 | SR | research/reuse-memory-between-decodes | reusable decoder, caller buffers | Out | draft |
| #3637 | SR | research/pool-text-cpu-dispatch | runtime worker sizing, Segmented walk gate for text | Disp/FB | draft |
| #3647 | -R | claude/magical-hamilton-d1zfhe | ranked page from the eight-lens x4 dig | all (ranking) | research |
| #3653 | -R | research/reuse-output-slab-pool | MADV_FREE slab pool against caller buffers | Out | draft |
| #3655 | -R | research/write-output-once | 2 MiB pages + NT stores + in-register CRC | Sp/CRC/Out | KILLED |
| #3685 | SR | prototype/worker-resident-decode | `worker-resident` feature | Disp | not for merge (res/lent 1.014-1.022) |
| #3769 | -R | research/par-fused-breadth | breadth recipe | Disp | recipe |
| #3832 | -R | research/decoder-counterexample-search | SmallDec DSL, Z3, Lean, 233-block census | proof machinery | research |
| #3860 | SR | post-mtf-dispatch | per-block dispatch after MTF on recycled workers (off) | Adm/Disp | feature |
| #3869 | -R | claude/youthful-feynman-eeq0qb | drop composition while wiring | W | STOP |
| #3872 | -R | claude/zen-ritchie-51pp5x | reimagined decoder (P loses 12/12, median 1.0755; ceiling 11% free, ~4% realistic) + distinct retention (m/n 0.225 against 0.127) | all | STOP; "~52 ms fresh-store floor (838.8 MB at 16.14 GB/s) inside 143.6 ms" (PR#3872:...reimagined-decoder.md:9) |
| #3884 | -R | research/direct-prefault-128k-i9 | frozen three-arm 128 KiB follow-up | Out | SLOWER (§2.1) |
| #3899 | SR | claude/dreamy-keller-w8fxwc | `decode_parallel_into` prototype | Out | parked |
| #3913 | -R | research/two-strand-closure-algebra | two-strand / terminating-L-rank algebra of Psi_m | E/S | STOP ("76 ns per piece is 216.173 core-ms against a 120.565" budget; band-space literal composition shatters into 52.8/60.3 pieces a literal band; full Psi_{S_nl} dictionary 4.7x/6.6x, 174-190 KiB/blk; PR#3913:...two-strand-closure-algebra.md:15); reopen if a coordinate escapes id_S's 59-62% D1-break rate or Psi_{S_nl} avoids the 174-190 KiB/blk dictionary (PR#3913:...two-strand-closure-algebra.md:18) |
| #3914 | -R | research/tile-chain-zip | contract LF strip paths by partial directory joins (reproduces M1's 272,487 joins without a coordinate merge) | A/W | done; "Even free acquisition misses the frozen 3% overlap-adjusted model gate" (PR body) |
| #3916 | -R | research/radix-orbit | affine inverse-BWT orbits by quotient digits | C/Sp | STOP for Wikidata: zero exact hits in 431 blocks; >=170.099M escape hops remain, 226.232 ms at the atlas L2 rate against 154.911 ms deleted (PR#3916:...radix-orbit.md:10) |
| #3917 | -R | research/monotone-tier-cascades | ordered literal chains from monotone queues | W | STOP (23.19% visits) |
| #3919 | -R | research/diagonal-settlement | isolated RLE1 edits by terminal queue rank (12,026 edits placed in retained words across 233 blocks) | R1/S | STOP: "even free CRC on those bytes plus all RLE1 removed saves 0.7650% default and 0.7785% aligned" (PR#3919:...diagonal-settlement-integration.md:13-15); next: can sealing propagate the marked terminal coordinates without forward search? |
| #3922 | -R | research/hot-loop-chain-induction-setup | critical-path screen: `elim_seal` is 53.5% of R non-elimination time; STLF stalls on 258,670 inline bands | P1/A/S | keepers ~0.3-1.1% whole; production waits behind program-retained-ranks |
| #3923 | SR | research/stream-source-pool | whole-block pool over any Read | Disp | held (§1) |
| #3925 | SR | research/front-half-0535-stages | M1 retained-ranks (+129.4M Ir), M2 injective fast path (+22.2M), M3 AVX2 aa wiring (+19.9M Ir); -171.4M Ir together | P1/W | draft; B5 and i9 pending; composed into #3940 |
| #3926 | -R | research/spell-return-tail | copy branch counts; BM11 over BM8 0.166 ms | Sp/E | keep; no production nomination |
| #3927 | -R | research/cap-heads | dense Open admission bound | Adm | stop at 0.212% modelled wall room |
| #3930 | -R | research/mtf-bitmap-gated-pair | gated multi-literal MTF (1.0117x / 1.0312x) | F | STOP |
| #3935 | S- | fix/direct-route-one-construction | construct once; admit to 0.33 n | Adm/A | candidate; gain confined to dump start |
| #3936 | -R | research/output-residency | retained ranks for the deferred tour (arm R 0.981 [0.969, 0.993] x4, 0.995 distinct) | C/Sp | waits for the i9 |
| #3940 | SR | research/program-retained-ranks | MTF front writes Pass 1, default on | **P1** | held; SMALL GAIN i9 |
| #3956 | -R | claude/magical-gauss-4vzeik | Blood and a sized tape for induction | E | STOP; owner closed |
| #3965 | SR | claude/decode-parallel-low-thread-pool | `decode_parallel` on 1-7 threads | Disp | held; ADMIT(u2) |
| #3976 | -R | claude/project-thread-8opbpn | selector-run boundary price (~30 ns) | F | no lever |
| #3977 | -R | claude/project-thread-j1dqm6 | Huffman stride table 1.0635/1.0398 | F | STOP |
| #3980 | -R | research/literal-gap-packets | one spell dispatch a word from literal gaps (0.7-0.9% CPU; 2.2% free) | C/Sp | STOP |
| #3982 | -R | research/open-word-slack | private return-word ends against BM8 (ideal 12.71% of store bytes; real 2.79%) | E | STOP |
| #3984 | -R | claude/project-thread-tbzmzj | selectors several to a shuffle | F | STOP |
| #3986 | -R | claude/project-thread-1nnmv1 | byte-stepped boundary automaton 1.110 | F | STOP |
| #3987 | SR | claude/project-thread-pioo0h | call scratch supplied once (27% fewer faults beyond output) | Out | parked by owner |
| #3988 | SR | claude/project-thread-wrfyy2 | 11-bit root for heavy-tail tables | F | review and i9 pending |
| #3989 | -R | claude/gallant-tesla-sf7apr | front-ranks on recycled buffers (0.957-0.959) and the sequential reader | P1 (other readers) | STOP, STOP |
| #3990 | -R | claude/project-thread-5a5okj | carried rank packet | F/P1 | STOP |
| #3991 | -R | claude/project-thread-yu59d7 | header-priced table arity | F | STOP |
| #3992 | SR | claude/project-thread-w67n30 | wide-symbol front + short RLE1 pieces | F/R1 | B5 PASS; no Wikidata gain |
| #3994 | -R | research/settled-front-ranks | front writes Pass 1 for pooled, streaming, 1T (0.918 pooled) | P1 (other readers) | research; continued by #4027 |
| #3996 | -R | research/elim-order-schedules | exact elimination schedules | E | STOP; held to 16:11Z |
| #4001 | -R | research/open-one-side | one-sided BM8 reservations (0.01493% against a 6% threshold) | E | STOP |
| #4002 | -R | research/long-phase-fold | same-phase LONG folding (0.77%/0.64%) | Sp/CRC | STOP |
| #4003 | -R | research/long-pair-replay | LONG pair replay 1.2030x (ceiling 5.744% -> 2.174% after charges) | Sp/CRC | STOP; 0.166 ns/code of slack |
| #4007 | -R | research/lf-text-anchors | text-spaced anchors from cyclic runs: fully paid 8 and 32 took 5.798x / 10.737x control on fresh direct x4; at 4.45 ns a probe, the regular spacing model gives "at most 0.942% whole savings" (PR#4007:...lf-text-anchors.md:16-18,24-26) | C (Open route anchors) | STOP; "Faster primitives and irregular clocks remain open" |
| #4017 | -R | research/suffix-quota-links | suffix publication: 27.14% fewer visits and emissions; wire ratios 2.100/2.125 need 1.707/1.742 ns saved a cut in spelling; the identical-byte short control gives 0.429/0.550 (PR#4017:...suffix-quota-links.md:15-20) | W/C | STOP |
| #4020 | -R | explore/run-text-fold | variable-length prefix groups: exact minimum; two runs can require n cells | C | STOP (bound only) |
| #4021 | -R | claude/sleepy-galileo-oz7iki | review of seq-rank-settle: NOT FIT TO QUEUE (pinned producer loses on `-2` files, 1.170/1.173) | R1 (sequential reader) | review |
| #4024 | -R | claude/project-thread-jgmied | prefix-group decoder: 12.36x Open `invert_runs`; 55 ns a contact; 5.9x Open's band count | C/all | STOP |
| #4025 | SR | claude/project-thread-2cx2br | scanner reads input in place | F (scan) | held by scanner-window-composition |
| #4026 | -R | claude/project-thread-ed4kd9 | sibling span tags: exact, leave 70.1% of link reads; worth 35.5 ms by #4010's copy pricing; bookkeeping 3.38x the chase, 71.0 ms against 24.9 allowed | C/Sp | STOP |
| #4027 | SR | claude/project-thread-cp6up7 | settled front for streaming, pooled, 1T (off by default) | P1 (other readers) | held |
| #4028 | SR | claude/project-thread-xl934h | 2 and 3 workers use Open | Disp | held |
| #4029 | -R | claude/project-thread-ac5ahx | revisit-copy tour: 82.96M itinerary classes floor, 37.7x, ~7.4 s x1 against 187 ms | C/Sp/all | STOP |
| #4033 | -R | research/lf16-boundary-carry | whole-record LF16 constructors (1.060 / 1.025) | FB | STOP |

**The other 27 open PRs touch neither `src/` nor `research/`.** They are process, docs, bench and frontier changes:
- #137 pre-commit autoupdate
- #690, #790, #806, #2891, #2905 docs and journal
- #1601, #3219, #3220, #3537, #3909, #3979 frontier tooling and cards
- #3455, #3758, #3774, #3862, #3937, #4023 workstation and recipe-key tooling
- #3483, #3539 release recalibration pins
- #3728 sweep deltas
- #3783 History captions
- #3995 settled-front-ranks i9 card
- #4015 depart-latency (holds `frontier/tools/swarm.py`)
- #4019 #3992 run card
- #4034 0.5.36 History records (x4 10T 1.003 [0.987, 1.018], 6.10 GB/s)
- #4035 queue row for the 2-3 thread streaming i9 run at 79c7d558

None concerns an inversion stage.

---

## 4. Claim cards at 9792490c (supplement)

There are 460 cards: 324 done, 67 dropped, 6 review, 28 open, 24 idea, 11 blocked.

Non-terminal cards relevant to inversion, with statuses and owned paths quoted from `cards/<id>`:

| card | status / priority | owned paths | gist |
|---|---|---|---|
| branch-misprediction | open, P1 | research/explorations/branch-misprediction/, docs/journal/2026-12-19-branch-misprediction.md | from i9 stage counters (#3718): induction loses 28% of slots (14.43 BrMiss/kB), spelling 35% (15.63 BrMiss/kB) to bad speculation; #3926 found BM11 over BM8 only 0.166 ms |
| hot-loop-chain-spelling-production | open, P2 | **src/open/out_tail_tour.rs, src/open/out_tail_tour/program.rs** | port P6/T5 (2x in-loop LONG + AVX2 32B/64B leaf, SSE2 P7/T6 fallback); must confirm >=1.5% whole decode; its antigravity lease lapsed 20 Dec |
| hot-loop-chain-wiring | open, P2 | research/explorations/hot-loop-chain-wiring/ | `wire_xor_edges` / `wire_fwd_edges` (src/open.rs ~1417), `OutQ::wire_*`; wiring-internal ceiling <=1.8-1.9 ms wall of 3.2 ms (D:2026-12-22-explore--psi-closure-decay-2.md:7) |
| hot-loop-chain-induction-setup | open, P2 | research/explorations/hot-loop-chain-induction-setup/ | strip setup, gap nodes, bands, bottoms (`src/open/endpoint/out_scratch_flat.rs`); #3922 recorded |
| single-thread-fused-settle | open, P1 | src/lib.rs, research/explorations/single-thread-fused-settle/ | 1T route; VM null; #3909 calls it obsolete as P1 demand |
| open-build-once | idea, P1 | src/open.rs, src/open/out_tail_tour/program.rs, src/open/dense.rs, src/open/b5.rs, src/placed/contiguous.rs, src/parallel.rs, research/... | #3935; cap 0.30 n; gain ~0.1% over a whole dump |
| front-ranks-adopt-i9-queue | idea, P2 | bench/workstation-queue.txt | i9 adoption record for #3940 |
| sparse-trigram-direct-induction / -period-grammar / -staged-induction | idea, P2 | research/permutation-constructor-probes/sparse-trigram-*/, atlas constructors 2026-12-01 | first paid direct constructor of the top-trigram labelled FL first-return product (PR #2965); the latter two wait on the direct contract |
| threaded-open-emission-few-blocks | idea, P3 | src/open/lanes.rs | in-block cut-glue threaded emission for few-block files (not the x4 10T route) |
| fallback-laps-i9-queue | idea, P2 | bench/workstation-queue.txt, .just/fallback-laps-i9.just, Justfile | new at 9792490c (fallback only) |
| interleaved-walks | blocked, P3 | research/explorations/interleaved-walks/ | two-block walk interleave (what remains of walk-shape) |
| fallback-walk-footprint | blocked, P2 | src/open.rs, src/parallel.rs, src/bwt.rs | text fallback-walk contention (k = 8: W x1.354 with 10 cores against 8) |
| instruction-count-ideation-round4 | blocked, P2 | research/explorations/instruction-count-ideation-round4/ | blocked until `stage-counters-i9` is done |
| worker-resident-decode-followup | blocked, P2 | research/explorations/worker-resident-decode-followup/ | resident is not faster than lent (1.014-1.022) |

---

## 5. Mechanisms: LIVE, recently STOPPED, open or promising

### 5.1 LIVE: do not duplicate (hold-protected at 15:03:56Z)

| mechanism slug | hold, expiry | stage | current number | what the climb must not do |
|---|---|---|---|---|
| program-interval-meta-in-retained-coordinates (`front-ranks`, `program-ranks`, shared `ret_start`) | program-retained-ranks, 24T21:02:49 | MTF -> Pass 1 (Pass 1 is 34.5 ms x1, 9.8%) | i9 x4 0.960, distinct 0.987; VM 0.901/0.929 | build another Pass-1, run-record or `ret_start` producer; it may draw on 3e28f5db |
| settled-route-first-pass | settled-front-ranks, 25T00:32:05 | the same front for `BzReader::parallel`, stream and 1T | 0.949/0.955 VM | port the front to other readers |
| right-end-elimination-schedule-conjugation | elim-order-expensive-steps, 24T16:11:45 | eliminate | STOP (~0.5% ceiling) | search exact elimination schedules again |
| exception-free-padded-forward-psi-lines | forward-psi-lines (codex), 25T08:32:39 | Segmented fallback | relay STOP (`e` 1.248); final design frozen in REPAIR.md | forward Psi successor groups on the fallback route |
| source-slab-histogram-seam-recode | lf16-boundary-carry (codex), 25T08:38:46 | LF16 fallback constructor | STOP 1.060/1.025 | LF16 whole-record constructors |
| chunked-source-whole-block-pool; bzreader-parallel-dispatch | stream-source-pool, 25T00:45:51 | `BzReader::parallel` dispatch | VM 0.892; i9 GUARD | pool dispatch |
| scanner-window-pool-interaction | scanner-window-composition, 25T01:34:38 | scan | 2x2 pending | in-place scanner window |
| low-thread-open-routing | low-thread-open-unification, 25T01:55:39 (owns src/parallel.rs, src/lib.rs, src/read.rs) | 2-3 worker routing | i9 row queued (#4035) | edit those three src files in a handoff |
| decode-parallel-low-thread-pool | decode-parallel-low-thread-pool, 25T06:36:28 | `decode_parallel` 1-7 threads | ADMIT(u2) | low-thread pool for `decode_parallel` |
| release-0536, workstation-queue, CI and swarm process | release-0-5-36, low-thread-worker-only-i9-queue, opt-in-heavy-ci, depart-latency | process | none | touch bench/workstation-queue.txt, bench/release-chain.toml, CI or swarm files |
| paid-hole-climb-rounds | ours, 25T14:50:56 | all | none | none |

Released at about 15:00Z: `paired-nibble-lf-page-links` and `lf-translation-lap-copy`. These are now STOP records (packed arm) or an idea (laps, pattern-only), not live.

### 5.2 Recently STOPPED: do not retry unchanged

Grouped by the stage whose budget they spent. "Bar" is the frozen requirement each missed.

**Construction (arena 9.8 + eliminate 32.7 + seal 10.8 ms x1, plus Pass 1 34.5)**

| mechanism | paid result against bar | reopen condition | source |
|---|---|---|---|
| nested strip composition (Strips -> Bands without elimination) | 1.97x constructor (2.10 after rescue) against 0.832; 48% of nodes; 2.57x mispredicts | cheaper per-node bookkeeping and mispredicts priced first | D:...synth-operation-holes.md:7,9 |
| alphabet-DAG literal chain contraction (45% of m) | constructors 1.30-2.32x the 0.872 ns/m ceiling; compact 8-byte links 1.0965x storage | m cut before Pass 1; SIMD gather <0.35 ns/m; <=4 B encoding | D:2026-12-23-alphabet-dag-literal-contraction.md:11,13; D:2026-12-24-alphabet-dag-checked.md:14-17 |
| Schur strip complement (`S_lit`, excursions k <= 4) | removes only `empty_one`; puts invariant | must hit the k >= 5 puts core or remove `empty_one` without an O(s) pass | D:2026-12-23-schur-strip-complement.md:7,9 |
| Schur terminal coordinates | 0.9605 against 0.7510 | remove active meetings or joins | D:2026-12-24-schur-terminal-coordinates.md:7,9 |
| Schur terminal pairs | 1.37121x through seal; 1.01788x whole | cheaper terminal state | D:2026-12-24-schur-terminal-pairs.md:7,9 |
| two-strand band composition / non-literal quotient | 216.173 against 120.565 core-ms | escape id_S's 59-62% D1-break rate, or avoid the 174-190 KiB/blk dictionary | PR#3913 |
| gap-unimodular solve | 16,010 / 1,375 CPU-ms against 1,049 credit | none | D:2026-12-23-gap-unimodular.md:17-18 |
| mixed-Rauzy cut merge (suffix-cut-union) | <=1.183 ms against 2.974; 1.430 CPU ms a copy | none | D:2026-12-23-grothendieckian-synthesis--suffix-cut-union.md:17-18; D:2026-12-24-suffix-cut-union-integration.md:15 |
| tile-action bundled first exit (cell-return-trace) | 2.009/1.929x; 2.521/2.481x; 1.451/1.465x against <=0.762x | none | D:2026-12-24-cell-return-trace.md:16-20 |
| BM8 private word ends (open-word-slack) | real 2.79% of store bytes (ideal 12.71%); +843,073 tape bytes | none | PR#3982 |
| one-sided BM8 reservations (open-one-side) | 0.01493% against a 6% threshold | another source of initial credit | PR#4001 |
| exact elimination schedules | ~0.5% ceiling | (1,1) contractions emitted while building lists for <~6 us a block | PR#3996:9 |
| Blood / sized tape for induction | STOP; owner closed | none | PR#3956 |
| stable phrase column | m -39.39%, bands +44.81%; 8.77/10.08 ns a run against 3.64 | none | D:2026-12-24-ordered-phrase-column.md:19-21 |
| pull-form literal pair / successor-class bitset | net below the 2 ms bar (free ceiling 4.2 ms) | producer that knows B-band extents; spelling pair fast path | D:2026-12-22-explore--psi-closure-decay.md:7,9 |
| literal-continuation band merging | 0.3-0.55 ms wall gross | none (price at 3.5-8 ns a band) | D:2026-12-22-explore--psi-closure-decay-3.md:9,11 |
| strip without an arena node | arena-free producer <=0.9% | none | D:2026-12-22-long-visit-residual.md:7 |
| induction-setup keepers | ~0.3-1.1% whole | waits behind program-retained-ranks | PR#3922 |
| cap-heads admission sum | 0.212% modelled wall room | reuse if another producer pays | PR#3927 |

**Wire and links (wire 13.3 ms x1)**

| mechanism | result | source |
|---|---|---|
| radix prefix u32 during wire | 1.811/1.763 ns a row against 0.489 | D:2026-12-24-radix-inline-wire.md:14-17 |
| band-structured link encoding (3 B, 18-bit) | +0.37-0.61 / +0.82 ns a hop; best net ~0.5% | D:2026-12-24-wired-link-encoding.md:17-22 |
| min-plus prefix code closure (fenced-prefix-links) | 26.84% of visits cut; x4 1.074/1.063 | D:2026-12-24-fenced-prefix-links.md:14,24-25 |
| predecessor-address prefix (implicit-first-link) | 2.523/2.529x against 2.431x | D:2026-12-24-implicit-first-link.md:16-17 |
| open-directed promised slots | 1.034/1.080 against 0.762 | D:2026-12-24-one-sided-promises.md:17-18 |
| selective suffix budget wire (suffix-quota-links) | 27.14% fewer visits; needs 1.707/1.742 ns a cut, gives 0.429/0.550 | PR#4017 |
| monotone tier cascades | 23.19% of visits | PR#3917 |
| bitmap quotient strip paths (tile-chain-zip) | even free acquisition misses the 3% overlap-adjusted gate | PR#3914 body |
| drop composition while wiring | STOP | PR#3869 |
| wiring-internal changes | <=1.8-1.9 ms wall of 3.2 ms | D:2026-12-22-explore--psi-closure-decay-2.md:7 |

**Chase and tour (chase 42.6 ms x1)**

| mechanism | result | source |
|---|---|---|
| more segments against lane drain | 26.8% idle; 1.018 / best 0.995 against 0.97; free <=1.3% | D:...chase-lane-drain.md:7,9 |
| chase prefetch under spelling | 1.14-1.20x; i9 chase ~0.98 ns a hop | D:2026-12-24-two-latency-and-port-kernels.md:7,9 |
| twin copies | 3.21x the chase; 71.7 ms against 17.6 allowed | D:...synth-operation-holes.md:7 |
| lockstep sibling span tags | 3.38x; 71.0 ms against 24.9 allowed (value 35.5 ms) | PR#4026:7,9 |
| online revisit-copy tour | 82.96M itinerary classes floor; 37.7x; ~7.4 s x1 against 187 ms | PR#4029:7,9 |
| prefix-group ordered-queue decoder | 12.36x Open `invert_runs` | PR#4024 |
| sibling-crossing grammar (run-text-fold) | bound: two runs can need n cells | PR#4020 |
| radix orbit (quotient digits) | 170.099M escape hops, 226.232 ms against 154.911 deleted | PR#3916:10 |
| ground-up A / B / C | 1.77x/3.52x; <=7.3%; <=3.0% | D:2026-12-22-ground-up-decoder.md:7 |
| reimagined P / Q | P 1.0755 (12/12 losses), ceiling ~4% realistic | PR#3872 |
| deferred tour on `BzReader::parallel` | STOP | PR#3633 |
| block order / scratch ownership / teardown / early length | <=0.7% x4; 1.007; 0.987 | D:2026-12-23-epoch-edge-scratch-ownership.md:7; D:2026-12-23-local-finish-schedule.md:9-10 |
| text-spaced anchors from cyclic BWT runs | 5.798x/10.737x on fresh direct x4; spacing model <=0.942% whole | PR#4007:16-26 |

**Spelling, RLE1, CRC and output (spell+check 127.8 ms x1: first touch 41.3, CRC 10.1, stores 3.6)**

| mechanism | result | source |
|---|---|---|
| literal gap packets | 0.7-0.9% CPU (2.2% free producer) | PR#3980 |
| tile-phase LONG fold | 0.77% / 0.64% | PR#4002 |
| unedited LONG pair replay | 1.2030x; ceiling 5.744% -> 2.174% after charges; 0.166 ns/code of slack | PR#4003:6,8 |
| CRC sparse Frobenius / XOR fold | 1.06-1.09x; i9 <=1.4% | D:2026-12-24-two-latency-and-port-kernels.md:7 |
| uniform-64B spelling kernel | equal warm; -9% fresh at 1T only | D:2026-12-22-long-visit-residual.md:7 |
| LONG control-flow removal | 1.8-2.0% (PMU); free 3.2-4.7% fresh | D:2026-12-22-long-visit-pmu-readback.md:8; D:2026-12-22-long-visit-residual.md:7 |
| write output once (2 MiB + NT + in-register CRC) | KILLED | PR#3655 |
| output provisioning family | prefault 128k SLOWER 0.9911/1.0103; block prefault 1.0373; K2 NT stream STOP; UFFDIO_COPY 0.953/1.007; owned huge first touch 0.875/0.927 but 1.159 fragmented (owner ruled out i9); chunk-congruent placement STOP; calling-thread scratch zeroing 0.987; first touch F+A 17.3 ms unavoidable | §2 rows |
| `decode_parallel_into` / call scratch | parked by the owner | D:2026-12-24-decode-into-parked.md:8; PR#3987 |

**Front, Huffman and MTF (scan+Huffman 41.6, MTF+RLE2 32.5 ms x1)**

| mechanism | result |
|---|---|
| finished (rank, run) handoff | <=1.7 of 256.95 ms |
| flush bitmaps | 0.9923/1.0065 |
| carried rank packet | 0.971-0.995 |
| gated multi-literal MTF | 1.0117x/1.0312x |
| stride table | 1.0635/1.0398 |
| boundary automaton | 1.110 |
| symbol-counted jumps | 1.81-1.92x |
| fixed-trip groups | 1.033/1.037 |
| run-end rewind | 0.9962/1.0064 (oracle 0.974) |
| selector shuffle | STOP |
| run-charged arity | STOP |
| all boundaries free | 1.4-1.9% of 10T |

**Admission and fallback**

| mechanism | result |
|---|---|
| difficult-block fallback | no budget; 0 of 9,849 blocks over the cap |
| enwiki fold | 1.26x |
| LF16 boundary carry | 1.060/1.025 |
| 20-bit page links | 1.164/1.172 |
| raising the admission cap | ~0.1% over a whole dump |

### 5.3 Open or promising: compose with these via `draws_on`; do not duplicate

| mechanism / record | why open | number | how to use it |
|---|---|---|---|
| **#4010 hole `Strips -> Bands`** (explore--synth-operation-holes@e7c6cb45, already in our lease's draws_on) | the only recorded construction-side hole above the bar | 39.8 ms x1 after the 3% bar; nested strip composition needed <=0.832x and got 1.97x | a new mechanism must beat the 0.832 constructor ratio with mispredicts priced (D:...synth-operation-holes.md:7,9) |
| **#4010 hole LZ77 phrase copies** (ranks at phrase ends) | largest recorded free-oracle ceiling | 96.2 ms x1 free oracle; constructor must cost <85.7 ms; 42.5 B a phrase against 7.89 B a visit | every copy route so far (twins 3.21x, siblings 3.38x, revisit 37.7x, prefix groups 12.36x) failed on per-visit bookkeeping or itinerary classes; PR#4029:9 says the remaining route needs "sharing coarser than an itinerary class, which brings back #4010's unsolved exit rank at each phrase end" |
| #3940 `front-ranks` + #3925 M1-M3 + #3628 (landed) | composed stack in acceptance | i9 0.960 x4 | the baseline variant a candidate must be timed against if it touches Pass 1 or wiring; draw on 3e28f5db |
| #3936 arm R (retained ranks for the deferred tour) | waits for the i9 | 0.981 [0.969, 0.993] x4, 0.995 distinct (VM) | composes with program-retained-ranks (its `ret_start`) |
| epoch-edge unexplained ~10 ms (490M cycles MTF-to-chase, direct against stream, i9) | unexplained and unheld | ~10 ms a call (~7% of 136 ms) | a measurement question, not a mechanism; may hide a direct-route cost (D:2026-12-23-epoch-edge-scratch-ownership.md:9) |
| chase L2 misses on distinct data (4.4x in a cache model) | the cost map prices every hop alike | unpriced | pricing gap for held-out layouts (D:2026-12-23-shared-cache-residual.md:9) |
| hot-loop-chain-spelling-production (P6/T5 port) | card open, unheld (lease lapsed 20 Dec) | the card projects "~2.0-3.2% whole-decode gain" from P6 -18.6% `Program::spell` / T5 -14.5% `out_tail_tour` (cards/hot-loop-chain-spelling-production:20); stop test <=0.985 | owns two src files. **Possibly stale:** #3858 (merged 2026-12-21, "S* worker-kernel composition as the default decoder path") followed the lapsed `worker-kernel-stack` lease (ranks 4-7: P6/T5 + literal-storm), and D:2026-12-22-long-visit-residual.md:7 says pre-P6 times price "a kernel no default route runs". Verify before counting it as headroom |
| hot-loop-chain-wiring | card open, unheld | wiring-internal <=1.8-1.9 ms wall | below the bar alone |
| sparse-trigram direct / period-grammar / staged induction | idea cards (P2), PR #2965 | "The reference sparse-trigram product has 2.832 M held-out visits instead of 13.525 M ... but at registration had no paid online induction constructor" (cards/sparse-trigram-direct-induction:23) | an alternative first-return representation with a recorded visit cut (-79%); no paid constructor yet; check its later records (v4/v5) before investing |
| branch-misprediction | open P1 | induction 28%, spelling 35% of slots lost | a mispredict-free construction is the stated obstacle in #4010 and #3996 |
| m cut before Pass 1 (alphabet-DAG reopen condition 1) | unbuilt | 45% of m static; saving ceiling 0.872 ns/m post-wiring | would need an exact pre-Pass-1 contraction; not priced as a whole-call hole |
| #3922 STLF stalls in `elim_seal` | production waits behind program-retained-ranks | ~0.3-1.1% whole | micro, below the bar |

---

## 6. Not covered

- I did not read investigation READMEs, registers or results beyond the deltas. The exceptions are the forward-psi-lines checkpoint (`REPAIR.md`, `results/relay-paid.txt`, `results/repair-price.txt` at c16fa0ba) and the PR-branch deltas listed in §3. I did not open the other live checkpoints' files beyond their deltas.
- I did not read PR bodies before #3600 beyond their first ~520 characters, nor any PR's CI state, review comments or the numbers of unmerged commits.
- I parsed all 460 claim cards for status and owned paths, but read the question text only for the 17 inversion-relevant cards in §4.
- I did not map deltas before 22 December, or `dead-ends.tsv` rows before 22 December. Rows added since then were cross-checked; the #3904 full-file rewrite was excluded as non-new.
- I did not inspect the 55 expired-unreleased leases' checkpoints or confirm whether their PRs are closed.
- I did not run `frontier.py` (brief, holds or evidence), any timing, or any build.
- The 0.5.35 release figures (x4 10T 0.962, 6.09 GB/s) and the #4034 History figures (1.003 [0.987, 1.018], 6.10 GB/s) were taken from my reading of the release deltas and the PR, without re-deriving them.
- The figure "2.832M held-out visits against 13.525M" comes from the card text (cards/sparse-trigram-direct-induction:23). I did not read PR #2965, or the card's "Integrated v4/v5" follow-ups beyond that line.
- The local clone is shallow (80 commits), so master history before ~22 Dec was not walked. For #3814 and #3858 I used `gh api` only, for their titles and merge dates. Whether the P6/T5 spelling port is already in the default is an open question, not a finding.
