# Cheap strip constructor (`decoder-composition--cheap-strip-constructor`)

Investigation entered under `decoder-composition` (mechanism: `low-pressure-strip-builder`,
draws on `9f4ade92d75d829406659ce557f41001a2473dd4:research/composition-probes/stable-strip-positions/{HANDOFF,P75}.md`
and `docs/journal/2026-12-22-ground-up-decoder.md`).

Destination: 83.88 ms on Wikidata x4 `decode_parallel` at 10 threads on the i9-10900K (vs 125.77 ms for 0.5.38).
All measurements here are deterministic Valgrind Callgrind 3.24 guest counts (`U = Ir/4 + 14*(Bcm+Bim) + (D1mr+D1mw) + 4*(DLmr+DLmw) + 8*I1mr`),
never cloud wall timings. No production edits, no GPU, no PGO, no stored index, no CPU-model checks, no new unsafe code.

## 1. Exact breakdown of H81's +45–48% builder cost over stock (training, 117 direct blocks, 375,526 strips)

From the archived Callgrind profiles (`stock-sim-{D,J}`, `h81-sim-{D,J}`, `stock-worker-{D,J}`, `h81-worker-{D,J}`):

### Outlined builder (`rank_nodes_from_edges` vs `position_nodes`, D layout)

| Scope | `stock-sim-D` U | `h81-sim-D` U | Delta U | `Ir` delta | Scalar spills (stock → h81) | `Bcm` (stock → h81) |
|---|---:|---:|---:|---:|---:|---:|
| Total `nodes` | 17.232M | 25.527M | **+8.295M (+48.1%)** | +17.764M | 5.99M → **14.84M** (+8.86M) | 239.7k → **483.2k** (+243.5k) |
| `L` loop | 10.721M | 8.688M | −2.033M | −3.309M | 5.61M → 6.43M | 114.5k → 13.5k (−101.0k) |
| `F` loop | 6.313M | 14.980M | **+8.667M (+137%)** | +17.690M | **0.38M → 8.41M (+8.04M)** | **123.9k → 417.6k (+293.7k)** |
| — `F_rank` | (in F) | 2.954M | — | — | 1.88M | 123.7k |
| — `F_other` (`consume!`) | (absent) | **9.450M** | — | — | 2.78M | **293.1k (4.10M U)** |
| — `S_install` | (in F) | 2.576M | — | — | **3.76M (10/strip)** | 0.8k |
| `close` + `gather` | 0.073M | 1.618M | +1.545M | +3.142M | 0.01M (+0.42M in `gather`) | 0.4k → 51.1k |

(`J` layout matches closely: `nodes` 17.929M → 26.059M, +8.130M U (+45.3%); scalar spills +8.86M; `Bcm` +244.8k.)

### Inlined worker (`induced_out_scratch_flat_with::<Narrow>`)

| Loop | `stock-worker-D` | `h81-worker-D` | `stock-worker-J` | `h81-worker-J` |
|---|---:|---:|---:|---:|
| `L` | 10.953M U (spill 6.13M, Bcm 115.1k) | 8.593M U (spill 6.80M, Bcm 13.2k) | 11.312M U (spill 6.13M, Bcm 114.0k) | 8.789M U (spill 6.80M, Bcm 13.5k) |
| `F` | 6.502M U (spill 1.13M, Bcm 124.0k) | **15.638M U (spill 9.13M, Bcm 416.2k)** | 6.595M U (spill 1.13M, Bcm 124.0k) | **16.357M U (spill 9.13M, Bcm 445.1k)** |
| `L+F` | 17.455M U (spill 7.25M) | **24.231M U (spill 15.93M)** | 17.907M U (spill 7.25M) | **25.146M U (spill 15.93M)** |

### Marginal stage decomposition (training, D layout)

- `Q3 → F03` (RLE1 projection): `nodes` +3.09M U (4-word `image` + `before!` + `gather`), downstream −5.32M U (net −2.23M U middle).
- `F03 → X72` (aligned gap cancellation): `nodes` +8.21M U, downstream −11.44M U (net −3.22M U middle).
- `X72 → H81` (compact L guide): `nodes` −3.01M U, downstream unchanged.

**Root causes of H81's +8.30M U builder excess:**
1. **Register-spill explosion (+8.68M extra scalar spills in worker = +2.17M U issue):** `#[inline(always)] project_gaps` keeps L, F, `consume!`, `active`, `base`, `write`, `meta`, and `image` all live in one frame; `F` alone jumps from 1.13M to **9.13M** scalar spills (24.3/strip, 10/strip just in `S_install`).
2. **`consume!` two-pointer merge branch mispredicts (+293k Bcm = +4.10M U):** six nested conditional branches (`while r < d` 166k, `d < r` 38k, `l == b` / `l < b` 88k). An 8-bit gshare simulator reproduces this count to 0.6% (`294,977` vs `293,149`).
3. **4-word `image` scatter & `gather` (+1.55M U in `close`/`gather`, +0.48M U `D1mw`/`DLmw` at `88f8f`):** 16 B/entry scattered across 256 byte buckets (`101,891 D1mw`, `93,970 DLmw`).

## 2. P75 slot ownership verdict: **CLOSED ON COST**

Supply proof (`p75.py`) executed on all 117 training blocks (`stock.trace`), 52,015 `p72.small()` synthetic cases, width-32,768 decline test, and 21,845-strip (`last=65,536`) stress test:
- Training: **117/117 passed** (`ns=375,526`, `last=780,634`, `pos_b=491,604` — exact match to P73, `neg_b=289,030`, `neg_a=303,887`).
- Moving-guide overlap: **117/117 ok**, `max(4*(last+1)-(guide+2*at)) = 0`.
- All three layouts fit 117/117 training blocks (`max_width=27,232`, `max_id=9,043`):
  1. Separate `pos_B` after `4*most` inside `max(m, 17s+12)`: **117/117**.
  2. `hdr` after 2-word `image` inside `5*ns`: **117/117**.
  3. Signed A spare word (both 16w/15n and 15w/16n): **117/117** (declined as required at `last=65,536`).
- Fixed views (early / late): `4096` pos_B 16/36, cells 0/12; `8192` pos_B 111/117, cells 28/109; `16384` all 117/117.
- Synthetic: `p72.small()` 52,011 ok, 4 declined; `width=32,768` properly declined.

**Cost closure:** P74 bounded P73/P75's total gross budget around the width comparison + `bottom` (1.137M) minus B-sign (0.617M) at **≤10.508M U** *before* charging `owner[v]` indirect lookups on 1.11M BM8 steps, mate/slot link updates, extra `(owner, prev)` writes for 491,604 positive B slots during L/F (which already spill 15.93M times), bounds checks, or cold paths. Crucially, P75 does **not** remove `consume!` (293k Bcm = 4.10M U) or the register-spill explosion. Closed on cost; no BM8 slot-ownership kernel built.

## 3. Ten builder designs (from breakdown & 8-bit gshare branch simulation)

| ID | Design | Key change | Status |
|---|---|---|---|
| B1 | `split-h81` | Separate `#[inline(never)]` `build_l_h81` / `build_f_h81` / `gather`, slice-scoped arena, exact H81 contact sequence (672,328 nodes, 8,911,504 removed) | **BUILT (#1)** |
| B2 | `v9-branchless` | 3-pass `Split-F-Merge`: `build_l_v9` links `S` in `pos_A` + emits `G`; `build_f_s_v9` (stock-like) links `S` in `pos_B` + emits `I`; `merge_branchless_v9` runs **100% branchless `G`/`I`/`C` splice** with branchless `C`-coalesce using free `a[12s+12..17s+12]` (`ns>=12`), full `G ∩ I` removal (+20.0%: 10,692,603 removed, 702,282 nodes) | **BUILT (#2)** |
| B3 | `v6-trimmed-merge` | Single-loop `neq` + `l_lt_b` with branchless `G`/`I`/`C` end advance (gshare8: 130,559 Bcm vs H81 294,977) | Paper winner vs V1/V2/V5; superseded by B2's zero-branch merge |
| B4 | `image-2w` | Shrink `image` from 4 words to 2 `[rank, id]`, reading `(from, w)` from `raw[id-1]` in `gather` | Candidate follow-up if `L` data misses dominate |
| B5 | `l-decoupled-before` | Move `before!` (`active`/`ret_start`) out of L loop into 256-entry binary-search pass | Candidate follow-up if L spills stay high after B1/B2 |
| B6 | `v9-no-c-join` | B2 without `na+1 == nb` coalescing | Paper check: coalescing removes 108,306 nodes; B2 makes coalescing branchless via sink cell |
| B7 | `f-two-state-aligned` | `ALIGNED`/`UNALIGNED` 2-state merge (V2) | **Closed on paper** (gshare8: 308,574 Bcm, worse than H81's 294,977) |
| B8 | `drain-disjoint-cmov` | Drain disjoint `G`/`I`, then overlap (V5) | **Closed on paper** (gshare8: 165,217 Bcm, worse than V6 130,559 and B2 ~0) |
| B9 | `p75-slot-ownership` | P73/P75 slot ownership | **Closed on cost** (see §2) |
| B10 | `u128-cell-store` | Aligned 16 B stores for `cells`/`image` + raw prefetch | Secondary micro-opt |

## 4. Frozen forecast & decision rule (recorded BEFORE running B1/B2 profiles)

Baseline: `h81-sim-D` `nodes = 25.527M U`, `h81-worker-D` held = `335.021M U` (`0.965940 × stock` total), `h81-worker-J` held = `341.184M U` (`0.966215 × stock` total).

| Candidate | Forecast `nodes` U / H81 | Forecast `F` spills | Forecast held worker U / H81 |
|---|---:|---:|---:|
| B1 (`split-h81`) | 0.86–0.96 (−1.0 to −3.6M U) | 0.5–3.0M (vs 8.41M sim / 9.13M worker) | 0.992–0.998 |
| B2 (`v9-branchless`) | 0.78–0.92 (−2.0 to −5.6M U) | 0.5–2.5M (vs 8.41M sim / 9.13M worker) | 0.985–0.996 |

**Decision rule:** Require 100% exactness in both D and J (all 431 Wikidata + 142 distinct blocks, `x1`/`x4` 10-thread full streams, 932 `x4` Programs, 1,606 fault mutations, 342 library tests), lower `nodes` U in both D and J, and **>0.15% held-worker plan+finish U reduction vs H81** in both D and J (with distinct `h06` reported) to qualify for a PR and i9 cooperative registration.
