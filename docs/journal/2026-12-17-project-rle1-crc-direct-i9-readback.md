### #3588 · ADVANCE-STANDALONE-COMPOSE

Wikidata ×4 (838,800,784 B) returned as a fresh contiguous vector at ten unrestricted threads took **163.805 ms (5.121 GB/s)** for project. Its paired API ratio was 0.9581 [0.9436, 0.9728] against .31 and 1.0271 [1.0118, 1.0427] against prod3491, the #3577 production tree. Project loses to production despite a positive standalone result. All 400 measurements succeeded across 16 paired rounds per corpus. Only this registration contributes evidence, excluding earlier withdrawn plans.

| Arm | Median API ms | GB/s | Process wall ms | CPU s | Median peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stock | 171.108 | 4.902 | 282.15 | 1.84495 | 906.56 |
| prod3491 | 160.055 | 5.241 | 271.05 | 1.73690 | 904.30 |
| Carried | 168.907 | 4.966 | 280.10 | 1.82455 | 904.92 |
| Lifetime | 171.597 | 4.888 | 283.00 | 1.85180 | 897.03 |
| Project | 163.805 | 5.121 | 275.80 | 1.77825 | 896.95 |

Carried/stock measured 0.9818 [0.9741, 0.9897]. Separating the buffer lifetime cost time at 1.0245 [1.0099, 1.0393] versus carried. Read-only page projection improved on lifetime at 0.9525 [0.9370, 0.9682]. Against production, project wall was 1.0180, CPU 1.0268 and median paired RSS 0.9911. All guards passed. Random API was 1.0152 [0.9748, 1.0573] against stock, leaving uncertainty above 1.05.

Keep projection as a separate research idea. Any further comparison should isolate it on the production path and retain tests for runs across page seams, fallback and malformed CRCs. Prefer #3481 qbase for a first 0.5.33 transfer. No adoption follows here.

The reviewed runner survived squash merge #3588 and queue PR #3599 at its exact pin. [Ready dispatch](https://github.com/lmmx/mibz2/actions/runs/49947004997) led to one physical attempt with 1,169 seconds of measured effort from a budget of 2,400.

## Reproduction

The [registration](https://github.com/lmmx/mibz2/blob/d4439e38547c6e633327ebbdd3ff7661093b0335/bench/cooperative/bench-project-rle1-crc-direct-i9.json) at runner `d4439e38547c6e633327ebbdd3ff7661093b0335` has canonical SHA-256 `049112c58e6afd0528a83e08ec8c47cd094dc426c558ac71114e7aa3f289f329`. Its source roles are baseline `645f24b2b5bb97f5742686d94a3383d01393aff2`, candidate `4b2026d3c764aba90b2a4ccf94cc830381047b13`, reference `020a96d397ab50d6d3a02b93d129cb3b36fab5af`. The attempt `bench-project-rle1-crc-direct-i9/20261217T010956Z-d4439e38547c` ended with exit zero on the i9-10900K. All 2 ordered batches matched their receipts, archive sidecars and the final records byte for byte. No overrun, sample error or output disagreement. The pinned grid and carry checks passed.

| Batch | Archive commit | SHA-256 | Effort (s) |
| --- | --- | --- | ---: |
| batch-0000 | ff6fc464c6132872692514d46033540251a0bff5 | 06deadfa07c64de6aeb654256eea185355e131ae77230691533875f032c4e8b2 | 644.203 |
| batch-0001 | 2cff7298f57a86d4d46b56f894a1eef8a9cd223a | 6b708594fdf0f83533e4c358ad38c6c5313027f997b776d2fe22c25859782235 | 524.809 |

From a clean checkout at the runner pin with the evidence commits fetched, replay the unchanged scorer as follows.

```sh
git show 2cff7298f57a86d4d46b56f894a1eef8a9cd223a:bench-project-rle1-crc-direct-i9/20261217T010956Z-d4439e38547c-batch-0001.tar.gz > final.tar.gz
echo '6b708594fdf0f83533e4c358ad38c6c5313027f997b776d2fe22c25859782235  final.tar.gz' | sha256sum -c -
tar -xzf final.tar.gz
python3 -B research/composition-probes/project-rle1-crc-direct-i9/score.py --bundle 20261217T010956Z-d4439e38547c-batch-0001 --pin d4439e38547c6e633327ebbdd3ff7661093b0335
```

<details>
<summary>Frozen scorer output</summary>

```text

== wikidata-x4 (16 paired rounds) ==
  api_s  project/stock=0.9581[0.9436,0.9728]  project/prod3491=1.0271[1.0118,1.0427]  carried/stock=0.9818[0.9741,0.9897]  lifetime/carried=1.0245[1.0099,1.0393]  project/lifetime=0.9525[0.9370,0.9682]  prod3491/stock=0.9328[0.9241,0.9416]
  wall   project/stock=0.9767[0.9629,0.9907]  project/prod3491=1.0180[1.0035,1.0328]  carried/stock=0.9909[0.9809,1.0009]  lifetime/carried=1.0127[1.0023,1.0233]  project/lifetime=0.9733[0.9610,0.9857]  prod3491/stock=0.9594[0.9497,0.9692]
  cpu    project/stock=0.9635[0.9508,0.9763]  project/prod3491=1.0268[1.0141,1.0396]  carried/stock=0.9837[0.9758,0.9916]  lifetime/carried=1.0242[1.0118,1.0368]  project/lifetime=0.9563[0.9431,0.9697]  prod3491/stock=0.9383[0.9305,0.9462]
  rss    project/stock=0.9892  project/prod3491=0.9911  carried/stock=0.9983  lifetime/carried=0.9920  project/lifetime=0.9990  prod3491/stock=0.9978
  GB/s   stock=4.902(api)/2.973(wall)  prod3491=5.241(api)/3.095(wall)  carried=4.966(api)/2.995(wall)  lifetime=4.888(api)/2.964(wall)  project=5.121(api)/3.041(wall)

== wikidata (16 paired rounds) ==
  api_s  project/stock=0.9504[0.9418,0.9590]  project/prod3491=0.9997[0.9815,1.0182]  carried/stock=0.9808[0.9656,0.9963]  lifetime/carried=1.0028[0.9934,1.0123]  project/lifetime=0.9662[0.9513,0.9814]  prod3491/stock=0.9507[0.9311,0.9706]
  wall   project/stock=0.9693[0.9535,0.9853]  project/prod3491=1.0019[0.9862,1.0180]  carried/stock=0.9884[0.9744,1.0026]  lifetime/carried=0.9976[0.9893,1.0059]  project/lifetime=0.9830[0.9697,0.9965]  prod3491/stock=0.9674[0.9511,0.9840]
  cpu    project/stock=0.9613[0.9534,0.9694]  project/prod3491=1.0064[0.9936,1.0195]  carried/stock=0.9843[0.9747,0.9940]  lifetime/carried=1.0068[0.9996,1.0141]  project/lifetime=0.9700[0.9585,0.9817]  prod3491/stock=0.9552[0.9411,0.9694]
  rss    project/stock=0.9741  project/prod3491=0.9720  carried/stock=0.9968  lifetime/carried=0.9689  project/lifetime=1.0024  prod3491/stock=0.9977
  GB/s   stock=4.282(api)/2.665(wall)  prod3491=4.504(api)/2.745(wall)  carried=4.324(api)/2.682(wall)  lifetime=4.323(api)/2.690(wall)  project=4.479(api)/2.754(wall)

== text-x8 (16 paired rounds) ==
  api_s  project/stock=1.0068[0.9757,1.0389]  project/prod3491=1.0047[0.9748,1.0355]  carried/stock=1.0179[0.9902,1.0462]  lifetime/carried=0.9942[0.9655,1.0237]  project/lifetime=0.9949[0.9577,1.0336]  prod3491/stock=1.0021[0.9766,1.0282]
  wall   project/stock=1.0040[0.9779,1.0307]  project/prod3491=1.0029[0.9757,1.0310]  carried/stock=1.0129[0.9900,1.0363]  lifetime/carried=0.9950[0.9688,1.0219]  project/lifetime=0.9962[0.9640,1.0295]  prod3491/stock=1.0010[0.9769,1.0258]
  cpu    project/stock=1.0070[0.9804,1.0344]  project/prod3491=1.0036[0.9763,1.0316]  carried/stock=1.0166[0.9929,1.0409]  lifetime/carried=0.9936[0.9671,1.0208]  project/lifetime=0.9970[0.9638,1.0313]  prod3491/stock=1.0034[0.9821,1.0252]
  rss    project/stock=1.0027  project/prod3491=0.9984  carried/stock=1.0058  lifetime/carried=0.9989  project/lifetime=1.0021  prod3491/stock=1.0011

== text (16 paired rounds) ==
  api_s  project/stock=1.0021[0.9786,1.0261]  project/prod3491=1.0105[0.9920,1.0294]  carried/stock=0.9872[0.9684,1.0064]  lifetime/carried=1.0041[0.9852,1.0233]  project/lifetime=1.0109[0.9939,1.0282]  prod3491/stock=0.9916[0.9724,1.0113]
  wall   project/stock=1.0014[0.9783,1.0251]  project/prod3491=1.0112[0.9949,1.0278]  carried/stock=0.9883[0.9683,1.0086]  lifetime/carried=1.0027[0.9830,1.0229]  project/lifetime=1.0106[0.9942,1.0272]  prod3491/stock=0.9903[0.9692,1.0119]
  cpu    project/stock=1.0028[0.9943,1.0115]  project/prod3491=1.0039[0.9950,1.0128]  carried/stock=0.9999[0.9902,1.0096]  lifetime/carried=1.0060[0.9934,1.0187]  project/lifetime=0.9970[0.9878,1.0063]  prod3491/stock=0.9990[0.9884,1.0096]
  rss    project/stock=1.0011  project/prod3491=1.0000  carried/stock=1.0022  lifetime/carried=0.9978  project/lifetime=1.0022  prod3491/stock=1.0000

== random (16 paired rounds) ==
  api_s  project/stock=1.0152[0.9748,1.0573]  project/prod3491=1.0093[0.9684,1.0520]  carried/stock=0.9974[0.9825,1.0124]  lifetime/carried=0.9911[0.9826,0.9995]  project/lifetime=1.0271[0.9843,1.0717]  prod3491/stock=1.0058[0.9913,1.0206]
  wall   project/stock=1.0149[0.9756,1.0558]  project/prod3491=1.0091[0.9690,1.0508]  carried/stock=0.9993[0.9853,1.0136]  lifetime/carried=0.9895[0.9805,0.9986]  project/lifetime=1.0264[0.9846,1.0699]  prod3491/stock=1.0058[0.9923,1.0195]
  cpu    project/stock=0.9967[0.9881,1.0055]  project/prod3491=0.9966[0.9864,1.0070]  carried/stock=0.9960[0.9861,1.0060]  lifetime/carried=0.9971[0.9884,1.0059]  project/lifetime=1.0036[0.9948,1.0124]  prod3491/stock=1.0001[0.9903,1.0100]
  rss    project/stock=1.0000  project/prod3491=1.0000  carried/stock=1.0000  lifetime/carried=1.0000  project/lifetime=1.0000  prod3491/stock=1.0000

VERDICT ADVANCE-STANDALONE-COMPOSE
```

</details>
