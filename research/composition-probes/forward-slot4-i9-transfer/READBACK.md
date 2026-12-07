# Forward Slot4 physical transfer readback

The single registered physical attempt returned **REGRESSES**. All four text
confidence intervals are above one, so the frozen primary-harm rule vetoes a
production port despite Wikidata gains. The registration and executable are
unchanged. This result measures the matched OpenFwdSotaCells/OpenCells pair under
the registered pipeline; it is neither adoption nor a permission to repeat.

## Immutable evidence

- Exact ready/source pin: `bfa9fd7b1281eaa2b27779917dec54ffbe05372a` (#2430).
- [Archive](https://github.com/lmmx/mibz2/blob/735109389224c454a3ebe566de422e03c6218422/forward-slot4-transfer/20261203T101808Z.tar.gz): 12,136 bytes.
- SHA-256: `a2e2cd6ccbff626426c40a4d60aebd85a010a63edc39825b385a77c974e23e75`.
- Receipt: `receipts/bench-forward-slot4-transfer/20261203T101803Z-bfa9fd7b1281/` on evidence.
- Actual run: 2026-12-03 10:18:03–10:26:42 UTC (8m39s including preparation), exit 0.
  The receipt's generic process outcome is passed; the scientific verdict is REGRESSES.
- Registration SHA-256: `cf3ef17a8e01372fa3846af80f7be21b46c676b4374e81f926a5fd5661fd82ea`.
- Recorded driver SHA-256: `489064f33bca7370632e002cbf2f15c92a63a5ccca78e0b3b9b93ab23a61e7e4`.
- Rust 1.99.1 (`58cf8f9c3`, LLVM 23.1.1); non-smoke, nine paired rounds.

The archive digest matches the evidence receipt. Its provenance head supplies the
exact recipe identity (the generic receipt head field is empty). Every recorded
source hash and the registration hash were independently checked against that
commit. The driver hash is recorded provenance; the executable is not archived.
All seven compressed hashes, decoded hashes and lengths also match the existing
frozen shared-input manifest in the packed-word screen. The frozen wrapper removes
input files after success, retaining their fingerprints and parity receipts.

The host records i9-10900K, 10 cores/20 CPUs and full 0–19 affinity, unlimited
cgroup-v2 quota, intel_pstate powersave, balance_performance EPP and turbo enabled.
The diagnostic 1T cells force one lazy worker. Requested 4/8/12T use the shipped
pipeline and record 4/8/8 actual workers respectively; requested 12 is not twelve
active workers. The scorer checks the physical host, quota and toolchain contract.

All **36 full-output SHA-256/length parity checks** match the independent libbzip2
references. All **324 timed output lengths** match those references; timed rows do
not themselves perform the separate full-output hash check. The complete 18-cell,
nine-pair grid has no duplicates or missing rows, and each pair's repetitions,
workers and output counts match. Raw order follows the registered alternating
AB/BA schedule. Running the unchanged `screen.py DIRECTORY --score` reproduces
`summary.json` exactly, including every cell and REGRESSES. No samples were removed,
no result was reclassified, and no second attempt was made.

## Complete registered results

Ratios are candidate/base; intervals are paired log-ratio Student-t 95% intervals.
The [full precision table](physical-results.tsv) retains all cells, absolute median
wall seconds per decode, actual workers, paired wall ratio/interval and median
paired RSS ratio. Absolute medians need not have the same ratio as the paired result.

| Corpus | Requested threads | Workers | Base ms | Candidate ms | Wall ratio [95% CI] | RSS change % |
|---|---:|---:|---:|---:|---|---:|
| wikidata | 1 | 1 | 1103.3627 | 1005.1425 | 0.908000 [0.899996, 0.916075] | +0.000 |
| wikidata | 4 | 4 | 301.0877 | 274.7464 | 0.906484 [0.898678, 0.914357] | +0.000 |
| wikidata | 8 | 8 | 166.7850 | 157.6964 | 0.942723 [0.924406, 0.961403] | -0.560 |
| wikidata | 12 | 8 | 166.4219 | 158.1437 | 0.954046 [0.939810, 0.968498] | +0.329 |
| text | 1 | 1 | 42.3029 | 45.2063 | 1.069124 [1.057109, 1.081275] | -1.728 |
| text | 4 | 4 | 20.0966 | 20.6841 | 1.024394 [1.004461, 1.044722] | +2.397 |
| text | 8 | 8 | 20.5442 | 21.0810 | 1.013319 [1.001174, 1.025612] | +0.500 |
| text | 12 | 8 | 20.5088 | 20.9151 | 1.022385 [1.006352, 1.038673] | -0.042 |
| records | 1 | 1 | 77.3148 | 77.4180 | 0.998517 [0.991234, 1.005854] | +4.536 |
| records | 8 | 8 | 35.2698 | 35.2821 | 0.997624 [0.985319, 1.010082] | +8.853 |
| random | 1 | 1 | 67.8570 | 68.0433 | 1.000102 [0.995194, 1.005035] | -0.751 |
| random | 8 | 8 | 29.0243 | 28.9118 | 0.996229 [0.982263, 1.010393] | -0.150 |
| runs | 1 | 1 | 5.0029 | 5.4818 | 1.077459 [0.930515, 1.247608] | +4.353 |
| runs | 8 | 8 | 6.8804 | 7.3642 | 1.080796 [0.978567, 1.193705] | -11.096 |
| pattern | 1 | 1 | 21.7303 | 3.7871 | 0.177470 [0.172709, 0.182363] | -0.043 |
| pattern | 8 | 8 | 13.4523 | 4.4696 | 0.339178 [0.328578, 0.350120] | -22.320 |
| onebyte | 1 | 1 | 6.7948 | 6.5931 | 0.979959 [0.820914, 1.169818] | -4.212 |
| onebyte | 8 | 8 | 9.7183 | 8.5117 | 0.921201 [0.841129, 1.008897] | -1.708 |

Wikidata paired gains are 9.200%, 9.352%, 5.728% and 4.595% at requested
1/4/8/12T. Text harms are 6.912%, 2.439%, 1.332% and 2.238%; every lower confidence
bound exceeds one, including the shipped 4/8/12T cells. Primary harm takes precedence
and yields REGRESSES. Pattern improves strongly (82.253%/66.082% at 1/8T), but cannot
offset the registered text veto. Runs guard point harms are 7.746%/8.080%, above the
separate 5% repair threshold, although their intervals cross one. Maximum median
paired RSS growth is 8.853% on records/8T, below the 10% repair threshold.

## Disposition

Do not port this unchanged composition. The physical result establishes a text
regression, not a general failure of forward traversal or a license to reinterpret
prior experiments. A distinct bounded investigation may examine the text/guard
costs while retaining the Wikidata and pattern gains, under ordinary admission and
a new prospective question. No new experiment, implementation change, threshold
relaxation or automatic repeat is part of this completed run.

The readback closes the run card and removes only its completed queue row under
ordinary queue ownership. The historical ready tag remains at the evidenced pin:
the deployed signal workflow has no guarded expected-pin retirement action.
No unconditional clear or hold-tag manipulation is used. The immutable archive,
receipt and this report remain the duplicate-prevention record.
