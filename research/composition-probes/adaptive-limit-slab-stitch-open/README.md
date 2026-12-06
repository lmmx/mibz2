# `adaptive-limit-slab-stitch-open`

Standalone `#![forbid(unsafe_code)]` capability probe for investigation
`decoder-composition--adaptive-limit-slab-stitch-open` (mechanisms
`per-byte-adaptive-open-limit` and `unpermuted-slab-rle1-crc-assembly`).

Evaluates two orthogonal mechanisms atop `#2360`'s chunk-streamed `V2b_L16_S8_E2a_W4`
pipeline (`Slot4` `OutQ16` + zero-heap `OverlaidAos6` endpoint + `W4` bounded-slab walk)
on canonical `wikidata.bz2` (`82f65ace...`, 431 blocks, 209.7 MB; 117 train / 116 held-out
Open blocks) and 6 `ab gen --scale 4` guard corpora:

1. **M1 (`per-byte-adaptive-open-limit`):** sub-16 uniform `LIMIT` (`L in {2..16}`) and
   zero-extra-pass online chunk-0 per-byte adaptive `LIMIT[c] <= 16`.
2. **M2 (`unpermuted-slab-rle1-crc-assembly`):** skipping `lanes.rs`'s two full-block
   `copy_within` passes (`chunk_perm` + `backward_shift`) via O(1) linked per-segment slab
   chains streamed directly through `SliceRleCrcAssembler` (auto-vectorized zero-run fast
   path + hardware AVX2 `mibz2::rle::unrle` + `32 KiB`-batched PCLMULQDQ `crc::update_with`).

## Reproducing

Stage canonical `wikidata.bz2` (`w00..w11` via `examples/windows.rs`, plus `wiki_train.bz2` =
`w00..w05` and `wiki_heldout.bz2` = `w06..w11`) and `ab gen --scale 4` guards under `<DIR>`,
then from this directory:

```bash
cargo fmt --check
cargo clippy --release --all-targets -- -D warnings
cargo test --release
cargo run --release -- verify <DIR>
cargo run --release -- census <DIR>/wiki_train.bz2
taskset -c 0 target/release/adaptive-limit-slab-stitch-open bench <DIR>/wiki_heldout.bz2 cold64 11 C0_ship,C1_v2b,M2_u16_fused,M12_u14_fused,M12_u12_fused,M12_cm8_12_16_a10_fused
python3 run_callgrind.py target/release/adaptive-limit-slab-stitch-open <DIR>/out/w06.blocks.bz2 /tmp/cg C0_ship,C1_v2b,M2_u16_fused,M1_u12_std,M12_u14_fused,M12_cm8_12_16_a10_fused
```

See [registration.md](registration.md), [REPORT.md](REPORT.md), [findings.tsv](findings.tsv),
and [data/MANIFEST.sha256](data/MANIFEST.sha256).
