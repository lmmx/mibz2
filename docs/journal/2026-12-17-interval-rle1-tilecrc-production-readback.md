### #3497 · DEVELOP-EW on released 0.5.31

On Wikidata ×4 (838,800,784 B), ten unrestricted threads, the combined EW arm returned a fresh contiguous vector in **162.266 ms (5.169 GB/s)** against 169.111 ms (4.960 GB/s). The paired API ratio over 12 rounds was 0.95822 [0.94538, 0.97124]. The child repeats the compressed Wikidata input four times before the API clock and checks the length after hashing. The grid contains 576 successful measurements across both routes.

| Whole-output arm | Median API ms | Process wall ms | CPU s | Median peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Stock | 169.111 | 284.35 | 1.87745 | 921.96 |
| W, wide spelling | 166.978 | 280.20 | 1.85250 | 920.16 |
| E, interval RLE1 and tile CRC | 163.144 | 275.30 | 1.81470 | 919.07 |
| EW | 162.266 | 274.75 | 1.80875 | 921.96 |

E carries most of the benefit. EW beat W at 0.96782 [0.95799, 0.97775], while EW/E was 0.99731 [0.98734, 1.00738]. The factorial cannot split interval RLE1 from tile CRC. CPU and wall improved, RSS stayed flat. Random whole-output API rose 2.04%, inside the 5% guard. On the separate lent route EW reached 129.866 ms versus 135.471 ms, and EW/E was 0.98590 [0.97348, 0.99848].

No matched #3577 arm exists here. If pursued, isolate E against fused production first, keeping W separable and checking interval boundaries, CRC failures and random inputs. This is a development result only.

## Reproduction

The [registration](https://github.com/lmmx/mibz2/blob/f7ade6543baff2a1d865cdfb5b79994a136ae425/bench/cooperative/bench-interval-rle1-tilecrc-i9.json) at runner `f7ade6543baff2a1d865cdfb5b79994a136ae425` has canonical SHA-256 `5850d61ccae5d640dd4a344d01f60015cef7fc18feec2ef40dd2d1e656368bca`. Its source roles are baseline `a264d6e965dd982982eafc67d75472ea60091b70`, candidate `17fe780cb5b6ff08caccc1001a95e301b123efe5`. The attempt `bench-interval-rle1-tilecrc-i9/20261216T233751Z-f7ade6543baf` ended with exit zero on the i9-10900K. All 4 ordered batches matched their receipts, archive sidecars and the final records byte for byte. No overrun, sample error or output disagreement. The pinned grid and carry checks passed.

| Batch | Archive commit | SHA-256 | Effort (s) |
| --- | --- | --- | ---: |
| batch-0000 | 465201487cda89e0d9fb39b5842eb3d023415dbf | fb3e41391641094c9dac50e5c2b2fec8c838ad0c1cb3a7d55fdfd6b8047eb13a | 586.183 |
| batch-0001 | 95817a136605ca13d79c12e29b8694ad25bd92fc | fd6de00dc77cb947dc6cdde1343eef1790d0d127a7b6c20dafd4e83d8c8ca879 | 449.536 |
| batch-0002 | 4e593232aa241353d3d9091a819e28804605a83c | ae81e96fb41194062f0a5dd278d6df1f143974e2c319274627dbe3df88e24c55 | 444.904 |
| batch-0003 | eac66b135a82fc50a32f3679af8269ea46b23ddd | 34ab2e547f7f2dcdff12ceede1e7258737595f4e05f19874c5aa733680542601 | 444.864 |

From a clean checkout at the runner pin with the evidence commits fetched, replay the unchanged scorer as follows.

```sh
git show eac66b135a82fc50a32f3679af8269ea46b23ddd:bench-interval-rle1-tilecrc-i9/20261216T233751Z-f7ade6543baf-batch-0003.tar.gz > final.tar.gz
echo '34ab2e547f7f2dcdff12ceede1e7258737595f4e05f19874c5aa733680542601  final.tar.gz' | sha256sum -c -
tar -xzf final.tar.gz
python3 -B research/composition-probes/interval-rle1-tilecrc-production/score.py 20261216T233751Z-f7ade6543baf-batch-0003 f7ade6543baff2a1d865cdfb5b79994a136ae425
```

<details>
<summary>Frozen scorer output</summary>

```text
Carried inputs f7ade6543baff2a1d865cdfb5b79994a136ae425 5850d61ccae5d640dd4a344d01f60015cef7fc18feec2ef40dd2d1e656368bca
wikidata stock_lent   10T wall=155.500 ms  api=135.471 ms (6.192 GB/s)  RSS=107.51 MiB
wikidata w_lent       10T wall=155.150 ms  api=135.705 ms (6.181 GB/s)  RSS=107.43 MiB
wikidata e_lent       10T wall=151.600 ms  api=132.558 ms (6.328 GB/s)  RSS=107.98 MiB
wikidata ew_lent      10T wall=149.550 ms  api=129.866 ms (6.459 GB/s)  RSS=108.21 MiB
wikidata stock_whole  10T wall=284.350 ms  api=169.111 ms (4.960 GB/s)  RSS=921.96 MiB
wikidata w_whole      10T wall=280.200 ms  api=166.978 ms (5.023 GB/s)  RSS=920.16 MiB
wikidata e_whole      10T wall=275.300 ms  api=163.144 ms (5.141 GB/s)  RSS=919.07 MiB
wikidata ew_whole     10T wall=274.750 ms  api=162.266 ms (5.169 GB/s)  RSS=921.96 MiB
wikidata api_s  ew_lent/stock_lent   0.96099 [0.95100, 0.97109]
wikidata api_s  w_lent/stock_lent    0.98997 [0.97801, 1.00207]
wikidata api_s  e_lent/stock_lent    0.97473 [0.96611, 0.98343]
wikidata api_s  ew_lent/w_lent       0.97073 [0.95579, 0.98591]
wikidata api_s  ew_lent/e_lent       0.98590 [0.97348, 0.99848]
wikidata api_s  ew_whole/stock_whole 0.95822 [0.94538, 0.97124]
wikidata api_s  w_whole/stock_whole  0.99008 [0.98034, 0.99992]
wikidata api_s  e_whole/stock_whole  0.96081 [0.94884, 0.97292]
wikidata api_s  ew_whole/w_whole     0.96782 [0.95799, 0.97775]
wikidata api_s  ew_whole/e_whole     0.99731 [0.98734, 1.00738]
wikidata api_s  interaction_ew_lent  0.99589 [0.97525, 1.01697]
wikidata api_s  interaction_ew_whole 1.00730 [0.99501, 1.01974]
wikidata wall   ew_lent/stock_lent   0.96295 [0.95599, 0.96997]
wikidata wall   w_lent/stock_lent    0.99110 [0.98039, 1.00193]
wikidata wall   e_lent/stock_lent    0.97693 [0.96933, 0.98459]
wikidata wall   ew_lent/w_lent       0.97160 [0.95809, 0.98530]
wikidata wall   ew_lent/e_lent       0.98570 [0.97503, 0.99648]
wikidata wall   ew_whole/stock_whole 0.97427 [0.96370, 0.98495]
wikidata wall   w_whole/stock_whole  0.99361 [0.97977, 1.00765]
wikidata wall   e_whole/stock_whole  0.97783 [0.96845, 0.98730]
wikidata wall   ew_whole/w_whole     0.98053 [0.96840, 0.99281]
wikidata wall   ew_whole/e_whole     0.99635 [0.98647, 1.00634]
wikidata wall   interaction_ew_lent  0.99455 [0.97571, 1.01375]
wikidata wall   interaction_ew_whole 1.00276 [0.98600, 1.01980]
wikidata cpu    ew_lent/stock_lent   0.96948 [0.95801, 0.98108]
wikidata cpu    w_lent/stock_lent    0.99170 [0.97668, 1.00695]
wikidata cpu    e_lent/stock_lent    0.98118 [0.97085, 0.99162]
wikidata cpu    ew_lent/w_lent       0.97759 [0.96070, 0.99477]
wikidata cpu    ew_lent/e_lent       0.98807 [0.97363, 1.00273]
wikidata cpu    ew_whole/stock_whole 0.96303 [0.95078, 0.97545]
wikidata cpu    w_whole/stock_whole  0.99162 [0.98250, 1.00081]
wikidata cpu    e_whole/stock_whole  0.96542 [0.95469, 0.97627]
wikidata cpu    ew_whole/w_whole     0.97118 [0.96175, 0.98069]
wikidata cpu    ew_whole/e_whole     0.99753 [0.98794, 1.00721]
wikidata cpu    interaction_ew_lent  0.99634 [0.97333, 1.01990]
wikidata cpu    interaction_ew_whole 1.00596 [0.99429, 1.01777]
wikidata rss_kb ew_lent/stock_lent   1.00861 [0.99862, 1.01870]
wikidata rss_kb w_lent/stock_lent    1.00446 [0.99180, 1.01729]
wikidata rss_kb e_lent/stock_lent    1.00927 [0.99584, 1.02289]
wikidata rss_kb ew_lent/w_lent       1.00413 [0.99076, 1.01768]
wikidata rss_kb ew_lent/e_lent       0.99934 [0.98626, 1.01260]
wikidata rss_kb ew_whole/stock_whole 1.00026 [0.99687, 1.00365]
wikidata rss_kb w_whole/stock_whole  0.99904 [0.99572, 1.00238]
wikidata rss_kb e_whole/stock_whole  0.99780 [0.99451, 1.00111]
wikidata rss_kb ew_whole/w_whole     1.00121 [0.99868, 1.00375]
wikidata rss_kb ew_whole/e_whole     1.00246 [0.99859, 1.00635]
wikidata rss_kb interaction_ew_lent  0.99490 [0.97377, 1.01650]
wikidata rss_kb interaction_ew_whole 1.00342 [0.99851, 1.00835]
guard text     api_s ew_lent/stock_lent   1.00738 [0.97686, 1.03886]
guard text     api_s w_lent/stock_lent    1.01179 [0.98946, 1.03462]
guard text     api_s ew_whole/stock_whole 0.98333 [0.96725, 0.99967]
guard text     api_s w_whole/stock_whole  0.99512 [0.97256, 1.01820]
guard runs     api_s ew_lent/stock_lent   0.98683 [0.94089, 1.03500]
guard runs     api_s w_lent/stock_lent    0.97469 [0.94325, 1.00718]
guard runs     api_s ew_whole/stock_whole 0.98169 [0.96387, 0.99983]
guard runs     api_s w_whole/stock_whole  1.00323 [0.98522, 1.02158]
guard pattern  api_s ew_lent/stock_lent   0.99522 [0.97376, 1.01716]
guard pattern  api_s w_lent/stock_lent    0.98149 [0.94571, 1.01862]
guard pattern  api_s ew_whole/stock_whole 0.99928 [0.96885, 1.03065]
guard pattern  api_s w_whole/stock_whole  1.01861 [0.98466, 1.05374]
guard records  api_s ew_lent/stock_lent   0.99581 [0.97775, 1.01421]
guard records  api_s w_lent/stock_lent    1.00990 [0.98666, 1.03368]
guard records  api_s ew_whole/stock_whole 0.99502 [0.98072, 1.00954]
guard records  api_s w_whole/stock_whole  1.01300 [0.98914, 1.03742]
guard random   api_s ew_lent/stock_lent   0.99487 [0.97844, 1.01158]
guard random   api_s w_lent/stock_lent    0.99384 [0.97586, 1.01215]
guard random   api_s ew_whole/stock_whole 1.02035 [1.00060, 1.04049]
guard random   api_s w_whole/stock_whole  1.00730 [0.98892, 1.02602]
VERDICT DEVELOP-EW
```

</details>
