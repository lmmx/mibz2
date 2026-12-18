# Distillates: recorded memory accesses of mibz2's kernels

*Claim `cache-distillate`. Owner direction, 18 December 2026. Research only: no `src/` changes,
no production gates.*

Following CFAR ([Iyer, Argyraki and Candea, OSDI 2024](https://usenix.org/system/files/osdi24-iyer.pdf)),
a *distillate* records how code accesses memory, and *projectors*
([research/projectors/](../projectors/README.md)) answer one question each about any distillate
without knowing the code. CFAR generates its distillates by symbolic execution; Open's walk is an
unbounded loop whose every address comes from the previous load, which defeats that, so these
distillates are **recorded**: a copy of the kernel is run on a real block's inputs and every
access is logged. The log format, `dstl 1`, is documented in
[research/projectors/FORMAT.md](../projectors/FORMAT.md).

Beyond CFAR, each access records **the earlier load its address was computed from**. That is
what lets a projector measure the *span*, the longest chain of loads that must wait for each
other, beside the *work*, the total traffic. CFAR counts hits and misses only, and Open is fast
because its walk keeps many loads in flight.

## Step 1: Open's walk, as production's workers run it

The kernel is Open's out-tail paged tour with fused 8 KiB RLE1 + CRC settlement
(`Arena::try_walk_settle` in `src/open/out_tail_tour.rs`), at master `9a5bb2f5`. Production's
workers reach it through `decode_owned` → `invert_and_unrle_runs` →
`Kernel::try_run_with_settle`. Its stages, as the log names them:

| Stage | What it does |
|---|---|
| `anchor` | reads and replaces the links of 96 evenly spaced anchor rows |
| `chase` | 8 lanes, 32 steps a quantum: each step loads the next link from the last (the dependent chain), its code to a stack batch |
| `page` | each lane's quantum of 16-bit codes to its page in the tail of `out`; the page list |
| `restore` | the anchors' links put back |
| `spell` | codes read from the pages in tour order; each code's width and 16-byte inline slot; the word written at the head of `out` |
| `long` | words over 16 bytes, from the long-word spelling |
| `evac` | when the head reaches the unread pages, they move into the now-dead links buffer |
| `settle` | each 8 KiB of `out`: quartet filter and CRC in one pass, or runs expanded in place |
| `grow` | `out` zero-extended |

### How it is recorded

1. [`recorder/patch.py`](recorder/patch.py) patches a **throwaway worktree** of master (never the
   repository's `src/`) with a `distill` feature. One hook around the settled walk dumps its
   inputs exactly as the decoder built them (links, slots, widths, long-word spelling, the mark,
   `out`), the decoder's own buffer addresses, the walk's outcome and CRC, and the bytes it
   wrote. The hook only reads.
2. [`recorder/distill_dump_driver.rs`](recorder/distill_dump_driver.rs) decodes the file twice:
   block by block with `decode_block` (a route that walks *without* the fused settlement, which
   gives an independent reference output per block), then through
   `StreamDecoder::workers(1, …, OpenCells)`, whose worker takes production's settled route
   and fires the hook.
3. [`src/tour.rs`](src/tour.rs) is the recorded copy. Its control flow, bounds and early returns
   are transcribed from the decoder's file; only the vector kernels' arithmetic (AVX2 quartet
   filter, PCLMULQDQ CRC) is replaced by scalar code with the same result, and their accesses
   are logged at their documented widths. Safe Rust throughout.
4. `distillate walk DUMP REF OUT.dstl` replays the copy and writes the log, and **fails** unless
   the copy's outcome, CRC and output equal the decoder's settled walk *and* `decode_block`'s
   output for the block.

Addresses are the decoder's own (the dump records each buffer's pointer); arrays the original
keeps on the stack are placed at a synthetic page-aligned stack base. Registers are not memory
and are not logged.

### Result: byte-exact on every Open block

On the pinned Wikidata file (SHA-256 `82f65ace…`, 431 blocks; both of the driver's whole decodes
give the reference output SHA-256 `3f075e30…`), the copy is byte-exact with the decoder on
**all 233 Open blocks**: same outcome (all `Finished`), same CRC, same settled output, same as
`decode_block`. [`checks.tsv`](checks.tsv) has one row a block. Their mean retained rows, 114,024,
equals the performance model's independently counted mean.

The block studied first is **block 85**, the median Open block by retained rows:
`n` = 900,000, `m` = 101,980 retained rows, 17-bit links, 444 code pages, 96 settlements (10 with
RLE1 runs), evacuation from record 580,505, **697,648 records**. Across the 233 blocks a walk
logs 786,000 records on average.

### Reproduce

```sh
# corpus: python3 bench/wikidata.py build bench/wikidata.json WINDOWS target/release/examples/windows corpora/wikidata.bz2
git worktree add --detach /tmp/wt 9a5bb2f5
python3 research/distillate/recorder/patch.py /tmp/wt
(cd /tmp/wt && cargo build --release --features distill --example distill_dump &&
 ./target/release/examples/distill_dump $PWD/corpora/wikidata.bz2 /tmp/dumps 85)
cd research/distillate && cargo build --release
./target/release/distillate walk /tmp/dumps/block85.walk /tmp/dumps/block85.out /tmp/block85.dstl 9a5bb2f5
```

`all` in place of `85` dumps every block (about 1 GB); [`checks.tsv`](checks.tsv) is the loop over
them. Logs are reproducible and not committed (block 85's is 11 MB).
