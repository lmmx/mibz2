# Minimum variable-length prefix groups for inverse BWT

**STOP at the charged construction bound.** At the observed primary sizes the ordered queue costs an estimated 7.07 ms more per fresh Wikidata ×4 call than the shared planner's control. Even granting free pooling of adjacent terminal pieces, the forecast saves **18.08 ms**, short of the 20 ms gate. There is no production change, workstation request or adoption candidate.

## What survives

From maximal last-column runs, choose a piecewise prediction and group its successes by letter. A gap in the destination order can force another gap in the source order. Transport *all* permissible placements at a given depth by their two outer endpoints, then backtrack from the first safe choice. Each forced gap has a unique parent. This gives the [exact minimum for fixed successes and core identities](METHODS.md#p-minimum-variable-length-prefix-groups). It does not minimize over all predictors or grammars. A two-run primitive counterexample can force n cells.

For the frozen prediction, the 233 primary Open blocks need **4,882,688 groups**, comprising 976,020 cores and 3,906,668 forced splits. Always choosing the first or last permitted gap gives 6,052,316 or 6,089,011. With the mark and cycle cuts there are 17,633,145 terminal visits. A prefix book of 18,624,680 bytes suffices for the intervening paths. The input to the [executable reference](lift.py) is just the runs and origPtr. The largest step left is to connect the right occurrences to these words.

The path representation avoids the places-first scatter and the n-hop phrases-first acquisition in [#3872](https://github.com/lmmx/mibz2/pull/3872). Its exact reference emits ordered pieces with a single continuous settlement interface. It needs neither tiny independent CRCs nor a SmallDec assumption from [#3832](https://github.com/lmmx/mibz2/pull/3832), nor a prewired table such as the one preceding contraction in [#3929](https://github.com/lmmx/mibz2/pull/3929). The price of finding the ordered pieces is decisive.

## Evidence and gate

The [training decision](LOG.md#p1-final-endpoint-requested-by-the-owner) chose λ = 8 on the first 117 admitted primary blocks before the held-out comparison. [The full price table](finalprices.txt) gives raw charges in x1 core ms and each window separately. Rate comparisons use encoded rows. The 20 ms gate allows 0.745717 ns/row at primary volume.

| Wikidata sample | Admitted blocks | Encoded rows | Minimum groups | Run × cell ns/row | Pooled ns/row |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fit | 117 | 105,298,817 | 2,351,363 | 1.090 | 0.759 |
| Primary holdout | 116 | 104,398,845 | 2,531,325 | 1.112 | 0.786 |
| All primary | 233 | 209,697,662 | 4,882,688 | 1.101 | 0.772 |
| New December windows | 328 | 295,187,507 | 6,631,109 | 1.285 | 0.877 |
| First 100 large blocks per December prefix chunk | 785 | 706,465,771 | 13,257,900 | 1.768 | 1.156 |

The 13 [disjoint ranges](unseen.sha256) are outside the earlier December prefix. All 525 whole blocks, 295,200,080 expanded bytes, passed [the decoder and CRC controls](unseen-windows.txt) including libbzip2 and lbzip2. The 328 admitted blocks have distinct CRCs, none matching any of the 431 primary or 3,532 earlier prefix blocks. Seven of the 197 fallback blocks match earlier CRCs. There were no nonprimitive blocks in those windows. No samples were routed by their CRC. The real-data audit walks the control orbit to count word lengths. Those positions never enter the proposed algorithm.

| Primary model | C + E x1 ms | Forecast ×4 wall ms | Saving ms |
| --- | ---: | ---: | ---: |
| Uncharged queue, diagnostic only | 91.003 | 104.06 | 42.75 |
| One overlap per run × cell | 230.842 | 153.88 | −7.07 |
| One overlap per live or terminal segment | 161.893 | 128.73 | 18.08 |
| Pooled with serialized lookup, map, descriptors and atlas long exits | 191.939 | 139.18 | 7.63 |

The [0.5.35 planner](../../cost-map/README.md) has its own 146.807 ms baseline. Only its deltas are portable to the approximate 138 ms reference, giving 119.92 ms in the favourable pooled case. It retains the front, fallback, fresh pages, RLE1, CRC and the common overlap correction. The 20 ms gate requires C + E ≤ 156.375 ms. With all other cheap charges held fixed, a run × cell overlap must cost ≤ 3.459 ns, or a pooled overlap ≤ 6.824 ns. The existing ordered-intersection proxy is 7.40 ns. This is a **conditional screen**, sensitive to the proxy and to the unmeasured wiring estimate. No P decoder was timed. See [identities and memory](METHODS.md#charged-identity) and the [frozen sequence](LOG.md).

## Reproduce

Run from this directory in a disposable checkout. Code and evidence belong to the exploration begun at 1ac3b8100e6567a20608ca68c8df80f3dc0d3c1b, with Rust 1.99.1 and bench-data 21f17ee6f953542e4b5af5fb3642739f47c90245. The 342 raw CSVs and logs are stored byte-for-byte in records.gz with a [per-file index](RECORDS.tsv). The restoration script refuses to overwrite differing local results. No decoder reads this archive.

```sh
set -eo pipefail
python3 records.py restore
python3 lift.py | cmp - lift-examples.txt
python3 liftproof.py | cmp - liftproof.txt
python3 liftprice.py | cmp - liftprices.txt
python3 finalprice.py | cmp - finalprices.txt
bash verify.sh
```

[The small checks](checks-final.txt) include 9,414 Rust minimum checks, 73,347 exhaustive marked outcomes and 95,837 arbitrary success sets with 1,451,162 smaller partitions rejected. The Python programs need no corpus. Keep assertions enabled.

To recompute the censuses use the pinned corpora/wikidata.bz2 and the [December inputs](../../../bench/wikidata-distinct.json). Set PREFIX to the absolute c00…c07 chunk directory and DISTINCT_FILE to the rebuilt complete prefix corpus. For fresh ranges, the original dump must still be available or the files in DATA must already match the manifest. The windows example needs lbzip2.

```sh
root=$(cd ../../.. && pwd)
DATA=$(mktemp -d)
cargo build --manifest-path "$root/Cargo.toml" --locked --release --example windows
cargo build --manifest-path "$root/Cargo.toml" --locked --release --features moonshot --lib
DISTINCT="$PREFIX" bash liftcounts.sh
python3 unseen.py "$DATA" | cmp - unseen.sha256
mkdir -p "$DATA/whole"
"$root/target/release/examples/windows" "$DATA/whole" "$DATA/e01.bin" "$DATA"/f??.bin
bash unseen.sh "$DATA" "$PREFIX" "$DISTINCT_FILE"
python3 records.py verify
python3 finalprice.py | cmp - finalprices.txt
```

Earlier evidence remains in [METHODS](METHODS.md) and [LOG](LOG.md). The two full disposable decoder integrations, [J3](J3/totals.txt) and [M3](M3/totals.txt), cost 1.3444× and 1.2971× control in median paired public fresh calls on this four-vCPU VM. Those are separate failed experiments and supply no timing for P. No earlier stop was reversed.
