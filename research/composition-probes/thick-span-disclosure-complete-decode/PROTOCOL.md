# Protocol: Thick-Span Disclosure in the Complete BWT Decode

- **Investigation:** `decoder-composition--thick-span-disclosure-complete-decode`
- **Mechanism:** `thick-span-disclosure-exterior-composition`
- **Status:** Frozen before any benchmark or census data is collected.
- **Draws on:**
  - `7f0f274ba071566975780c1eaa61e3af0d83e7ae:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0535-independent-disclosure-order.md`
  - `aa2eacc94220aafe390de37b9636787ea7cb3898:research/synthesis/insert/README.md`
  - `aa2eacc94220aafe390de37b9636787ea7cb3898:research/synthesis/exterior/README.md`
  - `200186fd0234a0db12d90deb406c906b9c2b489a:docs/journal/2026-12-12-swarm-choices-after-persistent.md`

## 1. Question

1. **Complete-decode replacement:** Can thick-span disclosure (`7f0f274b` / `aa2eacc9`) replace work in a complete bzip2 BWT decode—charging input-coordinate availability (`A6a`), width ordering, dynamic predecessor queries and directory maintenance, thick-span joins (`A6b`), band rank compaction/sorting, exterior wiring (`A6c`), exterior walk (`A7`), and RLE1+CRC32 delivery (`A8`)—compared head-to-head against matched shipped `Open`?
2. **Threshold sweep (`LIMIT ∈ {16, 4, 1, 0}`):** At `LIMIT = 16`, thick-span disclosure produces the exact same 816,102 response bands and 26,567,581 exterior rows as `Open`'s `endpoint.rs` (`A6b`), so it can only replace `A6b`. Does widest-first disclosure's 1.73–3.08× step reduction unlock lower thresholds (`LIMIT = 4, 1`) or complete elimination (`LIMIT = 0`, where `outq`, wiring, `edges[0..m]`, and the exterior walk are all eliminated)?
3. **Unexpanded evaluator interface & elimination accounting:** What exact compressed object can thick-span disclosure hand to a downstream evaluator without first expanding it? For each stage and representation, distinguish **elimination** from **moving**, **deferring**, or **sharing** the cost, and quantify any joint construction–evaluation opportunity (including break-even targets for a downstream evaluator).

## 2. Closest Prior Attempts (Prior-Attempt Rule)

- **`7f0f274b` / `aa2eacc9` (`insert/README.md`, `exterior/README.md`):** Proved the arbitrary-order disclosure insertion law and strict-record join count (`R + C`), verified 865,946 widest-first joins at `LIMIT = 16` (15,886,785 at `LIMIT = 0`) and band-for-band identity with endpoint induction (`same.cpp`) across 431 Wikidata blocks, and constructed the 4-letter quadratic counterexample (`ladder.hpp`). Explicitly left timings, exterior integration, sorting, and delivery unpriced.
- **`permutation-constructor-golf--residual-elimination-margin-price` (`frontier/dead-ends.tsv:139`):** Priced `Open`'s own `endpoint.rs` across `LIMIT ∈ {16, 3, 2, 1, 0}` on the 233 large Wikidata blocks (`LIMIT = 0` took 27.44M endpoint steps, 914.7 ms A6b, 3.54× production C+E; `1 -> 0` cost 8.26× the walk saved).
- **`OpenCells LIMIT tuning` (`frontier/dead-ends.tsv:77`):** Showed `LIMIT = 16` is the Pareto optimum for `Open`'s `endpoint.rs` on both Wikidata and text.
- **`rauzy-output SLP-during-emission` (`frontier/dead-ends.tsv:14`):** Showed expanding an SLP lazily during emission with `copy_within` is 1.08× slower than flat L2 spelling (naive DFS 1.56× slower).

**What changes here:**
1. First fully paid, exact `#![forbid(unsafe_code)]` Rust integration of thick-span disclosure into the complete `origin/master` `Open` pipeline (`construct_first_slot8` + `outq` + `wire_fwd`/`wire_xor` + `lanes::walk` + `Rle1` + `Crc32`), charging every stage and working set.
2. Direct structural improvement (**`TS-Linked`**) that eliminates two avoidable `aa2eacc9` costs—both `table()` sorts (via O(1) doubly-linked F/L band lists) and all inner-loop `prev()` predecessor queries (`2R + 2*joins -> 2R` queries), plus O(R) bucket width sorting, sparse-dirty directory resets, and inline16 join packing—paired with a compact L2-resident sparse directory (**`TS-BTree`**) to separate implementation artifacts and memory-footprint effects from the irreducible cost of arbitrary-order disclosure.
3. Matched threshold comparison (`LIMIT ∈ {16, 4, 1, 0}`) of `TS-Linked` directly against `Open`'s `endpoint.rs` at the same thresholds, including full `LIMIT = 0` SLP decode (`outq`/`wire`/`walk` completely absent) with both unexpanded DFS and memoized flat expansion.
4. Quantitative audit of the exact unexpanded SLP + band interface (DAG sharing, band reuse, distinct vs expanded bytes, break-even evaluator targets).

## 3. Exactness, Safety, and Guard Contract

All code is `#![forbid(unsafe_code)]`, lives strictly inside `research/composition-probes/thick-span-disclosure-complete-decode/`, and makes zero changes to `src/` or shipped defaults. Every correctness check below must pass before any timing is accepted:

1. **Full 431-block Wikidata parity:** Reconstruct pinned `wikidata.bz2` from `origin/bench-data` windows (`w00.bin..w11.bin`), verify exact SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`bench/wikidata.json`). Every arm at every tested `LIMIT ∈ {16, 4, 1, 0}` must reproduce byte-exact BWT output and exact RLE1+CRC32 block output matching `mibz2` (`bwt::walk` + `rle::Rle1` + `crc::Crc32`) on all 431/431 blocks (233 large Open blocks + 198 remaining blocks).
2. **Band-for-band structural identity:** On all 431 blocks at `LIMIT ∈ {16, 4, 1}`, verify that `TS-Ref`, `TS-Linked`, and `TS-BTree` emit the exact same band count, exact same `(l_rank, f_rank, width)` partition, and exact same spelled band words as `Open`'s `endpoint.rs`.
3. **Exact `aa2eacc9` count replication:** On the 233 large blocks, verify widest-first counts match `aa2eacc9`:
   - `LIMIT = 16`: `R = 755,021`, `m = 26,567,581`, `bands = 816,102`, `joins = 865,946`, `binary_products = 1,052,153`, `within_strip_feedback_strips = 4`.
   - `LIMIT = 0`: `R = 15,141,602`, `m = 233`, `bands = 233`, `joins = 15,886,785`, `binary_products = 19,387,720`.
4. **Adversarial, feedback, and malformed-input guards:**
   - Exhaustive binary columns `n <= 8` across all `p` and random strip subsets: verify exact match on valid BWTs, clean `Err(InternalCycle)` refusal on cyclic thick-strip subsets (`i == j`), and clean exterior multi-cycle refusal.
   - Feedback witnesses: `n = 5` witness from `insert/README.md` (`F[0,3)->L[2,5)`, `F[4,5)->L[1,2)`), width-100 self-feedback shift-by-1 strip, and `aa2eacc9`'s 4-letter primitive `ladder` counterexample (`m = 20, 100`) confirming exact $\Theta(m^2)$ widest-first joins vs `O(m log m)` shuffled joins.
   - Boundary cases: `n = 1`, single-symbol block (`n = 500`), `p = 0`, `p = n - 1`, `LIMIT >= n`.

## 4. Arms, Timing Scope, and Accounting

- **Primary timed corpus:** The 233 large Wikidata Open blocks (209,690,829 BWT rows), matching `aa2eacc9` and `residual-elimination-margin-price`.
- **Shared front-end denominator (`S0`):** Huffman + MTF + RLE2 scan (`runs::front` -> `records`), timed once per repeat to report full end-to-end share alongside `C+E` and `C+E+R`.
- **Stage timers per arm:**
  - `A6a`: Pass 1 record scan + `outq` (omitted at `LIMIT = 0`) + thick-strip listing + `first[c]` resolution.
  - `A6b`: Thick-strip elimination + width sorting (where applicable) + directory maintenance/reset + band ordering/compaction + inline16/spelling build.
  - `A6c`: Exterior wiring (`wire_fwd_edges` / `wire_xor_edges`, omitted at `LIMIT = 0`).
  - `A7`: Exterior walk (`lanes::walk` / `emit`, or SLP expansion at `LIMIT = 0`).
  - `A8`: RLE1 + CRC32 delivery.
- **Arms:**
  - `Open-16` (shipped production control), `Open-4`, `Open-1`, `Open-0`
  - `TS-Ref-16` (faithful `aa2eacc9`: dense 4-level bitmap + `id[n]`, comparison width sort, inner-loop `prev()`, 2-pass `table()` sort)
  - `TS-Linked-16`, `TS-Linked-4`, `TS-Linked-1`, `TS-Linked-0-DFS`, `TS-Linked-0-Memo` (linked F/L lists, zero `table()` sorts, `2R` predecessor queries only, O(R) bucket width sort, sparse-dirty bitmap reset, inline16 fused joins)
  - `TS-BTree-16` (linked F/L lists, zero inner-loop `prev()`, compact `BTreeMap` / flat B-tree predecessor directory over live starts)
- **Repeats:** 1 warm-up + 5 interleaved repeats across all arms on single thread, reporting median, min, max, spread (`max/min`), and ratio vs `Open-16`, plus per-worker peak working-set bytes.
- **Host scope:** Hosted 2-vCPU Xeon VM timings are strictly diagnostic, never physical i9-10900K production claims.

## 5. Frozen Decision Rules

1. **Stage-2b replacement at `LIMIT = 16`:**
   - `REPLACES-A6B`: `TS-Linked-16` or `TS-BTree-16` achieves median `A6b <= 0.90 × Open-16 A6b` AND strictly lowers total `C+E` (`A6a+A6b+A6c+A7`) with exact parity and bounded working set.
   - `NO-A6B-WIN`: Neither achieves `< 1.00 × Open-16 A6b` (or total `C+E` is not reduced), establishing that replacing `endpoint.rs`'s O(1) linked-list steps with arbitrary-order predecessor queries + width sorting moves or inflates cost rather than eliminating it.
2. **Complete-decode replacement across `LIMIT ∈ {4, 1, 0}`:**
   - `REPLACES-EXTERIOR`: Some `TS-Linked-L` (`L < 16`) achieves median `C+E < 1.00 × Open-16 C+E` (or beats `Open-L` and lands within `1.20 × Open-16 C+E` with a quantified downstream evaluator saving that can cross `Open-16`).
   - `EXTERIOR-OBSTRUCTION`: Every `TS-Linked-L` (`L < 16`) has median `C+E > 1.00 × Open-16 C+E`; report exact exchange rates (ns/join vs ns/exterior-step saved, and full `LIMIT = 0` bill vs `Open-16`).
3. **Joint opportunity & i9 discrimination:**
   - Independently of VM wall speed, report the exact unexpanded object audit (live SLP rules, DAG sharing, band reuse, distinct vs expanded bytes) and whether a concrete discriminating physical i9 question is warranted (without launching hardware).

## 6. Finite Effort Budget

One bounded session within the 2-hour claim lease: build standalone probe crate, run full correctness and guard suite, collect 5 interleaved repeats + exact unexpanded-interface audit, record raw evidence and `README.md`, write delta, integrate or hand off cleanly, and release hold.
