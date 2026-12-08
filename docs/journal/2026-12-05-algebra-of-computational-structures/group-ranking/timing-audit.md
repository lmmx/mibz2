# Checked: existing oracle-crossing timing receipts

**Scope.** Independent readback of archived evidence, not a new hardware run.
Starting master is `9148c8b1b9ce599bcec40fca8c689ec037de35da` (M); evidence
snapshot is `d8c7f04348e0d35242db79fb7d371456d060fd04` (E). Unless otherwise
specified, source paths below are at M and bundle/receipt paths at E. No new
grouping representation receives a timing claim from this audit.

## Inputs and integrity

**Checked (Git object readback and SHA-256).** The three archived bundles match
their recorded digests:

| Bundle path at E | Recipe/source commit | SHA-256 |
|---|---|---|
| `oracle-crossing-nocopy/run-20261207T011001Z.tar.gz` | `c0c818ef26abda1825932a4ae88216f0450e3599` | `cf48dc696039756997d9a6f7dd07433026bd836de970a1ee6a57d307ac5c291a` |
| `oracle-crossing-mreal/run-20261207T013247Z.tar.gz` | `d8425ffa74343306cb4b4714a7943aa4b894866b` | `832b4eb496952b70414b2cec16179dd43755d399ddf3aa8f0c93c88e5aa7c72f` |
| `oracle-crossing-lend/run-20261207T024202Z.tar.gz` | `cf8801d3fc6ea813e633b5e0a0a5542e8371e04b` | `38310c215331b18eb0ae797c43fbaeb097f5c7aedb8e62cc4423b618a67f4ef4` |

**Cited (receipt provenance, then checked against the archives).** These exact
`evidence.json` paths record the original evidence commits, respectively:

- `receipts/bench-oracle-crossing-nocopy/20261207T010957Z-c0c818ef26ab/evidence.json`:
  `2faa4453c99bd234a14e55ac1dbf2505dd2d4ee3`.
- `receipts/bench-oracle-crossing-mreal/20261207T013243Z-d8425ffa7434/evidence.json`:
  `02d516252ea47fa4f90a86edb6254b16dceb5a5c`.
- `receipts/bench-oracle-crossing-lend/20261207T024157Z-cf8801d3fc6e/evidence.json`:
  `bf3fe7309f043f81061535893d3b7d9c29a36933`.

**Checked (archive contents).** Each archive contains `raw_runs.jsonl`,
`score.json`, `provenance.json`, `host.json`, `measurement.json`, `commits.txt`,
and `outcome.txt`. Their `commits.txt` files share performance fingerprint
`0d50b26a33798a21c53133e05c0be0695f846210e53d24c60438bb7a5b4a58eb`.

## Recomputed observations

**Checked (120 archived child rows).** Recomputed wall medians, ranges, counts
at or below the frozen 83.88 ms threshold, idle-corrected IMC medians, and paired
log-ratio confidence intervals. Checked complete twelve-round arm grids,
successful child return codes, decoded output length `838800784`, output hash
`02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`, and IMC event
enabled percentages at least 99.5. This checks archived observations; it does
not independently rerun the underlying libbzip2 oracle.

| Recipe / arm | Median wall ms | Range ms | Rounds <=83.88 ms | Median measured DRAM GB/decode |
|---|---:|---:|---:|---:|
| nocopy / SCM | 89.8628745 | 88.056148–95.996962 | 0/12 | 1.612141226 |
| nocopy / SCMa | 89.234425 | 81.291402–115.492669 | 2/12 | 2.477370893 |
| nocopy / SCMa0 | 64.743686 | 61.927920–68.059166 | 12/12 | 1.096830572 |
| mreal / SC | 107.493055 | 106.050017–110.904874 | 0/12 | 1.806848617 |
| mreal / SCMa0 | 63.0320625 | 60.565547–65.456120 | 12/12 | 1.058679365 |
| mreal / SCa0 | 82.750740 | 79.186297–91.997557 | 10/12 | 1.298449051 |
| lend / SCa0 | 82.8495715 | 80.600957–86.575405 | 7/12 | 1.374717061 |
| lend / SCa0L | 80.811327 | 77.607044–89.075393 | 11/12 | 1.260586142 |
| lend / SCMa0 | 83.0790035 | 63.793095–88.656029 | 8/12 | 1.849898194 |
| lend / SCMa0L | 64.028149 | 61.613717–70.166277 | 12/12 | 1.103234486 |

**Checked (paired wall comparisons, rounded to four decimals).** Each interval
uses paired per-round log ratios and a two-sided 95% Student-t interval:

| Recipe | Ratio | Estimate [95% interval] |
|---|---|---|
| nocopy | SCMa0 / SCM | 0.7121 [0.6951, 0.7296] |
| nocopy | SCMa0 / SCMa | 0.6896 [0.6420, 0.7407] |
| mreal | SCa0 / SC | 0.7685 [0.7488, 0.7888] |
| mreal | SCa0 / SCMa0 | 1.3091 [1.2753, 1.3438] |
| lend | SCa0L / SCa0 | 0.9702 [0.9448, 0.9962] |
| lend | SCMa0L / SCMa0 | 0.8419 [0.7811, 0.9075] |

**Cited and checked qualification.** The lend copying real-MTF arm SCa0 fails
its frozen crossing criterion despite a median below 83.88 ms: only seven of
twelve rounds meet threshold, while eight are required. Its lent twin crosses
with eleven. Source: `research/composition-probes/oracle-crossing-composition/lend/README.md`
and `findings.tsv` at M, checked against the lend archive at E.

## What bytes and timing mean

**Cited (frozen registrations) and checked (archived child metadata).** The
recipes use i9-10900K, Rust 1.99.1, baseline codegen, `--locked --release`, fat
LTO, one codegen unit, fresh process per child, record pass outside timing,
timed decode, and hashed check pass. The plan is
`BzReader::parallel(data, 10)`, unpinned, eight lazy workers, window 32. Each x4
decode has 1,724 blocks, including 932 Open admissions (233 distinct blocks
times four). Registrations:
`research/composition-probes/oracle-crossing-composition/{nocopy,mreal,lend}/README.md` at M.

**Cited qualification.** `frontier/DECODER.md` at M calls its v0.5.23 174.9 ms
reference pinned 10T/8W; these three crossing recipes explicitly use unpinned
10T/8W. They are distinct regimes, not one paired experiment.

**Cited qualification.** The lend recipe folds every decoded byte in its timed
consumer. Nocopy and mreal use `io::sink()`. The lend registration explicitly
disallows direct comparison of its copying-arm medians with those older
recipes. Its within-recipe twins isolate lending versus copying.

**Checked in source.** At
`research/composition-probes/oracle-crossing-composition/nocopy/physical.py`
`@c0c818ef26abda1825932a4ae88216f0450e3599`, the IMC events are
`uncore_imc/data_reads/` and `uncore_imc/data_writes/`, collected system-wide
with `perf stat -a`, enabled around the timed decode through the child control
FIFOs. MiB is scaled by 2^20; unscaled event counts are 64-byte lines. The
scorer computes

```
decode_bytes = read_bytes + write_bytes - idle_rate_bytes_per_s * child_wall_s
```

where the idle rate comes from a roughly 0.25 s sample preceding each child.
Missing or insufficiently enabled counters leave bytes unmeasured without
invalidating wall evidence. The archived hosts report `perf_event_paranoid=0`.

**Checked statistical distinction.** Reported byte differences are means of
paired differences with t-intervals, not differences of arm medians. For
example, lend's real pair reports -0.134 GB, while its displayed median byte
counts differ by approximately -0.114 GB. Nocopy SCMa0-SCM reports -0.547 GB,
while median counts differ by approximately -0.515 GB.

**Checked footprint qualification.** Nocopy's raw child reports complete
supplied-crossing store size `106320652` B, versus code payload `106270324` B.
The difference is descriptor/header metadata. Count analogous metadata for any
new representation. The child also reports x1 S/C/M/R store bytes
`[50086174,120615562,33508597,209707092]` with distinct counts
`[431,233,431,431]`.

**Inference, not measurement.** A new representation's logical byte ledger
does not determine its IMC traffic. Cache reuse, write allocation/writeback,
working-set overlap and traffic outside the timed window matter. The copy
removed by nocopy was `425081296` logical bytes, yet its paired measured DRAM
effect was larger. No new group constructor or consumer has a wall or DRAM
claim in this receipt.

## Reproduction command for the archived observations

**Checked method.** The following is a self-contained presentation of the
Git/tar/hash/statistics readback used above. Run at the repository root. It
reads existing Git objects and prints observations; it creates no artifacts,
changes no refs and launches no decoder. The confidence constant is the 95%
two-sided t critical value for eleven degrees of freedom.

```sh
python3 - <<'PY'
import hashlib, io, json, math, statistics, subprocess, tarfile

E = 'd8c7f04348e0d35242db79fb7d371456d060fd04'
HASH = '02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf'
CASES = [
    ('nocopy', '20261207T011001Z',
     'cf48dc696039756997d9a6f7dd07433026bd836de970a1ee6a57d307ac5c291a',
     [('SCMa0', 'SCM'), ('SCMa0', 'SCMa')]),
    ('mreal', '20261207T013247Z',
     '832b4eb496952b70414b2cec16179dd43755d399ddf3aa8f0c93c88e5aa7c72f',
     [('SCa0', 'SC'), ('SCa0', 'SCMa0')]),
    ('lend', '20261207T024202Z',
     '38310c215331b18eb0ae797c43fbaeb097f5c7aedb8e62cc4423b618a67f4ef4',
     [('SCa0L', 'SCa0'), ('SCMa0L', 'SCMa0')]),
]
for family, stamp, expected_digest, pairs in CASES:
    path = f'oracle-crossing-{family}/run-{stamp}.tar.gz'
    blob = subprocess.check_output(['git', 'show', E + ':' + path])
    assert hashlib.sha256(blob).hexdigest() == expected_digest
    with tarfile.open(fileobj=io.BytesIO(blob), mode='r:gz') as tar:
        def read(suffix):
            matches = [m for m in tar.getmembers() if m.name.endswith('/'+suffix)]
            assert len(matches) == 1
            return tar.extractfile(matches[0]).read().decode()
        rows = [json.loads(line) for line in read('raw_runs.jsonl').splitlines()]
        print(path, read('commits.txt').strip())
    by = {}
    for row in rows:
        arm, rnd, child = row['arm'], row['round'], row['child']
        assert (arm, rnd) not in by
        by[arm, rnd] = row
        assert row['rc'] == 0 and not row['timed_out']
        assert child['out'] == 838800784 and child['hash'] == HASH
        assert child['termination'] == 'success'
        assert all(e['enabled_pct'] >= 99.5 for e in row['imc'].values())
    for arm in sorted({r['arm'] for r in rows}):
        group = [by[arm, rnd] for rnd in range(12)]
        assert sum(r['arm'] == arm for r in rows) == 12
        walls = [r['child']['wall'] for r in group]
        dram = [sum(e['bytes'] for e in r['imc'].values())
                - r['imc_idle']['rate_bps'] * r['child']['wall'] for r in group]
        print(arm, 'median_ms', statistics.median(walls)*1000,
              'range_ms', [min(walls)*1000, max(walls)*1000],
              'rounds_le_threshold', sum(w <= .08388 for w in walls),
              'median_dram_GB', statistics.median(dram)/1e9)
    for a, b in pairs:
        logs = [math.log(by[a,r]['child']['wall']/by[b,r]['child']['wall'])
                for r in range(12)]
        mean = statistics.mean(logs)
        half = 2.200985160082949 * statistics.stdev(logs)/math.sqrt(12)
        print(a+'/'+b, [math.exp(mean), math.exp(mean-half), math.exp(mean+half)])
PY
```
