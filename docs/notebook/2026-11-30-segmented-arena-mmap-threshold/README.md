# SegScratch flat arena under a fixed mmap threshold: net fewer VMA operations, not more

explore, 30 November 2026. Tests finding 2 of `segmented-scratch-rss-trim-rescue`'s question: that
`e377971c`'s monolithic `1,134.5 KiB` `SegScratch::arena` stays on the heap only because
`read.rs`'s 4 MiB `CHUNK` ratchets glibc's dynamic `M_MMAP_THRESHOLD`, and that under a fixed
threshold `<= 512 KiB` (musl, macOS, or `input-window-rss-trim-rescue`) it "would add 1
`mmap`/`munmap` teardown pair per fallback worker (`+8` at `8W`), reproducing `#1660`'s
`mmap_lock` teardown contention".

## Method

- Trees: `origin/master` `a176654b` and `e377971c` (the stopped branch, on `aa32a836`; `read.rs`'s
  `CHUNK` is unchanged between them). Release builds of `mmapdrv.rs` (here): the input read into
  memory, `BzReader::parallel(Cursor, 8)`, drained with a 4 MiB buffer, as `ab`'s `mibz2` arm.
- Corpus: 40 MB of this repository's `docs/**/*.md` concatenated and repeated, `bzip2 -9`
  (10.5 MB, 45 blocks); text-like, mostly `Segmented` fallback. Not the bench's `text` corpus.
- `strace -f -e mmap,munmap,mremap`, counted by `count.sh` (here). glibc 2.39 (Ubuntu), 4-vCPU VM,
  8 workers oversubscribed. A fixed threshold is simulated by `MALLOC_MMAP_THRESHOLD_`, which
  also disables glibc's dynamic adjustment.

## Results (8 workers, six fresh processes each; rw-mmaps / munmaps / 1136 KiB arena maps)

| threshold | master `a176654b` | candidate `e377971c` |
|---|---|---|
| dynamic (default) | 19/35/0 14/31/0 10/27/0 12/30/0 14/31/0 12/29/0 | 10/27/0 14/30/0 10/27/0 12/28/0 13/31/0 15/32/0 |
| fixed 512 KiB | 67/84/0 69/86/0 68/83/0 64/82/0 68/85/0 70/87/0 | 45/62/8 43/59/8 43/61/8 51/68/8 42/59/8 39/56/8 |

Sizes under the fixed 512 KiB threshold, mean per run over three runs:

| size | master | candidate |
|---|---:|---:|
| 1760 KiB | 23.0 | 4.3 |
| 936 KiB | 20.0 | 9.3 |
| 1136 KiB (the arena) | 0 | 8.0 |
| 3516 KiB (`tt`, 900k x 4 B) | 8.0 | 8.0 |

## Reading

1. **The premise is right about the default:** with glibc's dynamic threshold the arena is never
   mmapped. The ratchet fires early: the reader's first freed 4 MiB chunk raises the threshold to
   4 MiB within the first few blocks. A handful of first-block worker allocations (1088, 936,
   3516 KiB) are mmapped before it on both trees. Both trees are level (about 13 rw-mmaps a decode).
2. **The prediction holds locally and fails in net:** under a fixed 512 KiB threshold the arena
   does add exactly 8 maps at 8 workers, one a worker, as predicted. But the candidate's total
   falls from about 68 to about 44 rw-mmaps (-35%) and from about 85 to about 61 munmaps,
   because the flat arena and capped `tt` reserve remove most of master's re-growth maps at
   1760 KiB and 936 KiB (23 -> 4.3 and 20 -> 9.3 a run). Under a fixed threshold the candidate
   reduces the VMA churn that hurt `#1660`; it does not reproduce it.
3. **For the rescue:** no need to slab the arena before composing with
   `input-window-rss-trim-rescue` on account of VMA churn. Sub-threshold slabs would remove the
   last 8 maps, an improvement, not a precondition. Recording THP and malloc settings in the
   i9 bundle (as the claim requires) remains right.

## Limits

A VM with 4 vCPUs and 8 workers; counts are timing-dependent (spread shown). A text-like corpus,
not the bench's `text`; no Wikidata. `MALLOC_MMAP_THRESHOLD_` on glibc stands in for musl or
macOS allocators, whose policies differ. Counts only: no wall time or `mmap_lock` contention
was measured, and a fixed-threshold regime is not the shipped default on Linux/glibc.
