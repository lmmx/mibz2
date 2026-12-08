# Synthesis 45: the fourth text-cliff replicate, and a text corpus that moves with the source tree

In one line: the fourth §5c bundle (decoder 91b7d73f, #1703's cheaper RLE1) replicates text's k = 8 worker-CPU rise once more, 1.340 [1.269, 1.420] from 8 to 10 pinned cores, with the k = 6 control flat. But no two of the four bundles decoded the same text. `ab gen`'s text is seven copies of the checkout's own `src/`, `tests/`, `examples/` and `README.md`, so it grew 52.79 → 55.56 MB (+5.2%) in 41 hours. About 66 KB more source drops it to six copies (about 48.0 MB, −13.6%) at the i9's scale 16, and to three copies (24.0 MB, −24%) at scale 8.

- **Claim:** `synthesise` (pass 45). It follows pass 44 and the three deltas since (`bundle-pin-provenance`, its admission, `frontier-damage-hardening-fields`), none of them numeric. The new evidence is the bundle pass 44 said would come "for free": `recalibrate-0522`. That bundle's verdicts are the release holder's to read (`release-0-5-22`). This pass reads only the text rows that pass 44 tabulated, and does not judge the recalibration.
- **Evidence:** `origin/evidence` `d8640ad3`, `recalibrate-0522/run-20261130T030136Z.tar.gz`, sha256 `fef99d9a…9e85`, which matches its sidecar. It was read beside pass 44's three bundles, re-fetched and re-checked: 0518 `51fb951b…`, 0519 `adaff801…` and 0520 `02c5cb1e…`, each matching its sidecar.
- **Method:** pass 44's `analyse.py`, unchanged, on the new bundle. Then this directory's `analyse.py` (output in `ratios.txt`) on all four bundles: the text size from `ab gen`'s console line, and k = 8's 10/8 wall divided by k = 6's regime-only 10/8 wall, bootstrapped over the four cells independently.

## The fourth replicate

| bundle (decoder) | text input | k=8 W, 10/8 cores | k=8 wall, 10/8 | k=6 W, 10/8 | k=6 wall, 10/8 (regime only) | k=8 wall beyond the regime |
|---|---:|---:|---:|---:|---:|---:|
| 0518 (7be50513) | 52.79 MB | 1.333 [1.216, 1.422] | 1.203 | 1.056 | 1.133 | 1.062 [1.016, 1.090] |
| 0519 (00df0ba3) | 53.86 MB | 1.260 [1.192, 1.375] | 1.215 | 0.867 | 1.108 | 1.096 [1.060, 1.144] |
| 0520 (513a321d) | 54.76 MB | 1.367 [1.314, 1.447] | 1.214 | 0.864 | 1.100 | 1.103 [1.059, 1.149] |
| 0522 (91b7d73f) | 55.56 MB | 1.340 [1.269, 1.420] | 1.236 [1.194, 1.285] | 0.833 [0.792, 0.917] | 1.077 [1.020, 1.132] | 1.147 [1.078, 1.224] |

- **W holds a fourth time:** 1.26-1.37 in four bundles, every interval wholly above 1.19. The k = 6 control under the same spinner-to-none switch is again flat or lower (0.833). So the reading carried by `fallback-walk-footprint` stands at the shipped decoder of the pending release.
- **The wall beyond the regime switch rises with each bundle:** 1.062, 1.096, 1.103, 1.147. The ends' intervals barely overlap. Per MB, k = 8 on 8 cores is flat (1.053, 1.054, 1.072, 1.066 ms), and k = 8 on 10 cores rises 1.267 → 1.317 ms (+4%). That would fit more blocks giving more concurrent fallback walks. But the decoder changed in every bundle as well as the input, so this data cannot separate the two. It is suggestive, not a finding.
- **#1703 does not show at this resolution:** k = 8 W on 8 cores per MB is 4.47 → 4.50 ms from 0520 to 0522, against CI's −6.6% text 1T. A 10 ms `thread_cpu` tick is about a third of one text worker's share, too coarse for 6%. The paired instrument for that is the v0.5.22 preflight, which is the release holder's to judge.

## The text corpus is not a fixed input

`tests/common/mod.rs` `corpora(scale)` concatenates every file in `src/`, `tests/` and `examples/` (sorted), then `README.md`. It appends `-- copy i --` and the whole again until the length reaches 3,000,000 × scale bytes. The copy sizes are from `git ls-tree -l`:

| commit | src | tests | examples | README | one copy | scale-16 text |
|---|---:|---:|---:|---:|---:|---:|
| acf32bcc (0520 recipe) | 1,318,529 | 596,918 | 5,891,252 | 15,953 | 7,822,652 | 7 copies, 54,758,648 |
| d966f73c (0522 recipe) | 1,336,643 | 685,390 | 5,899,254 | 15,953 | 7,937,240 | 7 copies, 55,560,764 |
| master 77878d82 | | | | | 7,933,764 | 7 copies |

Both scale-16 sizes match `ab gen`'s logged byte counts exactly (7c + 6 copy markers). From this follow three points:

- **Composition:** 74% of each copy is `examples/`, the project's own probe programs. "Text" is mostly Rust source written in the last month, and its block makeup shifts as probes are added.
- **The threshold:** six copies reach 48,000,000 bytes once one copy is at least 7,999,988 bytes, about 66 KB above master. The copy grew about 395 KB in the 41 hours between the 0518 and 0522 recipes (≈ 9.6 KB/h), so the next few probe or test files cross it. At scale 16 the text then drops from 7 copies (55.6 MB, about 62 blocks) to 6 (48.0 MB, about 53 blocks). At scale 8 it drops from 4 copies (31.7 MB) to 3 (24.0 MB). Scale 4 (CI's `bench.yml`) keeps two copies until one copy reaches 12 MB. Scale 2 is already one copy: the 14 November `corpora(2)` correction (`docs/journal/2026-11-14-cells-default/INTEGRATION.md`) met this threshold in the test fixtures.
- **What it does and does not damage:**
  - *Paired verdicts are sound.* CI and every recipe read here generate one text file and decode it with both arms. Some recipes (`bench-w12`, `bench-release-scaling`) reuse an existing `gen/text.bz2`, so their text is whatever commit first generated it.
  - *Everything compared across runs is not.* That covers the cross-bundle comparisons (as above), absolute i9 text figures carried forward in `DECODER.md` and the surface (the 66-68 ms at 8/32, the text knee of 5), and release-to-release text history. These compare different inputs, now drifting about 2.5% a day. After the threshold they will see a one-step change of −13.6% in size and of about 9 blocks in count.
  - *Inside one run, the shift is uneven.* The walk-concurrency model makes text's k = 8 behaviour depend on how many blocks are in flight, so a changed block count is a confound for exactly the cliff `fallback-walk-footprint` studies.

## What follows

- **For `fallback-walk-footprint` (held now):** generate the PMU cell's text once and record its SHA-256 and size. If it is to be read beside the four §5c bundles, generate it from 0522's recipe commit d966f73c (55,560,764 bytes, sha256 `24881151…`), not from the recipe's own checkout. This is advisory, as a Flag in the delta: nobody edits a held claim.
- **New idea claim `bench-text-corpus-fixed`:** make the bench text input stop moving with the tree. Store a fixed snapshot of the text source (as the Wikidata windows are on `bench-data`), or at least fix its length, and record the text's SHA-256 in every bundle and CI report. Its own registration sets the one deliberate baseline break, instead of the accidental one coming in the next few hours.
- **For readers of absolute text numbers:** normalise per MB, and say which input. Nothing older than a day is on today's text.

**Caveats:** the "within hours" is extrapolated from 41 hours of growth, and a commit that deletes probes would move it back. The block counts are estimated as size / 900 kB, ignoring RLE1. The rising regime-adjusted excess is four points with overlapping neighbours, confounded with the decoder. One machine. No PMU data.
