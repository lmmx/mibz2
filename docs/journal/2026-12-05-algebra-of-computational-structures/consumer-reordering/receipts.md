# What the consumer has to preserve on the i9

**Checked** by resolving both remote refs at entry. In this note M denotes master
`1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b` and E denotes evidence
`3c0323160559498036b52b31065366d5289736ce`. Paths prefixed by M or E are at those
commits. Recipe pins below identify the code actually run on the workstation.

**Cited** from M `frontier/DECODER.md` and `frontier/CAPABILITIES.md`. The target is
10 decimal GB/s of decoded output. The named v0.5.23 reference took 174.9 ms at
pinned 10T/8W. The diagnostic runs below requested 10 threads unpinned, with
8 lazy workers, a 32-slot window, a record pass, timed decode into a sink, and
a separate hashed check pass. The 838,800,784 output bytes set a target of
83.8800784 ms. Preserve placement when repeating a particular comparison.

**Checked** by matching SHA-256 to each archive's adjacent `.sha256` file on E,
matching the bundled `provenance.json` hashes to the recipe's `README.md` and
`physical.py` at the indicated pin, and running that scorer on the archived
`raw_runs.jsonl` and `provenance.json`. The entire recomputed `score.json` and
the `outcome.txt` verdict agreed in each case. The registrations at M are under
`research/composition-probes/oracle-crossing-composition/` (root, `nocopy/`,
`mreal/` respectively). The recipe-source directories have the same paths at the
recipe pins.

| Experiment and raw archive at E | Recipe pin | Rows | SHA-256 |
|---|---|---:|---|
| `oracle-crossing-composition/run-20261207T000427Z.tar.gz` | `dddc58079811cdf6008d23214ae8abe567510654` | 84 | `0595dab4b5997bbac4468234410951dbdcf93c358722caf23640dec0024b16e3` |
| `oracle-crossing-nocopy/run-20261207T011001Z.tar.gz` | `c0c818ef26abda1825932a4ae88216f0450e3599` | 36 | `cf48dc696039756997d9a6f7dd07433026bd836de970a1ee6a57d307ac5c291a` |
| `oracle-crossing-mreal/run-20261207T013247Z.tar.gz` | `d8425ffa74343306cb4b4714a7943aa4b894866b` | 36 | `832b4eb496952b70414b2cec16179dd43755d399ddf3aa8f0c93c88e5aa7c72f` |

**Checked** in the raw rows and scores above. S, C and M mean ideal scan, Open
construction and MTF/RLE2. The suffix a supplies per-segment codes and order.
The suffix 0 skips the unread edge scratch copy. Times below are per-decode
median walls. Traffic is median system-wide IMC reads plus writes during the
timed decode after per-child idle-rate correction, in decimal GB/decode.

| Run | Arm | ms | ≤83.88 ms / 12 | IMC GB/decode |
|---|---|---:|---:|---:|
| composition | SCM | 88.89 | 0 | unmeasured |
| composition | SCMa | 113.14 | 0 | unmeasured |
| nocopy | SCM | 89.86 | 0 | 1.612 |
| nocopy | SCMa | 89.23 | 2 | 2.477 |
| nocopy | SCMa0 | 64.74 | 12 | 1.097 |
| mreal | SC | 107.49 | 0 | 1.807 |
| mreal | SCa0 | 82.75 | 10 | 1.298 |
| mreal | SCMa0 | 63.03 | 12 | 1.059 |

**Checked** in E's nocopy archive. SCMa0 ranged from 61.928 to 68.059 ms.
SCMa0/SCM was 0.7121 [0.6951, 0.7296] (paired 95% interval), with summed
worker walk time 379.3 vs 542.5 ms. Against SCMa, the copy-only control, SCMa0
removed 425,081,296 logical copied bytes, with paired mean IMC difference
−1.578 GB [−1.876, −1.280]. The SCM control pays the edge-copy handover too.
The shipped decoder comparison cannot inherit that full saving. **Conjectured**
in M `frontier/claims/decoder-composition.toml`, lead 7, that the copy and the
code stream evict one another. These counters measure aggregate traffic.

**Checked** in E's mreal archive. SCa0 ranged from 79.186 to 91.998 ms. Its
ratio to SC was 0.7685 [0.7488, 0.7888]. Restoring M spent 19.72 ms of
20.85 ms of median headroom, with paired mean IMC increase +0.238 GB
[+0.181, +0.296]. That leaves about 1.13 ms in this configuration. The supplied
record's reported footprint is 106,320,652 bytes for 233 distinct Open blocks.
It was supplied in every one of the 932 timed Open blocks among 1,724 total
block instances, with no replay fallback. Apt comparisons charge a new
consumer's metadata, expansion, ordering and CRC in the timed pass and compare
it with *the same real-M, copy-free setting*. A constructor earns a budget only
from a surviving crossing. No candidate-specific budget has been measured here.

**Checked** in M `frontier/model/receipt.json`, `frontier/MODEL.md`,
`frontier/model/2026-12-07-carry-2616-review.md`, and the receipt's row file
`frontier/model/2026-12-02-wikidata-x4-10T-unpinned-i9-scmrd.jsonl`.
Recomputing the paired log contrasts with M `frontier/tools/model_pressure.py`
gives historical wall reductions of 4.59% for S, 9.07% for C and 36.35% for SC.
The M fingerprint from `frontier/tools/frontier.py` is
`f9914d173187dbdf7713e691d27c183f2ab8bdb5bd3073b8271300aa5ec3a539`.
It differs from both the measured fingerprint and its sole reviewed carry.
The diff from that carry includes `Cargo.toml`, `src/lib.rs` and `src/pooled.rs`.
The broad matrix is stale at M under its recorded rule. The three narrow
receipts retain their measured pins and controls.

**Cited** from M
`docs/journal/2026-11-24-algorithm-level/ideal-parts/results/floor/README.md`;
**checked** against the `D share ms` rows of its adjacent `zero-copy-floor.tsv`.
In this older all-ideal comparison, replacing real serial copy-out by discard
saved 47.30 ms at 8 workers and 47.3–49.3 ms across the tested counts. The
observation prices that reader and copy path. **Proved** by unit conversion
under the assumed peak of two 64-bit DDR4-2666 channels: 2 × 8 × 2.666 GB/s ×
0.08388 s ≈ 3.58 GB across the memory controller. This bounds peak transfer,
while logical bytes read or written by a program may hit cache, trigger
write allocation, or travel more than once. In particular, subtracting
838,800,784 mandatory logical output bytes from the observed 1.097 GB cannot
determine actual discretionary DRAM traffic.
