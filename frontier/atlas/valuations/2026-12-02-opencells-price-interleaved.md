# Interleaved-binary correction cell for the production `OpenCells` price: VOID on hypervisor steal; full memory boundary measured; two receipts audited

- **Claim:** `permutation-atlas-valuation`.
- **Corrects:** `eeb0fa4e:frontier/atlas/valuations/2026-12-02-batch-audit-and-opencells-price.md`, as its [review](2026-12-02-opencells-price-review.md) asked: alternating instrumented and uninstrumented binaries with a persisted order, libbzip2 exactness and a full memory boundary. The source receipt, its data and its pending disposition are unchanged.
- **Default baseline:** `mibz2` at `bcaf9be2` (branch on master `7234284b`, `src/`/`Cargo.*` clean), performance-input fingerprint `a3608a9babf26a8bebe07d3f11048afc05b7ae1665c9303965333878dfdeac4e` (unchanged since `#1943`).
- **Pre-data protocol:** `research/permutation-valuation-probes/2026-12-02-opencells-price-interleaved/protocol.md`, frozen at `edb8b9e9` and pushed before any data; `08da4b02` (rustfmt) and `bcaf9be2` (summarizer label mapping, after a plumbing smoke whose numbers were not read or kept) are code-only. Data, schedule, environment and `MANIFEST.sha256` are under that directory's `data/`.
- **Host:** 4-vCPU KVM guest, Intel Xeon family 6 model 173 @ 2.30 GHz (AVX-512, AMX; 504 MiB L3 reported), Ubuntu glibc 2.39, THP `madvise`, `rustc 1.99.1`, timing pinned to vCPU 2. Not the source receipt's Haswell host, so no number here compares with that receipt.

## Disposition: no price (all four cells VOID under the frozen gate)

Exactness passes: the repacked 116-block held-out stream (SHA-256 `c4684e41…`) decodes through `OpenCells` to **104,396,034 bytes, SHA-256 `c26fa60a…a3129`, equal to `bzip2 -dc` (libbzip2 1.0.8)**; every timed instrumented repeat kept `construct_admitted = 116`, `refused = 0`, `walk_lanes + walk_fallback = 116`. All 32 processes exited 0, and within each build the instrumented binary ran first in exactly 4 of 8 rounds (`data/schedule.tsv`).

The frozen validity gate (`max/min <= 1.25` over 24 samples, both binaries, stream wall and block C+E) fails in **every cell**: block spreads 1.39–4.03 (instrumented), 1.23–1.71 (uninstrumented); stream spreads 1.19–1.52. The failures are isolated single repeats, not drift: the prod-block median is 117.6 ms and the maximum 449.2 ms (`r3_native_inst`, `EVICT64`); the next eleven largest lie between 157 and 193 ms, spread across rounds, builds and binaries. Load average stayed at 0.85–1.00, so only the timing process was running in the guest. The pinned vCPU logged 364 ticks of hypervisor steal against 100–107 on each idle vCPU (`data/post_run_steal.txt`). The mechanism is host-level preemption that the guest cannot see. Per protocol §6, no repeat run was added after seeing data, and no price or record is drawn from these cells.

For the record only (VOID, not prices; do not import): the medians were T_total 215.6–222.8 ms, charged `C0*` 65.7–70.5 ms, `E0*` 48.7–49.9 ms, `E_pre` 28.2–30.1 ms and `v2` `C` 412–432 ms, giving a nominal `Cmax` of 81–86 ms and a speedup of about 5x needed by `v2_back_trie_mlp4` on this host. The paired per-round instrumentation ratio `rho` (block wall, inst/uninst) had medians of 0.978, 0.996, 0.999 and 1.056 (native `EVICT64`, 7/8 rounds above 1). That is the quantity the source receipt could not isolate, but its round-to-round range (0.89–1.39) is dominated by the same outliers.

## Full memory boundary (untimed, valid)

Each arm ran in a fresh uninstrumented process with glibc fixed (`MALLOC_MMAP_THRESHOLD_=65536`, trim 0, top pad 0, one arena), measuring the kernel `VmHWM` increment after a `clear_refs` reset. Both builds gave identical values:

| arm | full resident peak increment | tracked logical bytes |
|---|---:|---:|
| `prod_block_open` (production `OpenCells`, one reused output buffer) | **832 KiB** | n/a |
| `online_top3gram_flat_c32_v2` (scratch + map + output, per block, reused) | **3,136 KiB** | scratch 1,667,934 B; largest map 550,038 B |
| `prebuilt` consumption window (all 116 maps resident) | 880 KiB above maps | maps 36,826,945 B logical; 30,376 KiB resident delta (lower bound) |
| `prod_stream_open` (includes the 104 MB output) | 103,104 KiB | n/a |

So the exact online constructor's paid footprint is **3.77x production `OpenCells`'s (+2,304 KiB per worker)** on this boundary. A future `record.peak_bytes` should use 3,136 KiB (3,211,264 B) with this boundary named, not the 1,667,934 B tracked scratch. Caveats: Linux batches per-thread RSS counters (±~256 KiB), and allocations under 64 KiB can reuse loader-freed heap, so small structures can be undercounted. The prebuilt resident delta is therefore a lower bound on its logical 35.1 MiB.

## Catalogue and next acquisition

`frontier/atlas/catalog.json` is unchanged: `top-3gram-flat-c32-1lane` keeps `prices = []` and `records = []`. The source receipt stays *pending control correction*, and this cell adds no price to it. The structural conclusion of both cells is unchanged: `v2` is 3.8–5x away from break-even, with its `guard_runs` failure binding, so no constructor is near a crossing that a price would unlock.

The smallest next price acquisition still needs a host without measurable steal on the timing core. Freeze this same protocol and driver, unchanged (`run.py --cpu N`), on a dedicated physical machine (the workstation queue, under its own recipe and reservation rules) or on a guest verified steal-free first. Changing the spread gate after seeing these outliers is not an option. The constructor levers (`narrow-node-inline-dfs`, `fused-bnb-discover-and-pack`) belong to `permutation-constructor-golf`, and a price matters only once one of them moves `C` by several fold.

## Audit and import of two new receipts

Both receipts are audited independently from their immutable commits. They are imported as families with no prices and no records.

| Receipt (`commit:path`) | Checks | Disposition |
|---|---|---|
| `63b6c2bd14ab87340253ceb1e17da8ba9bf16e77:frontier/atlas/constructors/2026-12-02-top3gram-v3-level-bwt.md` (#2175) | `data/v3/MANIFEST.sha256` 15/15 exact. Per-repeat recomputation from `dev-{baseline,native}-repeats.tsv` reproduces median `C` v3/v2 = 1.2973 / 1.2940 / 1.2309 / 1.2583 (baseline WARM/EVICT64, native WARM/EVICT64) against the frozen continue rule of ≤ 0.90 in one build, so the STOP holds. All `ctrl_open_fwd_4lane` spreads (1.0173–1.2446) are VALID. Release tests pass 3/3 on baseline and native here; the exactness logs show 5,039/5,039, 642/642 and 431/431. | Imported family `top3gram-v3-level-bwt-stop`, plus lever `level-bwt-bfs-trie` (state `attempted`) on `top-3gram-flat-c32-1lane` |
| `493dd4fbb28776181759fa0fafb204dbf5dbd999:frontier/atlas/products/2026-12-02-near-monge-permutation-partitions.md` (#2164) | SHA-256 of `registration.md`, `src/lib.rs`, `src/main.rs` and the four cited TSVs match the receipt. The registration is byte-identical to frozen `becf6122`, which is an ancestor of the implementation `31eab669`. The Q2 `dp_naive` control spread recomputes the receipt's VALID/VOID labels exactly: native 4/4 VALID (1.074–1.137); baseline run 2 VALID on `docs_md` and `src_rs`; run 1 VALID on `wikidata` and `docs_md`. Every VALID cell has zero repeat overlap, and the speedups recompute as 18.85–37.06×. The Q3 literal gate recomputes to 6 passing (corpus, scale) rows on `wikidata`, `src_rs` and `repo_json`. `--stage verify` reproduces 3/3 PASS here (5,913 bijections, 500/500 seeded). | Imported family `near-monge-permutation-partitions`; its core-and-dust caveat is carried in the note |

Neither receipt carries a matched price. The near-Monge solver is a structural and partitioning tool, not a decoder constructor, so neither adds a current cell.
