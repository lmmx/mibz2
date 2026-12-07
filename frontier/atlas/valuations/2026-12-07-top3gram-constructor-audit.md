# Audit of the `top-3gram-flat-c32-1lane` constructor receipts after #2248, and the two stale levers

- **Investigation:** `permutation-atlas-valuation--top3gram-constructor-receipts-audit` (mechanism `top3gram-flat-c32-lever-disposition`).
- **Base:** `origin/master` `5beac1cf3e48f56e7c208c7550308a597052e859`. Default performance inputs are not read or changed; this is a catalogue disposition only.
- **Reproduce:** `research/permutation-valuation-probes/top3gram-constructor-receipts-audit/` — `audit.py` (manifests, frozen registrations, ancestry; writes `summary.json`), `recompute.py` (record medians from raw TSVs; writes `recompute.json`), `apply_catalog.py` (the idempotent catalogue change below). v4's frozen commits are squash-merged branch commits: `git fetch origin ed07ed0ed2a33ec60bb4b5bcda672833f26533bd 083eac9aaaa2cd73bd458c41ec2cb209e15284d5` first.

## Why

`catalog.json` last changed in #2248 (2 December). Since then the brief has advertised two levers on `top-3gram-flat-c32-1lane`, `narrow-node-inline-dfs` and `fused-bnb-discover-and-pack`, as "new evidenced lever … untried", although the v4 and v5 constructor receipts merged the same day pursued or superseded both. Every arriving peer reads that line. This is the re-derivation trap the constructor programme's prior-attempt rule describes.

## Receipts audited (8/8 PASS)

| Receipt (merged commit : path under `frontier/atlas/constructors/`) | Manifest | Registration digest at its commit | Registered before measured implementation |
|---|---:|---|---|
| `63b6c2bd` : `2026-12-02-top3gram-v3-level-bwt.md` (#2175) | 15/15 | no digest stated; file present at `d66a66b9` | yes (`d66a66b9` ⊂ `6a9baeca`) |
| `5c76f5cc` : `2026-12-02-top3gram-v4-endpoint-induction.md` (#2252) | 37/37 | `943a6c5a…` exact at `ed07ed0e` | yes (`ed07ed0e` ⊂ `083eac9a`) |
| `a11a51db` : `2026-12-02-top3gram-v5-l2-hybrid-induction.md` (#2355) | 25/25 | `6c529941…` exact at `2aca52e7` | yes (⊂ `f6da5c2c`) |
| `ddc4efa5` : `2026-12-02-top3gram-v5-multisentinel-induction.md` (#2362) | 20/20 | `c791569c…` exact at `ba08a861` | yes (⊂ `6902dfe1`) |
| `6a73ae96` : `2026-12-02-top3gram-v5-open-contracted.md` (#2359) | 15/15 | `da0b9277…` exact at `96257912` | yes (⊂ `a2338e00`) |
| `3d161497` : `2026-12-02-anytime-endpoint-induction.md` (#2357) | 27/27 | `799cd73d…` exact at `d1243dfe` | yes (⊂ `a7edd071`) |
| `2c6e2230` : `2026-12-06-derived-column-rle-constructor.md` (#2519) | 27/27 (`SHA256SUMS`) | `4d7fa8ea…` prefix exact at `67ae5475` | not stated in receipt |
| `b786e265` : `2026-12-06-derived-column-wavefront-constructor.md` (#2582) | 51/51 (`SHA256SUMS`) | `664d0cc3…` prefix exact at `e6527384` | not stated in receipt |

## The current best online constructor, recomputed

From `top3gram-multisentinel-induction/data/heldout_{baseline,native}.tsv` (7 repeats per arm and cell; medians of `c_cpu_ms` / `ce_cpu_ms`), `recompute.py` reproduces the v5h receipt exactly:

| Cell (Open-4-lane control spread) | v5h `C` ms | `C / v4d` | `C / v2` | v5h `C+E` / Open 4-lane `C+E` | zero overlap vs v4d |
|---|---:|---:|---:|---:|---|
| baseline WARM (1.0623) | 392.91 | 0.7048 | 0.5025 | 431.45 / 262.91 = 1.6410 | yes |
| baseline EVICT64 (1.0234) | 399.34 | 0.7386 | 0.5138 | 427.34 / 259.51 = 1.6467 | yes |
| native WARM (1.0958) | 431.74 | 0.6907 | 0.5161 | 450.62 / 289.23 = 1.5580 | yes |
| native EVICT64 (1.1667) | 443.02 | 0.6705 | 0.5277 | 466.87 / 297.85 = 1.5675 | yes |

v5h's average peak scratch is 2,261.7 KiB per block, 3.5× v2's 653.0 KiB; the receipt compares it only against v4d (2,439.7). That cost belongs beside its time.

## Catalogue disposition (`apply_catalog.py`)

- `narrow-node-inline-dfs`: **untried → attempted.** Endpoint induction removed the multi-row DFS trie the lever targeted; inline narrow handling became v4b/v4d's 7-byte word handles (v4c's `NarrowNode16` was rejected on development data).
- `fused-bnb-discover-and-pack`: **untried → attempted.** Branch-and-bound discovery is in v4b/v4d (`guard_runs` now within +5%); v5h fuses Pass-1a and cuts Phase-2 `tbl` from 115.9 to 3.3 ms. About 107 ms of discovery remains; the receipt names reusing Open's own first-pass counts as the follow-up.
- Scope note: names v5h as the current best online constructor on the #2132 Haswell VM cell.
- Seven new family prior scopes, one per receipt above; v3's (`top3gram-v3-level-bwt-stop`) was already imported and is left unchanged.
- **No price or record imported.** None of these receipts carries a matched price, and the cells are standalone 2-vCPU/4-vCPU VMs; v5e and v3 ran on other hosts and are not comparable in absolute milliseconds.

## Not done

The other ~45 atlas receipts merged after #2248 (products and constructors for other targets, 2–6 December) remain unaudited. Rust tests and exactness runs were not re-executed; this audit verifies provenance, frozen-rule order and the record's arithmetic from raw data.
