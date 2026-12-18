### #3481 · ADVANCE-QBASE

On Wikidata ×4 (838,800,784 B), qbase cut the complete contiguous `decode_parallel` call from **160.49 ms fused to 146.76 ms** at ten unrestricted threads. The 16-round paired geometric ratio was 0.9179 [0.9117, 0.9241]. Against released 0.5.31, qbase reached 0.8556 [0.8430, 0.8683]. Fused is the matched #3491 mechanism staged on the same .31 tree. An integrated production comparison remains necessary.

| Arm | Median API ms | GB/s | Wall ms | CPU s | Median peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stock | 170.85 | 4.910 | 280.40 | 1.85965 | 906.0 |
| Fused | 160.49 | 5.227 | 268.30 | 1.75510 | 904.5 |
| Qbase | 146.76 | 5.715 | 258.10 | 1.62550 | 901.2 |
| Qearly | 148.08 | 5.665 | 256.55 | 1.63545 | 896.1 |

Q3 (qearly) beat fused at 0.9221 [0.9192, 0.9250] and stock at 0.8595 [0.8492, 0.8699]. Its API ratio to qbase was 1.0046 [0.9966, 1.0127]. Both passed stock gates, so the point above unity selects qbase. Earlier publication and direct spelling together yielded no demonstrated incremental call gain. The lower Q3 RSS and wall medians do not change that decision.

All 320 samples succeeded. On the pool route the untimed ×4 checks require 932 accepted programs per deferred arm and positive early publication for Q3. Qbase/fused wall, CPU and RSS ratios were 0.9572, 0.9278 and 0.9962. All guards passed against stock. Watch text ×8 against fused at 1.0277 [0.9969, 1.0595] API. Random API rose 0.79% versus stock.

For 0.5.33, isolate qbase's deferred interval tour on the production whole-output path. Preserve fallback and malformed input behaviour, audit output bounds, final lengths and CRC errors, and compare the integrated port directly with 0.5.32 including text ×8. Leave Q3 out of that first transfer.

## Reproduction

The [registration](https://github.com/lmmx/mibz2/blob/b466844fa07a17c0afc2cd0d4bce1ee6c307e1c5/bench/cooperative/bench-deferred-interval-tour-i9.json) at runner `b466844fa07a17c0afc2cd0d4bce1ee6c307e1c5` has canonical SHA-256 `81f3fe3a7eb15d2dc12c746d7b66d2b68c859dcafc4c744600568837b49c4727`. Its source roles are baseline `a264d6e965dd982982eafc67d75472ea60091b70`, candidate `34f82d25ac29caa6ae7a80836998d27161677b6f`. The attempt `bench-deferred-interval-tour-i9/20261217T005149Z-b466844fa07a` ended with exit zero on the i9-10900K. All 2 ordered batches matched their receipts, archive sidecars and the final records byte for byte. No overrun, sample error or output disagreement. The pinned grid and carry checks passed.

| Batch | Archive commit | SHA-256 | Effort (s) |
| --- | --- | --- | ---: |
| batch-0000 | 422c48b28a785423a8367a5906724dc26ff9f13d | 39872073849f508a452dc2fcf36313cefb0355fbd1d79e09f96e84370f767e7e | 581.12 |
| batch-0001 | ac48ce9c7137442146c923e72c452b76142d344d | 4e0abc314bc283a8858cf5e416e206d2bae41e3a19e917667d1ef38a3b68a227 | 424.146 |

From a clean checkout at the runner pin with the evidence commits fetched, replay the unchanged scorer as follows.

```sh
git show ac48ce9c7137442146c923e72c452b76142d344d:bench-deferred-interval-tour-i9/20261217T005149Z-b466844fa07a-batch-0001.tar.gz > final.tar.gz
echo '4e0abc314bc283a8858cf5e416e206d2bae41e3a19e917667d1ef38a3b68a227  final.tar.gz' | sha256sum -c -
tar -xzf final.tar.gz
python3 -B research/composition-probes/bwt-interval-rle1-tilecrc-spell/i9/score.py 20261217T005149Z-b466844fa07a-batch-0001 --pin b466844fa07a17c0afc2cd0d4bce1ee6c307e1c5
```

<details>
<summary>Frozen scorer output</summary>

```text
=== wikidata-x4 (16 pairs) ===
  stock : api= 170.85ms (4.910 GB/s)  wall= 280.40ms  cpu=1859.65ms  rss= 906.0MiB
  fused : api= 160.49ms (5.227 GB/s)  wall= 268.30ms  cpu=1755.10ms  rss= 904.5MiB
  qbase : api= 146.76ms (5.715 GB/s)  wall= 258.10ms  cpu=1625.50ms  rss= 901.2MiB
  qearly: api= 148.08ms (5.665 GB/s)  wall= 256.55ms  cpu=1635.45ms  rss= 896.1MiB
  api_s : fused/stock=0.9321[0.9200,0.9444]  qbase/stock=0.8556[0.8430,0.8683]  qearly/stock=0.8595[0.8492,0.8699]  qearly/qbase=1.0046[0.9966,1.0127]  qearly/fused=0.9221[0.9192,0.9250]  qbase/fused=0.9179[0.9117,0.9241]
  wall  : fused/stock=0.9583[0.9473,0.9693]  qbase/stock=0.9173[0.9062,0.9284]  qearly/stock=0.9159[0.9057,0.9261]  qearly/qbase=0.9985[0.9860,1.0112]  qearly/fused=0.9558[0.9472,0.9645]  qbase/fused=0.9572[0.9500,0.9645]
  cpu   : fused/stock=0.9372[0.9266,0.9480]  qbase/stock=0.8696[0.8592,0.8800]  qearly/stock=0.8732[0.8644,0.8820]  qearly/qbase=1.0042[0.9977,1.0106]  qearly/fused=0.9317[0.9280,0.9354]  qbase/fused=0.9278[0.9237,0.9319]
  rss_kb: fused/stock=0.9989[0.9970,1.0009]  qbase/stock=0.9952[0.9930,0.9973]  qearly/stock=0.9894[0.9878,0.9910]  qearly/qbase=0.9942[0.9935,0.9950]  qearly/fused=0.9905[0.9895,0.9915]  qbase/fused=0.9962[0.9955,0.9969]
=== wikidata (16 pairs) ===
  stock : api=  48.96ms (4.283 GB/s)  wall=  78.70ms  cpu= 568.85ms  rss= 266.2MiB
  fused : api=  46.26ms (4.533 GB/s)  wall=  75.85ms  cpu= 543.90ms  rss= 266.3MiB
  qbase : api=  42.70ms (4.912 GB/s)  wall=  72.20ms  cpu= 509.35ms  rss= 257.8MiB
  qearly: api=  43.09ms (4.866 GB/s)  wall=  72.60ms  cpu= 513.85ms  rss= 254.8MiB
  api_s : fused/stock=0.9459[0.9363,0.9556]  qbase/stock=0.8688[0.8587,0.8791]  qearly/stock=0.8798[0.8687,0.8910]  qearly/qbase=1.0126[1.0054,1.0198]  qearly/fused=0.9301[0.9202,0.9400]  qbase/fused=0.9185[0.9106,0.9265]
  wall  : fused/stock=0.9647[0.9531,0.9764]  qbase/stock=0.9198[0.9097,0.9300]  qearly/stock=0.9256[0.9148,0.9365]  qearly/qbase=1.0064[0.9921,1.0209]  qearly/fused=0.9595[0.9497,0.9694]  qbase/fused=0.9534[0.9417,0.9653]
  cpu   : fused/stock=0.9543[0.9476,0.9610]  qbase/stock=0.8947[0.8885,0.9008]  qearly/stock=0.9050[0.8969,0.9133]  qearly/qbase=1.0116[1.0059,1.0173]  qearly/fused=0.9484[0.9415,0.9553]  qbase/fused=0.9375[0.9333,0.9418]
  rss_kb: fused/stock=0.9995[0.9944,1.0046]  qbase/stock=0.9677[0.9629,0.9725]  qearly/stock=0.9572[0.9526,0.9618]  qearly/qbase=0.9892[0.9861,0.9922]  qearly/fused=0.9577[0.9540,0.9614]  qbase/fused=0.9682[0.9651,0.9712]
=== text-x8 (16 pairs) ===
  stock : api=  68.81ms  wall=  80.60ms  cpu= 615.45ms  rss= 147.0MiB
  fused : api=  67.04ms  wall=  78.25ms  cpu= 602.60ms  rss= 148.5MiB
  qbase : api=  68.52ms  wall=  80.25ms  cpu= 611.50ms  rss= 147.9MiB
  qearly: api=  67.19ms  wall=  78.65ms  cpu= 602.10ms  rss= 147.0MiB
  api_s : fused/stock=0.9801[0.9513,1.0098]  qbase/stock=1.0073[0.9727,1.0431]  qearly/stock=0.9885[0.9603,1.0174]  qearly/qbase=0.9813[0.9606,1.0025]  qearly/fused=1.0085[0.9796,1.0383]  qbase/fused=1.0277[0.9969,1.0595]
  wall  : fused/stock=0.9814[0.9571,1.0064]  qbase/stock=1.0036[0.9732,1.0349]  qearly/stock=0.9880[0.9644,1.0123]  qearly/qbase=0.9845[0.9669,1.0023]  qearly/fused=1.0067[0.9809,1.0332]  qbase/fused=1.0226[0.9958,1.0502]
  cpu   : fused/stock=0.9870[0.9631,1.0114]  qbase/stock=1.0055[0.9772,1.0347]  qearly/stock=0.9907[0.9665,1.0156]  qearly/qbase=0.9853[0.9678,1.0031]  qearly/fused=1.0038[0.9789,1.0294]  qbase/fused=1.0188[0.9937,1.0445]
  rss_kb: fused/stock=1.0072[1.0005,1.0140]  qbase/stock=1.0003[0.9924,1.0082]  qearly/stock=0.9975[0.9895,1.0056]  qearly/qbase=0.9972[0.9901,1.0044]  qearly/fused=0.9903[0.9827,0.9981]  qbase/fused=0.9931[0.9875,0.9987]
=== text (16 pairs) ===
  stock : api=  16.38ms  wall=  17.75ms  cpu= 189.75ms  rss=  69.4MiB
  fused : api=  16.23ms  wall=  17.65ms  cpu= 188.20ms  rss=  69.4MiB
  qbase : api=  16.33ms  wall=  17.70ms  cpu= 192.20ms  rss=  69.2MiB
  qearly: api=  16.34ms  wall=  17.85ms  cpu= 187.95ms  rss=  69.4MiB
  api_s : fused/stock=0.9934[0.9821,1.0048]  qbase/stock=0.9935[0.9764,1.0109]  qearly/stock=0.9963[0.9795,1.0133]  qearly/qbase=1.0028[0.9820,1.0240]  qearly/fused=1.0029[0.9888,1.0172]  qbase/fused=1.0001[0.9836,1.0169]
  wall  : fused/stock=0.9931[0.9806,1.0058]  qbase/stock=0.9961[0.9782,1.0143]  qearly/stock=0.9989[0.9814,1.0167]  qearly/qbase=1.0028[0.9820,1.0240]  qearly/fused=1.0058[0.9909,1.0210]  qbase/fused=1.0030[0.9865,1.0198]
  cpu   : fused/stock=0.9936[0.9817,1.0056]  qbase/stock=1.0103[1.0041,1.0165]  qearly/stock=0.9932[0.9817,1.0049]  qearly/qbase=0.9831[0.9742,0.9921]  qearly/fused=0.9996[0.9864,1.0130]  qbase/fused=1.0168[1.0060,1.0277]
  rss_kb: fused/stock=0.9990[0.9969,1.0011]  qbase/stock=0.9973[0.9947,0.9999]  qearly/stock=0.9992[0.9966,1.0017]  qearly/qbase=1.0018[0.9998,1.0039]  qearly/fused=1.0001[0.9978,1.0025]  qbase/fused=0.9983[0.9959,1.0007]
=== random (16 pairs) ===
  stock : api=  15.78ms  wall=  16.65ms  cpu= 145.65ms  rss=  24.2MiB
  fused : api=  15.78ms  wall=  16.70ms  cpu= 145.70ms  rss=  24.3MiB
  qbase : api=  15.83ms  wall=  16.85ms  cpu= 146.00ms  rss=  24.3MiB
  qearly: api=  15.89ms  wall=  16.85ms  cpu= 146.90ms  rss=  24.4MiB
  api_s : fused/stock=1.0147[0.9954,1.0344]  qbase/stock=1.0079[0.9960,1.0200]  qearly/stock=1.0130[0.9976,1.0286]  qearly/qbase=1.0050[0.9897,1.0207]  qearly/fused=0.9983[0.9775,1.0196]  qbase/fused=0.9933[0.9725,1.0145]
  wall  : fused/stock=1.0140[0.9946,1.0338]  qbase/stock=1.0080[0.9971,1.0189]  qearly/stock=1.0117[0.9967,1.0268]  qearly/qbase=1.0037[0.9892,1.0184]  qearly/fused=0.9977[0.9778,1.0180]  qbase/fused=0.9940[0.9737,1.0147]
  cpu   : fused/stock=0.9996[0.9872,1.0123]  qbase/stock=1.0005[0.9967,1.0042]  qearly/stock=1.0029[0.9907,1.0152]  qearly/qbase=1.0024[0.9906,1.0145]  qearly/fused=1.0033[0.9946,1.0120]  qbase/fused=1.0008[0.9877,1.0141]
  rss_kb: fused/stock=1.0016[0.9967,1.0065]  qbase/stock=1.0044[0.9995,1.0094]  qearly/stock=1.0032[0.9990,1.0074]  qearly/qbase=0.9988[0.9919,1.0057]  qearly/fused=1.0016[0.9967,1.0065]  qbase/fused=1.0028[0.9981,1.0075]
VERDICT: ADVANCE-QBASE
```

</details>
