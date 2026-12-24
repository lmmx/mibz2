# Captures: the shared immutable inputs of build-free pricing

Built once (2026-12-24) from the decoder pinned at origin/master `10ffe9de12b6`; never rebuilt during
rounds. Wide pricing workers read them through [load.py](load.py) and compile nothing.

- 16 dev blocks, none held out: x1 (`corpora/wikidata.bz2`) Open blocks 1, 51, 106, 160, 216, 270,
  325, 379 (every 29th of the 233 Open blocks of `research/cost-map/results/block-costs.tsv`), and
  distinct-dev (`corpora/pic-distinct-dev.bz2`) blocks 25, 75, 126, 175, 225, 275, 325, 375.
- Per block: the last column `L` and the MTF/RLE2 symbols, from `mibz2::stream::Scanner` and
  `mibz2::mtf::mtf` ([capture_main.rs](capture_main.rs), crate [capture_Cargo.toml](capture_Cargo.toml));
  then [derive.py](derive.py) computes psi, the walk, positions, the pre-RLE1 text, thin rows,
  strips, the tour `S`, return-word lengths and offsets (definitions in load.py).
- Validation (derive.py, [blocks.md](blocks.md)): every block's RLE1-decoded walk has the block CRC;
  on the 8 x1 blocks `m`, strips, long words (> 16 bytes, = `long_spells`) and output length equal
  production's counts in block-costs.tsv exactly.
- Note the population difference: x1 Open blocks have m/n 0.10..0.22 (233-block mean 0.127, the x4
  objective's); distinct blocks 0.17..0.26. Price on x1 and check robustness on dev.

Regenerate (about a minute): build the crate with `mibz2 = { path = "<worktree at 10ffe9de12b6>" }`,
then `pic-capture corpora/wikidata.bz2 $ROOT x1 1 51 106 160 216 270 325 379 > $ROOT/meta-x1.jsonl`,
`pic-capture corpora/pic-distinct-dev.bz2 $ROOT dev 25 75 126 175 225 275 325 375 > $ROOT/meta-dev.jsonl`,
`python3 derive.py` (ROOT = `$PIC_CAPTURES`, default `/home/user/scratch/pic/captures`). The large
files live outside the repository; [MANIFEST.json](MANIFEST.json) holds the SHA-256 of every one.
`corpora/pic-distinct-dev.bz2` is `pic-slice corpora/wikidata-distinct.bz2 OUT 0 401`
([harness/slice](../harness/slice)); `corpora/pic-distinct-heldout.bz2` is blocks 2422..3532.
