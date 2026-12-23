# Additional record walks on Wikidata

21 December 2026. [Before data](RECORDS.md) at `95a604a7e`, with
[measurement](record_walks.py) and [scoring](record_score.py) at
`78691f871`. Diagnostic only. All ten private binaries passed the byte
and identity checks. The constructor contains calls to the A6b u128
join. Staged Cells calls the separate non-temporal store path and
includes its fence. The [compiled-code checks](record-grid/codegen.json)
also cover the scanner, front, worker kernels and feature combinations.

Every Open block here admits the narrow link width. Each maximal
thick run accounts for at least one of the records left after excluding
the maximal thin runs. Splitting around the primary row adds at most
one strip. The largest upper bound on the number of strips was
9,895, so three nodes per strip plus three fits within 65,536 nodes.
Staged Cells meets the 1/64 to 1/10 record-density condition on 198
Open originals. A later refusal and the fallback are fully charged.

Each cell below gives a ratio to fixed RBSM on the selected subset of
Wikidata and wins out of eight sweeps. Use the additional variant where
eligible, otherwise RBSM, and pay the counted branch on every block.
All source groups have the same split as the first screen. There is no
fresh holdout claim.

| Consumer | Subset | Eligible / all | Default | jcc32 |
|---|---|---:|---:|---:|
| A6b + S | training | 147 / 256 | 1.1242 (0) | 1.1307 (1) |
| Staged Cells | training | 112 / 256 | 1.6373 (0) | 1.9296 (0) |
| A6b + S | held | 86 / 175 | 1.0278 (4) | 1.1802 (1) |
| Staged Cells | held | 86 / 175 | 1.8884 (0) | 2.2362 (1) |
| A6b + S | all | 233 / 431 | 1.0893 (1) | 1.1483 (2) |
| Staged Cells | all | 198 / 431 | 1.7284 (0) | 2.0389 (0) |

Neither met the fixed 2% training gain and six-win rule. The charge on
431 blocks was 1.127 / 1.040 µs. The diagnostic per-block minimum over
the two fixed controls and these two alternatives saved 10.54% / 6.23%.
Choosing on opposite sweeps and swapping halves lost 0.04% / 8.43%.
The original training subset alone gave 8.58% / 5.76% optimistic gains
and 1.68% / 10.46% cross-sweep losses. This screen was noisy, including
a 2.78% default improvement and 4.83% jcc32 loss on the held split by
the cross-sweep method. Omitting Wikidata leaves no Open examples.
That fold charges the incumbent plus the measured branch, 1.000004
times the incumbent in either layout. Keep the registered rule.

This reaches 40 distinct arms per layout and 32 sweeps on the Wikidata
controls. The raw grids have 13,792 observations per layout. To verify
the committed data without new measurements, from the repository root

```sh
P=research/composition-probes/post-mtf-dispatch
python3 -B "$P/record_score.py" "$P/record-grid" | cmp - "$P/record-grid/report.json"
```

A separate replication with its own budget can use the same prerequisites
as the [initial screen](README.md).

```sh
work=$(mktemp -d)
python3 -B "$P/record_walks.py" build "$work"
python3 -B "$P/record_walks.py" audit "$work"
python3 -B "$P/record_walks.py" measure "$work" --cpu 1 --result "$work/prices"
python3 -B "$P/record_score.py" "$work/prices"
```

The original build used `--reuse "$first"` to take the fixed controls
and census from the first screen after verifying all binary digests.
