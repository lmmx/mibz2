### #3501 · RETIRE-COMPOSITION against post-#3577 production

On Wikidata ×4 (838,800,784 B), the three candidates all ruled out the registered 2% gain on the complete, fresh-vector `decode_parallel` call at ten unrestricted threads. All three lower interval bounds exceed 0.98. The stock source matches #3577 (`631ac4bf1da8`). There were 16 paired rounds per corpus and 320 successful samples.

| Arm | Median API ms | GB/s | Paired API / stock | Wall ms | CPU s | Median peak MiB |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| Stock | 160.570 | 5.224 | 1 | 274.30 | 1.76495 | 904.69 |
| Uninitialised output | 161.251 | 5.202 | 1.00607 [0.99384, 1.01845] | 273.75 | 1.77595 | 904.69 |
| Plus ordered induction | 160.866 | 5.214 | 1.00249 [0.98685, 1.01837] | 274.75 | 1.77190 | 904.84 |
| Plus packed traversal and self-describing spelling | 160.922 | 5.212 | 1.00251 [0.98544, 1.01988] | 272.40 | 1.76760 | 905.47 |

The last step together measured 1.00003 [0.98261, 1.01776] against ordered induction. The grid cannot separate packed traversal from spelling. The packed arm's paired wall ratio was 0.99905 and CPU ratio 1.00296. The largest guard API increase was ordered induction on random at 1.02431 [0.98126, 1.06925]. No guard triggered a conflict, though that interval extends above 1.05.

The child requires four distinct executable hashes and an untimed exact ×4 check on each. The standalone staging patches the fused settlement entry, selecting uninitialised settlement for U and UO and packed settlement for PUSO. Eligibility and slot readiness can still select fallback paths. The archives contain no per-block activation counters. Retire this composition for this route. Neither the result nor the guard data justify porting the unsafe initialisation or packed machinery. Smaller effects and conditional path coverage remain unresolved.

## Reproduction

The [registration](https://github.com/lmmx/mibz2/blob/dcdbfb27896b277f2c67e338952e629eeebe9cf8/bench/cooperative/bench-packed-quantum-uninit-spell-i9.json) at runner `dcdbfb27896b277f2c67e338952e629eeebe9cf8` has canonical SHA-256 `26ad1263e3928e5c5edb54450ca57781c55e05ce9b52060cf3a44dd1a88d016a`. Its source roles are baseline `aef9da47f400679f83a2e221342494921e258cba`, candidate `38b3746cdbcbe254d95fdf00c8f78bcf66b9d532`. The attempt `bench-packed-quantum-uninit-spell-i9/20261217T003320Z-dcdbfb27896b` ended with exit zero on the i9-10900K. All 2 ordered batches matched their receipts, archive sidecars and the final records byte for byte. No overrun, sample error or output disagreement. The pinned grid and carry checks passed.

| Batch | Archive commit | SHA-256 | Effort (s) |
| --- | --- | --- | ---: |
| batch-0000 | e76db9c0b076eb22a2b0515d78d975aa8d7de0f3 | e8c725d0257bed266bc5f10b70e93c341a2da2cf6a21c901d791b2a151db613d | 582.96 |
| batch-0001 | a76c65fcaacf4f7a8d77a70388e484c09392a19d | 4be7cf6f81dbb2dc2220dcd861817add70202dee7433cd0c398f686cbd1d1835 | 424.596 |

From a clean checkout at the runner pin with the evidence commits fetched, replay the unchanged scorer as follows.

```sh
git show a76c65fcaacf4f7a8d77a70388e484c09392a19d:bench-packed-quantum-uninit-spell-i9/20261217T003320Z-dcdbfb27896b-batch-0001.tar.gz > final.tar.gz
echo '4be7cf6f81dbb2dc2220dcd861817add70202dee7433cd0c398f686cbd1d1835  final.tar.gz' | sha256sum -c -
tar -xzf final.tar.gz
python3 -B research/composition-probes/packed-quantum-uninit-spell/score.py 20261217T003320Z-dcdbfb27896b-batch-0001 dcdbfb27896b277f2c67e338952e629eeebe9cf8
```

<details>
<summary>Frozen scorer output</summary>

```text
Carried inputs dcdbfb27896b277f2c67e338952e629eeebe9cf8 26ad1263e3928e5c5edb54450ca57781c55e05ce9b52060cf3a44dd1a88d016a
=== wikidata-x4 (10T unpinned decode_parallel, 16 pairs) ===
  stock    wall 274.300 ms, api 160.570 ms (5.224 GB/s), RSS 904.69 MiB
  u_only   wall 273.750 ms, api 161.251 ms (5.202 GB/s), RSS 904.69 MiB
  u_o      wall 274.750 ms, api 160.866 ms (5.214 GB/s), RSS 904.84 MiB
  p_u_s_o  wall 272.400 ms, api 160.922 ms (5.212 GB/s), RSS 905.47 MiB
  wall u_only/stock 1.00446 [0.99315, 1.01589]
  wall u_o/stock 1.00219 [0.99243, 1.01206]
  wall p_u_s_o/stock 0.99905 [0.98433, 1.01399]
  wall u_o/u_only 0.99775 [0.98573, 1.00992]
  wall p_u_s_o/u_o 0.99686 [0.98136, 1.01261]
  wall p_u_s_o/u_only 0.99462 [0.98207, 1.00732]
  api_s u_only/stock 1.00607 [0.99384, 1.01845]
  api_s u_o/stock 1.00249 [0.98685, 1.01837]
  api_s p_u_s_o/stock 1.00251 [0.98544, 1.01988]
  api_s u_o/u_only 0.99644 [0.98236, 1.01072]
  api_s p_u_s_o/u_o 1.00003 [0.98261, 1.01776]
  api_s p_u_s_o/u_only 0.99647 [0.97987, 1.01335]
  cpu u_only/stock 1.00634 [0.99526, 1.01755]
  cpu u_o/stock 1.00305 [0.99002, 1.01625]
  cpu p_u_s_o/stock 1.00296 [0.98789, 1.01827]
  cpu u_o/u_only 0.99673 [0.98466, 1.00894]
  cpu p_u_s_o/u_o 0.99991 [0.98402, 1.01606]
  cpu p_u_s_o/u_only 0.99664 [0.98088, 1.01266]
  rss_kb u_only/stock 0.99953 [0.99802, 1.00104]
  rss_kb u_o/stock 0.99994 [0.99799, 1.00188]
  rss_kb p_u_s_o/stock 0.99973 [0.99703, 1.00244]
  rss_kb u_o/u_only 1.00041 [0.99886, 1.00196]
  rss_kb p_u_s_o/u_o 0.99979 [0.99809, 1.00150]
  rss_kb p_u_s_o/u_only 1.00020 [0.99809, 1.00232]
=== wikidata (10T unpinned decode_parallel, 16 pairs) ===
  stock    wall 76.900 ms, api 46.706 ms (4.490 GB/s), RSS 266.72 MiB
  u_only   wall 76.300 ms, api 46.541 ms (4.506 GB/s), RSS 267.58 MiB
  u_o      wall 76.000 ms, api 46.333 ms (4.526 GB/s), RSS 266.09 MiB
  p_u_s_o  wall 76.850 ms, api 46.334 ms (4.526 GB/s), RSS 265.62 MiB
  wall u_only/stock 0.99713 [0.98539, 1.00901]
  wall u_o/stock 0.99285 [0.98240, 1.00341]
  wall p_u_s_o/stock 1.00104 [0.98808, 1.01417]
  wall u_o/u_only 0.99571 [0.98392, 1.00764]
  wall p_u_s_o/u_o 1.00825 [0.99204, 1.02472]
  wall p_u_s_o/u_only 1.00392 [0.99151, 1.01648]
  api_s u_only/stock 0.99753 [0.98265, 1.01262]
  api_s u_o/stock 0.99231 [0.97638, 1.00850]
  api_s p_u_s_o/stock 0.99029 [0.97687, 1.00390]
  api_s u_o/u_only 0.99477 [0.97924, 1.01055]
  api_s p_u_s_o/u_o 0.99797 [0.98245, 1.01373]
  api_s p_u_s_o/u_only 0.99275 [0.98505, 1.00050]
  cpu u_only/stock 0.99856 [0.98669, 1.01058]
  cpu u_o/stock 0.99517 [0.98275, 1.00775]
  cpu p_u_s_o/stock 0.99280 [0.98219, 1.00352]
  cpu u_o/u_only 0.99660 [0.98325, 1.01014]
  cpu p_u_s_o/u_o 0.99761 [0.98343, 1.01200]
  cpu p_u_s_o/u_only 0.99422 [0.98702, 1.00148]
  rss_kb u_only/stock 1.00351 [0.99575, 1.01133]
  rss_kb u_o/stock 1.00001 [0.99084, 1.00927]
  rss_kb p_u_s_o/stock 0.99808 [0.98875, 1.00749]
  rss_kb u_o/u_only 0.99652 [0.98799, 1.00511]
  rss_kb p_u_s_o/u_o 0.99806 [0.98876, 1.00745]
  rss_kb p_u_s_o/u_only 0.99458 [0.98839, 1.00082]
=== text-x8 (10T unpinned decode_parallel, 16 pairs) ===
  stock    wall 79.250 ms, api 67.337 ms, RSS 148.83 MiB
  u_only   wall 78.350 ms, api 66.294 ms, RSS 147.97 MiB
  u_o      wall 79.050 ms, api 67.007 ms, RSS 147.81 MiB
  p_u_s_o  wall 78.200 ms, api 66.401 ms, RSS 147.73 MiB
  wall u_only/stock 0.99284 [0.97223, 1.01388]
  wall u_o/stock 1.00286 [0.97897, 1.02733]
  wall p_u_s_o/stock 0.99032 [0.96818, 1.01298]
  wall u_o/u_only 1.01009 [0.98184, 1.03915]
  wall p_u_s_o/u_o 0.98750 [0.96446, 1.01110]
  wall p_u_s_o/u_only 0.99747 [0.97730, 1.01805]
  api_s u_only/stock 0.99410 [0.96923, 1.01960]
  api_s u_o/stock 1.00540 [0.97666, 1.03499]
  api_s p_u_s_o/stock 0.99150 [0.96443, 1.01934]
  api_s u_o/u_only 1.01137 [0.97773, 1.04617]
  api_s p_u_s_o/u_o 0.98618 [0.96112, 1.01188]
  api_s p_u_s_o/u_only 0.99739 [0.97391, 1.02143]
  cpu u_only/stock 0.99882 [0.97819, 1.01990]
  cpu u_o/stock 1.01064 [0.98609, 1.03580]
  cpu p_u_s_o/stock 0.99482 [0.97156, 1.01864]
  cpu u_o/u_only 1.01183 [0.98466, 1.03975]
  cpu p_u_s_o/u_o 0.98434 [0.96392, 1.00520]
  cpu p_u_s_o/u_only 0.99599 [0.97542, 1.01699]
  rss_kb u_only/stock 0.99483 [0.98940, 1.00028]
  rss_kb u_o/stock 0.99706 [0.98961, 1.00456]
  rss_kb p_u_s_o/stock 0.99698 [0.98960, 1.00441]
  rss_kb u_o/u_only 1.00224 [0.99641, 1.00810]
  rss_kb p_u_s_o/u_o 0.99993 [0.99387, 1.00602]
  rss_kb p_u_s_o/u_only 1.00216 [0.99489, 1.00949]
=== text (10T unpinned decode_parallel, 16 pairs) ===
  stock    wall 17.800 ms, api 16.364 ms, RSS 69.45 MiB
  u_only   wall 17.800 ms, api 16.357 ms, RSS 69.53 MiB
  u_o      wall 17.750 ms, api 16.345 ms, RSS 69.53 MiB
  p_u_s_o  wall 17.800 ms, api 16.282 ms, RSS 69.53 MiB
  wall u_only/stock 0.99828 [0.97736, 1.01965]
  wall u_o/stock 0.99674 [0.97339, 1.02064]
  wall p_u_s_o/stock 0.99876 [0.98582, 1.01186]
  wall u_o/u_only 0.99845 [0.97306, 1.02450]
  wall p_u_s_o/u_o 1.00203 [0.97384, 1.03103]
  wall p_u_s_o/u_only 1.00048 [0.97543, 1.02617]
  api_s u_only/stock 0.99897 [0.97921, 1.01912]
  api_s u_o/stock 0.99611 [0.97339, 1.01936]
  api_s p_u_s_o/stock 0.99710 [0.98261, 1.01181]
  api_s u_o/u_only 0.99714 [0.97377, 1.02108]
  api_s p_u_s_o/u_o 1.00100 [0.97278, 1.03004]
  api_s p_u_s_o/u_only 0.99814 [0.97421, 1.02264]
  cpu u_only/stock 0.99840 [0.98585, 1.01112]
  cpu u_o/stock 0.99897 [0.98822, 1.00983]
  cpu p_u_s_o/stock 0.99413 [0.98296, 1.00543]
  cpu u_o/u_only 1.00057 [0.98223, 1.01925]
  cpu p_u_s_o/u_o 0.99516 [0.98023, 1.01031]
  cpu p_u_s_o/u_only 0.99572 [0.98225, 1.00938]
  rss_kb u_only/stock 0.99972 [0.99768, 1.00177]
  rss_kb u_o/stock 0.99986 [0.99770, 1.00203]
  rss_kb p_u_s_o/stock 1.00000 [0.99782, 1.00219]
  rss_kb u_o/u_only 1.00014 [0.99866, 1.00162]
  rss_kb p_u_s_o/u_o 1.00014 [0.99848, 1.00181]
  rss_kb p_u_s_o/u_only 1.00028 [0.99860, 1.00197]
=== random (10T unpinned decode_parallel, 16 pairs) ===
  stock    wall 16.650 ms, api 15.713 ms, RSS 24.38 MiB
  u_only   wall 16.700 ms, api 15.777 ms, RSS 24.38 MiB
  u_o      wall 16.800 ms, api 15.817 ms, RSS 24.38 MiB
  p_u_s_o  wall 16.600 ms, api 15.682 ms, RSS 24.38 MiB
  wall u_only/stock 1.00708 [0.98991, 1.02455]
  wall u_o/stock 1.02291 [0.98231, 1.06518]
  wall p_u_s_o/stock 0.99777 [0.98292, 1.01284]
  wall u_o/u_only 1.01571 [0.97884, 1.05397]
  wall p_u_s_o/u_o 0.97543 [0.93320, 1.01956]
  wall p_u_s_o/u_only 0.99075 [0.97717, 1.00452]
  api_s u_only/stock 1.00695 [0.98832, 1.02593]
  api_s u_o/stock 1.02431 [0.98126, 1.06925]
  api_s p_u_s_o/stock 0.99762 [0.98227, 1.01322]
  api_s u_o/u_only 1.01724 [0.97807, 1.05798]
  api_s p_u_s_o/u_o 0.97395 [0.92870, 1.02140]
  api_s p_u_s_o/u_only 0.99074 [0.97595, 1.00575]
  cpu u_only/stock 0.99713 [0.98226, 1.01222]
  cpu u_o/stock 1.00116 [0.98316, 1.01949]
  cpu p_u_s_o/stock 0.99378 [0.97393, 1.01404]
  cpu u_o/u_only 1.00404 [0.99050, 1.01778]
  cpu p_u_s_o/u_o 0.99263 [0.97905, 1.00640]
  cpu p_u_s_o/u_only 0.99664 [0.98711, 1.00627]
  rss_kb u_only/stock 0.99840 [0.99419, 1.00262]
  rss_kb u_o/stock 0.99880 [0.99446, 1.00316]
  rss_kb p_u_s_o/stock 1.00160 [0.99798, 1.00523]
  rss_kb u_o/u_only 1.00041 [0.99619, 1.00464]
  rss_kb p_u_s_o/u_o 1.00280 [0.99907, 1.00654]
  rss_kb p_u_s_o/u_only 1.00321 [1.00016, 1.00627]
VERDICT RETIRE-COMPOSITION
```

</details>
