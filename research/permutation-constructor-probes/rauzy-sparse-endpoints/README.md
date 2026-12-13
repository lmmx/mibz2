# Sparse endpoints for an executable g2 constructor

This standalone, safe Rust probe replaces only the two row-indexed endpoint
arrays in the eight-lane g2 constructor. It retains #2898's scheduler and the
live labelled constructor's grammar, marked-row transport and actual emission.
The result is a complete byte-producing constructor probe; it changes no decoder
source, default, queue or package.

## Mechanism and exactness

`index::Sparse` stores `(row+1, letter)` in 64-bit open-address slots, with
multiplicative hashing and backward-shift deletion. Each tiling has at most `r`
endpoints throughout induction. A strict step deletes one endpoint and inserts
one; an equal step removes one. Thus a fixed power-of-two capacity at least `2r`
keeps occupancy at most one half. No allocation, tombstone or unsafe access is
needed during index updates. The deletion test compares circular probe distances
so a key moves into a hole exactly when its probe crossed that hole.

`construct_auto` selects sparse once, after the paid run scan, only when its exact
capacity is at most 75% of dense capacity. It otherwise calls the original dense
generic kernel. Selection uses only `n` and `r`, and costs no second discovery
pass or per-lookup dispatch. The original always-sparse arm remains available
and its negative result is preserved.

Both controls seed readiness with ascending cumulative run ends, exactly the
order of #2898's full-row scan. Waiter lists, heap tie-breaking, step order,
labels and marked-row semantics are unchanged. Trace checks compare tick,
coincidence, participants, free/paid classification and landing. Checks also
compare the entire immutable grammar and marked state, then emit every byte.
The independent reference stably sorts column row indexes to form Psi and follows
it forward from the primary row, including arbitrary multicycle columns.

- 16,388 exhaustive binary-column/marker/lane cases (lengths 1–9, lanes 1 and 8).
- 84 deterministic constant/periodic/run/random guards through 8,192 rows.
- 20,000 dictionary insert/update/delete turns checked against dense storage at
  every row, including wrapped collision chains.
- Invalid empty input, primary row and zero lane count are rejected.
- 42 checked-in real fixture blocks: pattern 20 (frozen cap), runs 1, text 15,
  random 3, records 3. Dense and sparse event traces, all grammars and every output
  byte agree; the capacity route emits the same bytes.

The literal original producer source is retained as a test-only baseline
(`src/baseline.rs`, formatting normalized). It is never modified for measurement.
The producer's old `peak_capacity` name denotes terminal live capacity; this probe
calls it `terminal_capacity`. Actual process peak RSS is measured separately.

## Provenance and measurement contract

- Geometry/scheduler: #2898 at `cf4f1e83b840c42bca090fcd63150dde575bfc9b`.
- Grammar/marker/consumer: `research/rauzy-g2-labelled-constructor` at
  `de7f0debc9a076c0a39d8dd4890ffcba3c1428c7` (subsequently PR #2927). The byte
  consumer was reused, not independently reimplemented here.
- Initial frozen probe: `e41361cb`; initial measured source: `c011647d`.
- Capacity-route registration and code: `812dcf80`, before its timing data.
- [PROTOCOL.md](PROTOCOL.md) freezes both comparisons; input hashes and
  code/binary/environment pins are in `data/` and `data-v2/`.

Measurements are five alternating dense/candidate pairs per block, CPU 2, Rust
1.99.1, AMD EPYC 9V74 VM. Construction includes run discovery, allocation and
initialisation, indexes, readiness selection, updates, grammar and marker
transport; emission allocates and writes the complete output. Source file read,
scan/MTF and independent oracle are outside timed C+E, shared by both arms.
The table reports sums of block medians, not whole-decoder time or a confidence
interval. Endpoint bytes are exact backing-vector capacities. RSS is from a
fresh process per arm/corpus and includes scanner, oracle and output overhead.
A brief execution-environment disconnect occurred between arms' studies; no
measurement was active then, files survived, and the first result was pushed
before refinement resumed. See incident `2026-12-08T192500Z-c013e1.md`.

## Result

The capacity route passes the frozen fixture-level memory tradeoff: pooled
endpoint backing capacity is **0.499×** dense and pooled C+E is **0.985×**.
This is not a speedup claim: four families select the identical dense kernel,
and their ratios (0.949–1.002) expose the scale of VM/compiler-layout variation.
The only changed path is the repeated eight-run pattern fixture.

| Corpus | Blocks | Always-sparse C+E / dense | Capacity-route C+E / dense | Capacity-route endpoint bytes / dense | Dense → route RSS (KiB) |
|---|---:|---:|---:|---:|---:|
| pattern | 20 | 1.145 | 0.989 | 0.000036 | 32,172 → 25,176 |
| random | 3 | 1.819 | 0.949 | 1.000 | 90,860 → 90,848 |
| records | 3 | 1.808 | 0.979 | 1.000 | 93,592 → 93,572 |
| runs | 1 | 1.457 | 0.968 | 1.000 | 14,108 → 14,104 |
| text | 15 | 1.605 | 1.002 | 1.000 | 56,520 → 56,564 |
| pooled | 42 | **1.642** | **0.985** | **0.499** | process RSS is not pooled |

Always-sparse is **NO GAIN** (endpoint ratio 1.058, time 1.642). Capacity routing
is **PASS only for this frozen guard-fixture rule**. The pooled memory reduction
is driven entirely by 20 low-run-count pattern blocks; it does not establish a
saving on text or the primary Wikidata workload. On pattern, two endpoint arrays
fall from 7,199,856 bytes to 256 bytes, and process peak RSS falls about 21.7%.
Readiness and grammar costs still dominate; no decoder adoption or production
throughput claim follows. There is no further variant or physical run in this
contribution. The reusable result is the checked safe endpoint backend and its
cheap capacity route, ready for optional composition with the separate packed
waiter primitive; that composition has not been measured here.

## Reproduce

From the repository root, with its pinned Rust toolchain:

```sh
P=research/permutation-constructor-probes/rauzy-sparse-endpoints
cargo test --release --manifest-path "$P/Cargo.toml" -- --nocapture
cargo build --release --manifest-path "$P/Cargo.toml"
"$P/target/release/rauzy-sparse-endpoints" check INPUT.bz2
"$P/target/release/rauzy-sparse-endpoints" bench INPUT.bz2 5
"$P/target/release/rauzy-sparse-endpoints" bench-auto INPUT.bz2 5
python3 "$P/summarise.py"
python3 "$P/summarise.py" "$P/data-v2" auto
```

`run.py DEST [auto]` runs the fixed checked-in corpora, retaining existing complete
cells and refusing incomplete grids; supply corresponding `*-check.csv` files in
DEST first. Existing frozen evidence is never overwritten. The executable also
accepts `dense`, `sparse` or `auto` to run one arm in a fresh RSS process.
