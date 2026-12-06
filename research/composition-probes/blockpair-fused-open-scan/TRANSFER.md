# ColumnDirect physical wall adapter (3 December 2026)

The historical registration and all results remain unchanged. #2384 is now archived
on master. `cargo run --release --bin transfer --manifest-path
research/composition-probes/blockpair-fused-open-scan/Cargo.toml --
<base|candidate|shipped> <threads> <file>` measures complete decoded output delivery
with `Instant`; SHA-256 is computed after the timed region. Output growth, decoder
construction, magic discovery, stream scheduling, CRC and stitching are paid.

Base is the matched `V2b_L16_S8_E2a_W4` fused stream pipeline; candidate is
`A1_stream_fix` with SafeF4 and l1_gate=8. It never enables the failed paired-Huffman
arms. Both research arms use the same outer stream splitter on multistream input;
otherwise their existing block parallel path executes. Validated candidate stream
heads follow `examples/stream_split_oracle.rs`; if any piece fails, the full original
path runs and preserves malformed-input error precedence. No unsafe code is added.
Shipped is `mibz2::decode_parallel`, a contextual comparator with its own worker plan.
The driver reports stream count, workers and fallback; requested concurrency alone
is insufficient evidence of parallel execution. The physical recipe must check this.

This adapter includes shared safety repair #2404 from master. The later physical
screen freezes source SHA, all corpus inputs, thread grid and verdict before data.
No timing gathered during adapter verification is target evidence. Cumulative bounded
continuation: up to two hours engineering and one 10–15 minute workstation screen.
The original probe's terminal paired-Huffman obstruction is neither retried nor waived.
Next action is `column-direct-i9-transfer`, with queue ownership acquired separately.
