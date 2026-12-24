# P11.2: realised F2 consumer K (native decision measurement, VM, reject-only)

Status: FINAL (2026-12-24, principal). This answers R7 RANKING seed W8-2's decision measurement.
- The consumer K (LZ77 records -> text, then RLE1 + CRC) is the swing premise for the whole F2 family:
  A_10 = 119.16 - K.
- It was priced as 34.09 (oracle price list), 47.15 (check, range 38.0-54.1) and 29.71 (floor, no RLE1). It had
  never been measured.
- R7 N1 kill lines: K >= 38.6 closes the last F2 window (intra-block chains at pure-hop selects); K <= 34 keeps it
  alive.
- **All figures here are a VM measurement transferred to i9 prices by two labelled rules. They are not i9 timings
  and not whole-call throughput.**

## Input
- Records come from greedy LZ77 (literal when LPF = 0), using the most recent source of each copy. They are an
  ANALYSIS ORACLE: the parse is handed to the consumer, and only the consumer is measured.
- Generator: `lzrec.py` (sa, lcp, T from the captures). Every block is validated by full reconstruction.
- Totals over all 233 Open blocks:
  - records z = 5,824,154 (oracle price list: 5.82M), of which 20,533 are literals and 5,803,621 are copies;
  - copy lengths: <= 8 B 79.1% of copies; 9-16 3.6%; 17-32 3.2%; 33-64 4.2%; 65-128 4.3%; > 128 5.7%, which carry
    73.9% of the bytes;
  - source distances: < 16 2.9%; 16-63 4.3%; 64-4K 22.7%; 4K-32K 24.2%; 32K-256K 34.7%; > 256 KiB 11.3% (655,644
    copies).
- Greedy minimises the record count, so any other parse only adds records.

## Consumer (`lane lz CORPUS RECDIR ROUNDS`, harness/src/bin/lane.rs `lz_decode` / `lz_decode2`)
- Three standard decoders, all in safe Rust with bounds checks:
  - `lz_decode`: wildcopy, 32-B chunks when dist >= 32, 16-B when dist >= 16, LZ-overlap bytes below that;
  - v2 (`LZ_V2`): a 16-B fast path for len <= 16, dist >= 16;
  - v3 (`LZ_V3`): an 8-B fast path for len <= 8, dist >= 8.
- Settle: mibz2's own `rle::unrle` and `crc::crc32` kernels, run as separate passes.
- Exactness: all 233 blocks are byte-equal to Open's `invert_runs`, and the CRC equals the block CRC.
- Timing: each block is interleaved in alternating order with Open's `invert_runs` on the same blocks. A
  dependent-imul chain calibrates the core clock at 3.24-4.09 GHz; the host is shared, so the clock drifts between
  runs.
- Raw outputs: `lz_vm*.csv/.err`, `lz_v{1,2,3}.csv/.err`.

| decoder | cycles per record (best .. typical) | consumer / Open invert_runs |
|---|---:|---:|
| lz_decode | 22.56 .. 24.1-28.9 | 0.2285-0.2443 |
| v2, 16-B fast path | 23.87 .. 26.3-32.6 | 0.247-0.256 |
| v3, 8-B fast path | 25.87 .. 26.4-32.4 | 0.238-0.255 |

The separate-pass settle runs at 0.080-0.15 ns/B on the VM, which is 0.33-0.37 cycles/B at the best rounds.

## Transfer to i9 (x1 ms pf; `price.py` -> `price.txt`)
Two rules, both labelled:
- **(C) cycles.** Best cycles per record x z / 4.881 GHz (the frontier clock), plus an i9 L3 penalty for sources
  beyond 256 KiB: 655,644 x 3.12 ns = 2.05 ms. The VM's 2 MiB L2 per core hides these. Copy loop: 26.92-29.26 ms.
- **(R) ratio.** (consumer / Open) x Open's i9 Runs->T share (188.90 - 14.66). Copy loop: 39.81-42.57 ms. This rule
  is biased upward: the VM's caches flatter Open's random accesses more than the streaming copy loop.

| settle premise | K (C) | K (R) |
|---|---:|---:|
| floor 13.03 (CRC 9.40 + RLE1 in-place fix-up 3.63) | **41.99-44.33** | 52.84-55.60 |
| oracle price list fused model 14.66 | 43.62-45.96 | 54.47-57.23 |
| VM kernels, high end 16.0 | 44.96-47.30 | 55.81-58.57 |

The copy loop alone is 1.4-2.2x the oracle price list's K_class copy term (19.42 ms), in line with the P10.2
realisation factors.

## Verdict
**The last F2 window is CLOSED at measured realisation.** This is a VM reject-only screen, scoped to standard
wildcopy consumers.
- The most favourable corner (cycle transfer, best round, settle at its floor) gives K = 42.0 ms, which is above
  R7's 38.6 kill line. The checker's central 47.15 sits inside the measured bracket.
- Reaching the kill line needs a consumer at <= 19.7 cycles per record (a copy loop <= 23.5 ms), 13-20% faster than
  the best measured.
- Keeping the window alive (K <= 34) needs <= 15.9 cycles per record, 30% faster.
- A_10 = 119.16 - K is therefore 60.6-77.2 ms, not 85.07 (oracle price list) and about the 72.01 checked value.
- For R7's other residual (row-sparse decoders), the resume budget stays at about 10 ns per resume.
- This is not a lower bound on all consumers. **Reopen** with a consumer measured at <= 19.7 cycles per record on
  this record stream, mispredict-bearing length stream included, or with a fused settle below 13 ms.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/principal/p11-consumer
D=/tmp/claude-0/s/613950128668/scratchpad/lzrec; mkdir -p $D
python3 -B lzrec.py $D $(python3 -c "import sys; sys.path.insert(0,'../../tools'); import blocks as B; print(*B.ids())")   # ~2 min, validates every block
cd ../../harness && CARGO_TARGET_DIR=$PWD/target cargo build --release --bin lane
./target/release/lane lz ../../../corpora/wikidata.bz2 $D 7            # lz_decode; LZ_V2=1 / LZ_V3=1 for the variants
cd ../principal/p11-consumer && python3 price.py
```
