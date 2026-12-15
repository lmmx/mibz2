# u8-handover-production: the u8 symbol handover on 0.5.27

*Investigation `decoder-composition--u8-handover-production`, 15 December 2026. Append-only
record. Registration frozen before timed data: [registration.md](registration.md).*

## Attempt 1: re-port and pool extension (candidate `789d06dc`)

`build/u8-syms-handover-v2` `facd5b80` (the 2 December re-port of `ffac2b97`) cherry-picks onto
master `9609e3ae` with no textual conflict in its 15 `src/` files. It no longer compiled: 0.5.27's
in-memory pool workers (`src/pooled.rs`, `src/pooled_inc.rs`) call `decode_owned`, which the port
moved to `CompactSymbols`. Those workers now read their blocks with
`read_item_compact_with_scratch` and keep a recycled `SymBuf` instead of a `Vec<u16>`; the
research-only `pooled-division` live-set probe follows. `src/placed.rs` (research, its own
`decode_inverted` route) and `src/python.rs` keep the public `u16` path.

### Exactness (this VM)

- `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings`: clean.
- `cargo test --release`: 326 passed, 0 failed.

### Stage 2: callgrind, one decode at one thread (`ab child ARM 1 corpora/wikidata.bz2`)

Pinned Wikidata `82f65ace…`, both builds `cargo build --release --locked --example ab`.

| arm (contract) | base Ir | candidate Ir | ratio |
|---|---:|---:|---:|
| `mibz2` (streaming `BzReader::parallel`) | 4,455,580,486 | 4,431,812,339 | 0.9947 |
| `mibz2-inmem` (`BzReader::parallel_in_memory`) | 4,512,529,602 | 4,488,763,982 | 0.9947 |

Both contracts lose the same 23.8 M instructions (−0.53%): the scanner's flush widening, as the
2 December record found (−0.44% then). The in-memory pool adds no further removal. This is below
the registration's 1.0% instruction bar.

### Feature-gate suites (this VM)

All CI feature suites pass after one repair (`7c1d0326`): `--no-default-features` lib and clippy,
`mtf-fold` (lib and `mtf_fold`), `forward-anchor-lanes`, `ideal-parts scan-oracle`,
`pooled-division`, `a6b-endpoint-redesign`, `trace`, `python`. The port had failed
`mtf-fold`'s `miri_fold_open_kernel_is_the_shipped_path` (it passes on master): a synthetic block
with no end-of-block symbol, ending in a run, which the `u16` loops leave uncounted and the
compact form (end implicit) closed. The scanner never hands over such a block; the test-only
converter now reads it as the `u16` loops do. The same commit lets the compact fold front read
symbol 256 through `pos256` instead of bailing to the shipped path on every block that has one.

### Stage 3: paired timing (exploratory, 4-vCPU VM)

`ab run --arms mibz2,mibz2@BASE,mibz2-inmem,mibz2-inmem@BASE --threads 1,4 --rounds 16 --settle 1`,
pinned Wikidata, candidate `7c1d0326` (default build identical to `789d06dc`), base `9609e3ae`.
Paired by round, geometric mean, 95% t-interval (`pair.py`; raw rows in `data/`). Every run
byte-identical.

| contract | T | wall | CPU | peak RSS |
|---|--:|---|---|---|
| streaming (`mibz2`) | 1 | 0.977 [0.918, 1.039] | 0.974 [0.916, 1.036] | 0.994 [0.992, 0.996] |
| in-memory (`mibz2-inmem`) | 1 | 0.997 [0.954, 1.042] | 0.998 [0.957, 1.042] | 0.991 [0.985, 0.997] |
| streaming (`mibz2`) | 4 | **0.973 [0.951, 0.996]** | 0.969 [0.939, 0.999] | 0.990 [0.927, 1.056] |
| in-memory (`mibz2-inmem`) | 4 | 0.962 [0.919, 1.007] | 0.987 [0.952, 1.023] | 0.980 [0.950, 1.010] |

**Frozen rule: met** (streaming 4T wall interval and 1T peak-RSS intervals lie below 1.000). The
instruction count fell only 0.53%, so the 4T wall point (−2.7%) is larger than the removed work
explains. Cross-binary layout offsets of about 2% per cell are documented
(`docs/notebook/2026-11-30-synthesis-forty-third-pass/`), so this is a reason to measure on the
i9, not a gain. Next: a physical i9 screen under a frozen C6 registration.

## Attempt 1, next: i9 adoption confirmation

Registered in [`adopt/ADOPTION.md`](adopt/ADOPTION.md) (C6), reusing OSF's and #2663's reviewed
harness and frozen rule with only the pins and panel names changed: panels
`bench-u8h-adopt-i9{,-text,-runs,-pattern}`, candidate `7c1d0326`, baseline `9609e3ae`.
Pre-data checks in [`adopt/pre-data.md`](adopt/pre-data.md). It queues after one independent
review. B5 evidence for the new `unsafe` kernels is a separate merge gate.

## CI's paired bench at `b2afb8fc` (default decoder identical to the candidate)

[Run 49440257423](https://github.com/lmmx/mibz2/actions/runs/49440257423) (job 152187579992),
AMD EPYC 7763, 4 vCPUs on 2 cores, 10 paired rounds, head over base `9609e3ae`; every run
byte-identical. Wall change (95% interval), peak RSS change:

| corpus | 1T | 2T | 4T | peak RSS 1T / 2T / 4T |
|---|---|---|---|---|
| wikidata | +0.3% (−2.0, +2.7) | −0.7% (−1.8, +0.4) | −1.2% (−3.1, +0.6) | −0.6% / −1.8% / +0.1% |
| text | **−2.6% (−4.4, −0.7)** | −4.6% (−9.0, +0.0) | **−3.6% (−6.8, −0.2)** | −2.2% / −9.6% / −3.7% |
| random | −1.2% (−2.4, +0.1) | −0.8% (−3.5, +1.9) | −1.1% (−3.4, +1.2) | −3.7% / −10.0% / −8.9% |
| records | +0.5% (−0.0, +1.0) | +0.3% (−2.5, +3.2) | −0.1% (−2.5, +2.3) | −3.3% / −8.1% / −10.6% |
| runs | +0.2% | −0.6% | −1.0% | ~0 |
| pattern | −0.1% | +1.6% (−10.4, +15.0) | −1.2% | +0.2% / −0.1% / −2.4% |
| onebyte | +0.5% | **+1.8% (+0.2, +3.3)** | −0.9% | ~0 |

Under PERFORMANCE-POLICY §2 this is accepted on CI's bench: there is a primary gain beyond noise
(`text` 1T and 4T), no primary loss beyond noise, and the one secondary loss (`onebyte` 2T, +1.8%)
is within 5% and listed. Peak RSS falls where `n_in_use == 256` blocks are common (`random`,
`records`: up to −10.6%), as the halved symbol slots predict. Wikidata shows no change at this
precision. §2c still requires the i9 transfer screen before merge, because the change alters
worker working sets and the scanner; that is the registered `bench-u8h-adopt-i9` panels.

CI's `occupancy` job failed at `b2afb8fc`. Its memory ledger still priced the symbol slot at two
bytes a symbol; `e1b46ab3` corrects the ledger, and the registration is re-pinned there
(`adopt/ADOPTION.md`).

## CI's paired bench at the rebased head `b944b13c` (base `89435dc2`, the registered pins' decoder)

[Run 49450880182](https://github.com/lmmx/mibz2/actions/runs/49450880182), Intel Xeon 6975P-C (a different runner model from the `b2afb8fc` run), 4 vCPUs,
10 paired rounds; every run byte-identical. Wall change (95% interval), with CPU and peak
RSS where they matter:

| corpus | 1T | 2T | 4T | peak RSS 1T / 2T / 4T |
|---|---|---|---|---|
| wikidata | −2.2% (−5.1, +0.7) | −1.1% (−2.2, +0.0) | **−1.7% (−3.2, −0.1)** | −0.6 / −3.4 / −1.1% |
| text | −0.5% | −1.2% (CPU **−3.1%**) | −3.3% (−6.8, +0.4) | −2.6 / −9.6 / −4.4% |
| random | −2.9% | **−4.1% (−7.0, −1.2)** | **−5.8% (−9.7, −1.8)** | −3.7 / −9.8 / −9.6% |
| records | −0.8% | −1.2% | −2.0% | −3.3 / −8.8 / −8.0% |
| runs | −0.1% | +0.0% | −1.7% | ~0 |
| pattern | +0.9% | +1.0% (CPU **+4.0% (+0.5, +7.5)**) | −0.2% (CPU +5.0%) | ~0 |
| onebyte | +1.8% | −1.9% | +0.2% | ~0 |

§2: a primary gain beyond noise on Wikidata (4T) and no wall loss beyond noise anywhere, so it is
accepted on CI's bench. The `pattern` CPU rise at 2T (no wall change; a 1.1 kB corpus decoding in
21 ms) is a §2d cost to weigh, not a veto. The i9 transfer screen (§2c) remains the merge gate.

## CI's paired bench at `ede78bf` (the same decoder as `b944b13c`; base `89435dc2`)

[Run 49454146871](https://github.com/lmmx/mibz2/actions/runs/49454146871), AMD EPYC 7763, 4
vCPUs, 10 paired rounds; every run byte-identical. This is a second CI run on the identical
decoder, on a different runner model from the `b944b13c` run (Xeon 6975P-C).

| corpus | 1T | 2T | 4T | peak RSS 1T / 2T / 4T |
|---|---|---|---|---|
| wikidata | −0.7% (−1.5, +0.0) | +0.4% (−1.6, +2.4) | +0.3% (−1.0, +1.7) | −1.1 / **−6.0** / −1.0% |
| text | −3.1% (−6.2, +0.2) | **−5.1% (−8.5, −1.6)** | −2.1% (−5.4, +1.2) | −2.6 / −10.2 / −4.3% |
| random | **−0.9% (−1.6, −0.2)** | **−2.5% (−4.6, −0.3)** | −1.7% | −3.3 / −12.4 / −9.2% |
| records | +0.5% | −2.4% | −0.5% | −3.3 / −9.6 / −10.5% |
| pattern | −0.8% | −5.5% | **−3.7% (−6.8, −0.6)** | ~0 |
| runs, onebyte | within noise | | | ~0 |

**Reading the two runs together.** The Xeon run's Wikidata 4T gain (−1.7%) does not repeat here
(+0.3%). On CI's 4-vCPU runners, Wikidata wall is unchanged within a percent or two, and the
gain beyond noise on a primary corpus is `text` (2T −5.1% here; 1T and 4T on the first base).
What repeats on every run is the memory: peak RSS −6..−12% at 2T on every corpus with full or
nearly full byte alphabets, and the scanner-bound `random` faster. Neither run shows a wall
loss beyond noise on any corpus; the Xeon run's `pattern` 2T CPU rise does not repeat. Each
run separately passes §2 on CI's bench. Whether Wikidata gains at the i9's 8–12 threads, where
the symbol slots' L3 traffic matters, is the registered screen's question.

**Third CI run on the same decoder** (`ba092f3`, [run 49455649747](https://github.com/lmmx/mibz2/actions/runs/49455649747), Intel Xeon 6973P-C; noisier: several intervals ±5–10%): Wikidata 1T/2T/4T −2.3% / −1.8% / +3.1% (−1.7, +8.1), none beyond noise; `records` 4T −5.1% (−8.2, −2.0) faster; text 2T CPU −1.7% faster; peak RSS random −11.2% and records −8.1% at 2T. No wall loss beyond noise. Across three runs on three runner models, Wikidata wall on CI moves between −1.7% and +3.1% with no consistent sign; memory and the dense-alphabet corpora move consistently. The i9 screen decides Wikidata.

**Fourth CI run on the same decoder** (`d1b4064`, [run 49456768602](https://github.com/lmmx/mibz2/actions/runs/49456768602), AMD EPYC 9V45): Wikidata 1T/2T/4T +0.0% / −0.4% / −1.1% (−2.7, +0.4), 4T CPU −1.0% (−1.9, −0.2) faster and peak RSS −8.1%; text 1T −1.8% (−3.3, −0.2) faster; random 2T −5.1% (−8.2, −2.0) and records 4T −3.5% (−6.8, −0.1) faster. **A risk to weigh:** `pattern` 4T wall +5.5% (−0.5, +11.9) and peak RSS +8.1% (38 → 41 MB). Neither is beyond noise and neither appeared on the other three runs (pattern 4T was −0.2%, −3.7% faster, −4.5%), but the wall point is above §2 rule 3's 5% line, so it is listed. The i9 panel `bench-u8h-adopt-i9-pattern` (1, 8, 12 threads) is the physical check. CI's bench comment is overwritten on each run, so each run's figures are kept here.

**Fifth CI run on the same decoder** (`f358f97`, [run 49457723828](https://github.com/lmmx/mibz2/actions/runs/49457723828), AMD EPYC 9V45): Wikidata 1T/2T/4T −1.6% / −1.4% / −0.9%, all within noise; random 4T −5.9% (−9.4, −2.3) faster; peak RSS −7.5..−10.8% on random and records. `pattern`: 1T **+1.6% (+0.4, +2.8) slower**, 2T +9.7% (−4.9, +26.4), 4T −4.1%. The fourth run's pattern 4T loss does not repeat. Across five runs `pattern` is the one corpus with scattered small losses: a 1T loss beyond noise of +1.6% is inside §2 rule 3's 5% bound and is listed; the 2T point is noise on a 12 ms decode. The i9 pattern guard panel (1, 8, 12 threads, n = 24) is the physical check.

**Sixth CI run on the same decoder** (`cad805c`, [run 49460257454](https://github.com/lmmx/mibz2/actions/runs/49460257454), Intel Xeon Platinum 8573C): Wikidata 1T/2T/4T +0.6% / +0.6% / −3.1% (−7.6, +1.6), within noise, peak RSS −1.0 / −4.5 / −3.7%; text 1T −1.8% (−3.1, −0.4) faster; random 4T −3.1% and records 1T/4T −0.9%/−4.7% faster; peak RSS −11.9% (random) and −13.4% (records) at 2T; pattern within noise at every count (1T +1.2% (−0.1, +2.5)); `onebyte` 2T +6.5% (−7.1, +22.2), noise. No wall loss beyond noise.

## Queued (15 December, 04:3xZ)

The C6 registration was reviewed FIT TO QUEUE (review 6344227534, instance `e3560f053f0fbe96`, at `cad805c2`), registered on master by #3409, and its Wikidata panel `bench-u8h-adopt-i9` queued by #3410 under the investigation's completion-row grant. `ready/bench-u8h-adopt-i9` is at `cad805c2070c108bed4070a01288c8789a73439d`; exact-head CI was green there. The text, runs and pattern panels follow one grant at a time, each after the previous row is read back and removed (one row per grant, LIFECYCLE §3). `adopt.py` scores only the four final bundles together.

## i9 panel 1 of 4: Wikidata (`bench-u8h-adopt-i9`), read back 15 December 05:2xZ

Final bundle `bench-u8h-adopt-i9/20261215T043518Z-cad805c2070c-batch-0002.tar.gz` on `evidence`,
SHA-256 `8bddbb9bc6734fe9eff83d2a4788f53ff77b0a754cb734622dac39aa59e62946` (matches its `.sha256`),
pin `cad805c2`, registration `6b91d63b…`, 3/3 batches, 360 samples, one output hash
`a8830caee5c511a6`, no errors. Run 04:35–04:41Z on the i9 (`louis-3xs`). Cells by the registered
harness's own code (`a6a-v2-transfer/adopt.py` `load` and table):

| T | wall cand/base | CPU | peak RSS | A/A mibz2/cand |
|---|---|---|---|---|
| 1 | 0.9956 [0.9846, 1.0066] | 0.9981 [0.9881, 1.0082] | 0.9910 [0.9879, 0.9942] | 0.9716 [0.9629, 0.9804] |
| 4 | 0.9915 [0.9242, 1.0637] | 0.9954 [0.9249, 1.0713] | 0.9453 [0.9381, 0.9525] | 1.0016 [0.9283, 1.0808] |
| 8 | 1.0114 [0.9491, 1.0777] | 1.0180 [0.9536, 1.0867] | 0.9728 [0.9564, 0.9895] | 0.9739 [0.9127, 1.0391] |
| 10 | **0.9622 [0.9403, 0.9845]** | 0.9749 [0.9542, 0.9960] | 0.9823 [0.9652, 0.9996] | 1.0140 [0.9913, 1.0373] |
| 12 | 0.9779 [0.9552, 1.0012] | 0.9722 [0.9548, 0.9898] | 0.9788 [0.9596, 0.9983] | 1.0084 [0.9693, 1.0491] |

All five cells are readable (no A/A interval lies wholly outside [0.98, 1.02]; 1T's reaches
0.9804). On the i9, Wikidata 10T wall is faster beyond noise (−3.8%) with CPU −2.5%; no cell
is slower beyond noise; peak RSS is lower at every thread count (−0.9% to −5.5%). **No verdict
yet:** the frozen rule scores the four panels together, and text, runs and pattern are still to
run. Against the claim's stricter diagnostic stop test, 8T wall is 1.011 (not ≤ 0.985) and 8T
peak RSS 0.973 (not ≤ 0.975 on Wikidata ×1; the test named ×4), reported only.
**Seventh CI run on the same decoder** (`cad805c` re-run, [run 49469863572](https://github.com/lmmx/mibz2/actions/runs/49469863572), AMD EPYC 9V74): Wikidata 1T/2T/4T −2.3% / −1.1% / −1.8%, within noise; text 1T −2.3% (−3.3, −1.3) faster; random 4T −3.7% and records 2T −4.9% faster; peak RSS −7.6..−9.9% on random/records at 2T. **`pattern` 2T +10.0% (+0.3, +20.7), slower beyond noise**; pattern 4T −4.3% faster. Pattern 2T across all eight CI runs (the first on the old base): +1.6, +1.0, −5.5, +0.8, +5.1, +9.7, −2.1, +10.0 (%). The i9 pattern panel measures 1/8/12T, not 2T: §2 rule 3 at 2T rests on CI's bench at the final integration head (a 5–10% secondary loss needs a primary gain at that thread count at least twice as large).

## i9 panel 2 of 4: text (`bench-u8h-adopt-i9-text`), read back 15 December 06:0xZ

Final bundle `bench-u8h-adopt-i9-text/20261215T053627Z-cad805c2070c-batch-0002.tar.gz`, SHA-256
`d25dcdf7f6d922741cc054a55466d1417fb759e149623a3e5bcd53165e6cb446` (matches its `.sha256`), pin
`cad805c2`, registration `10fc08f7…`, 3/3 batches, 360 samples, one output hash
`fc777964fd9417b8`, no errors.

| T | wall cand/base | CPU | peak RSS | A/A mibz2/cand |
|---|---|---|---|---|
| 1 | 0.9860 [0.9706, 1.0016] | 1.0124 [1.0008, 1.0242] | 0.9688 [0.9657, 0.9720] | 0.9805 [0.9653, 0.9960] |
| 4 | **0.9766 [0.9627, 0.9906]** | 0.9995 [0.9877, 1.0115] | 0.9972 [0.9890, 1.0053] | 0.9918 [0.9787, 1.0051] |
| 8 | 0.9921 [0.9773, 1.0072] | 1.0081 [0.9919, 1.0246] | 0.9840 [0.9827, 0.9853] | 1.0131 [0.9966, 1.0300] |
| 10 | 1.0061 [0.9865, 1.0261] | 1.0116 [0.9902, 1.0335] | 0.9841 [0.9830, 0.9853] | 1.0098 [0.9933, 1.0266] |
| 12 | 1.0115 [0.9953, 1.0281] | 1.0267 [1.0027, 1.0513] | 0.9825 [0.9810, 0.9839] | 0.9861 [0.9728, 0.9997] |

Every cell readable. Text 4T wall is faster beyond noise (−2.3%); no text cell is slower beyond noise
(12T's interval reaches 0.9953). CPU is higher beyond noise at 1T (+1.2%) and 12T (+2.7%), a §2d cost
to weigh. Peak RSS is lower at every thread count (−0.3% to −3.1%). The reviewed scorer run over the
two primary panels alone would print ADOPT (gains at text 4T and Wikidata 10T, no primary loss), but
that is **not** the frozen verdict: the runs and pattern guard panels can still give OWNER or
DEFER, and `adopt.py` scores only the four final bundles together.

## i9 panel 3 of 4: runs guard (`bench-u8h-adopt-i9-runs`), read back 15 December 06:4xZ

Final bundle `bench-u8h-adopt-i9-runs/20261215T062018Z-cad805c2070c-batch-0002.tar.gz`, SHA-256
`a247d37604c386e491dc19a66f652b54041d11a1a8a35a1ff9d61f20c2710b03` (matches), pin `cad805c2`,
registration `61abf385…`, 3/3 batches, 216 samples, one output hash `2327458fba6bc7db`, no errors.

| T | wall cand/base | CPU | peak RSS | A/A mibz2/cand |
|---|---|---|---|---|
| 1 | 0.9983 [0.9828, 1.0141] | 1.0218 [1.0105, 1.0333] | 0.9932 [0.9874, 0.9991] | 0.9945 [0.9773, 1.0119] |
| 8 | 1.0025 [0.9779, 1.0276] | 1.0242 [1.0119, 1.0366] | 1.0035 [0.9947, 1.0124] | 0.9574 [0.9361, 0.9792] (!) |
| 12 | 0.9864 [0.9600, 1.0136] | 1.0169 [1.0011, 1.0330] | 1.0021 [0.9940, 1.0102] | 0.9400 [0.9149, 0.9658] (!) |

The guard's wall is flat (no point above 1.0025), so none of OWNER, DEFER or a listed loss above 5%
is triggered; the scorer lists 8T's +0.25% point. Two A/A intervals lie wholly below [0.98, 1.02]
(runs decodes 10 MB in ~10 ms, where process-shape differences show). CPU is +1.7% to +2.4% beyond
noise at every count, a §2d diagnostic on a 38 kB input. The pattern guard is the last panel.

## i9 panel 4 of 4: pattern guard (`bench-u8h-adopt-i9-pattern`), and the frozen verdict

Final bundle `bench-u8h-adopt-i9-pattern/20261215T065726Z-cad805c2070c-batch-0002.tar.gz`, SHA-256
`64a2c8878689483227973ece15cec701c45cc7fbfd146cf45371dc6033a990a9` (matches), pin `cad805c2`,
registration `3b1c2f3b…`, 3/3 batches.

**Frozen scorer** (`python3 research/composition-probes/u8-handover-production/adopt/adopt.py WIKI TEXT RUNS PATTERN`
on the four final bundles, master `99ece201`; exit 0), verbatim:

```
| corpus | T | n | wall cand/base | CPU | peak RSS | A/A mibz2/cand |
|---|---|---|---|---|---|---|
| pattern | 1 | 24 | 1.0014 [0.9850, 1.0181] | 1.0079 [0.9995, 1.0164] | 1.0059 [1.0023, 1.0095] | 0.9697 [0.9494, 0.9904] |
| pattern | 8 | 24 | 1.0119 [0.9820, 1.0428] | 1.0184 [0.9962, 1.0411] | 1.0006 [0.9987, 1.0026] | 0.9777 [0.9421, 1.0145] |
| pattern | 12 | 24 | 1.0083 [0.9764, 1.0412] | 1.0194 [1.0020, 1.0370] | 0.9998 [0.9983, 1.0014] | 0.9705 [0.9384, 1.0037] |
| runs | 1 | 24 | 0.9983 [0.9828, 1.0141] | 1.0218 [1.0105, 1.0333] | 0.9932 [0.9874, 0.9991] | 0.9945 [0.9773, 1.0119] |
| runs | 8 | 24 | 1.0025 [0.9779, 1.0276] | 1.0242 [1.0119, 1.0366] | 1.0035 [0.9947, 1.0124] | 0.9574 [0.9361, 0.9792] (!) |
| runs | 12 | 24 | 0.9864 [0.9600, 1.0136] | 1.0169 [1.0011, 1.0330] | 1.0021 [0.9940, 1.0102] | 0.9400 [0.9149, 0.9658] (!) |
| text | 1 | 24 | 0.9860 [0.9706, 1.0016] | 1.0124 [1.0008, 1.0242] | 0.9688 [0.9657, 0.9720] | 0.9805 [0.9653, 0.9960] |
| text | 4 | 24 | 0.9766 [0.9627, 0.9906] | 0.9995 [0.9877, 1.0115] | 0.9972 [0.9890, 1.0053] | 0.9918 [0.9787, 1.0051] |
| text | 8 | 24 | 0.9921 [0.9773, 1.0072] | 1.0081 [0.9919, 1.0246] | 0.9840 [0.9827, 0.9853] | 1.0131 [0.9966, 1.0300] |
| text | 10 | 24 | 1.0061 [0.9865, 1.0261] | 1.0116 [0.9902, 1.0335] | 0.9841 [0.9830, 0.9853] | 1.0098 [0.9933, 1.0266] |
| text | 12 | 24 | 1.0115 [0.9953, 1.0281] | 1.0267 [1.0027, 1.0513] | 0.9825 [0.9810, 0.9839] | 0.9861 [0.9728, 0.9997] |
| wikidata | 1 | 24 | 0.9956 [0.9846, 1.0066] | 0.9981 [0.9881, 1.0082] | 0.9910 [0.9879, 0.9942] | 0.9716 [0.9629, 0.9804] |
| wikidata | 4 | 24 | 0.9915 [0.9242, 1.0637] | 0.9954 [0.9249, 1.0713] | 0.9453 [0.9381, 0.9525] | 1.0016 [0.9283, 1.0808] |
| wikidata | 8 | 24 | 1.0114 [0.9491, 1.0777] | 1.0180 [0.9536, 1.0867] | 0.9728 [0.9564, 0.9895] | 0.9739 [0.9127, 1.0391] |
| wikidata | 10 | 24 | 0.9622 [0.9403, 0.9845] | 0.9749 [0.9542, 0.9960] | 0.9823 [0.9652, 0.9996] | 1.0140 [0.9913, 1.0373] |
| wikidata | 12 | 24 | 0.9779 [0.9552, 1.0012] | 0.9722 [0.9548, 0.9898] | 0.9788 [0.9596, 0.9983] | 1.0084 [0.9693, 1.0491] |

verdict: ADOPT
- primary gain at [('text', 4), ('wikidata', 10)]
- listed secondary loss ('pattern', 1): 1.0014
- listed secondary loss ('pattern', 8): 1.0119
- listed secondary loss ('pattern', 12): 1.0083
- listed secondary loss ('runs', 8): 1.0025
```

**Verdict: ADOPT** under ADOPTION.md's frozen rule. Primary gains beyond noise on the target machine:
Wikidata 10T −3.8%, text 4T −2.3%; no primary cell slower beyond noise; guard losses (pattern 1T,
8T, 12T, runs 8T) are all point estimates under +1.2%, listed, never above 5%. Peak RSS is lower on
Wikidata and text at every thread count, flat on the guards. CPU is higher beyond noise on several
small-corpus cells (runs +1.7..+2.4%, pattern 12T +1.9%, text 1T/12T) and lower on Wikidata 10T/12T:
a §2d cost reported and weighed, not a gate.

**The i9 alone never adopts.** Before merge: an independent B5 review of the new `unsafe` kernels
(still outstanding); CI's paired bench at the exact integration head under §2 rules 2–4 (it also
settles the `pattern` 2T risk CI's seventh run raised, which the i9 panels do not measure); green
exact-head CI; `adopt.py --carry` at that head; a ledger row; and RELEASING §2a (0.5.28, in §3.5
preflight, publishes first). Not covered here: the in-memory contract, to be read in the next
release's in-memory History run (review 6344227534's note 1).

**CI's paired bench at the integration head `189c8c3` against master `1594c5b`** ([run 49487973011](https://github.com/lmmx/mibz2/actions/runs/49487973011), AMD EPYC 7763; every run byte-identical): Wikidata 1T/2T/4T +0.3% / +0.3% / −1.0%, within noise; **text 4T −6.4% (−11.0, −1.7) faster**; random 1T −1.7% and 4T −3.0% faster; records 2T −3.6% faster; pattern 1T/2T/4T −1.7% / +2.5% (−9.5, +16.1) / −1.4%, within noise; peak RSS −7.0% text 4T, −7.6..−10.1% random/records 2–4T. §2 at this head: a primary gain beyond noise (text 4T), no primary or secondary loss beyond noise, every point under +2.5%, memory lower. The `pattern` 2T risk from the seventh run is not repeated here.

## Handoff (15 December 08:2xZ)

The investigation's measurement is complete: frozen C6 verdict ADOPT (#3418). #3399 is mergeable at
`189c8c3b` (master merged in, records only; `adopt.py --carry` holds; exact-head CI green; CI's paired
bench at that head passes §2). Two gates remain, neither this investigation's to clear: an
independent B5 review of the new `unsafe` AVX2 kernels, and 0.5.28's publication (RELEASING §2a;
0.5.28 waits on the owner's §3.5 waiver). The exact next action is the continuation
`decoder-composition--u8-handover-production--merge` (pin `claim:release-0-5-28=done`) on origin.
