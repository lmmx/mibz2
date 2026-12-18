# Dense recency buckets

Base d17f767699525122f1343a66b86e751d69531900. x86-64 Linux native
Rust 1.99.1 plus AVX2 without AVX-512, a 32-byte JCC boundary control
and identical target flags per comparison. Local feasibility only.
Limit to four hours, up to 14 structurally distinct forms. Use generated
ab scale 16 from #3483 (18c723ab8106e3478d1587a441a515800dce45ee)
random and records as the two dense workloads. Compressed SHA-256:

- random f24831b171e595ef5e93d9f3f56fd267ec3122cfa482f55cf6c73547c0af20e1
- records 943bc96221bfd7cc3f1c43c704a40aa403923292e192a81903bf553a7deb97e8

Question. Can a vector of cumulative endpoints issue the selected bucket
independently of its contents and remove the serial load and bulk shift
of far literals in mtf_avx2_compact? Only one bucket loses a byte. Keep
its survivors packed or use live-bit selection. Prior variable moving
bases, flat row SIMD shifts, symbolic chunk relabelling and unconditional
RLE updates remain stopped. This is a dense literal path only.

Start with exact first-block screens, then use all blocks. Match output
and counts at every block against production. Check sparse 256, nontrivial
runs, malformed and truncated streams, full CRC and delivery before any
transfer. Charge real RLE2, histogram, output, endpoint construction,
maintenance, compaction and disposal. Include matched repeated branch
order, at least one warm pair and seven shuffled diagnostic rounds on
one CPU. Supplied symbols are a stage comparison only.

Only advance a stage saving about 10% on either dense corpus without a
large loss on the other. Confirm survivors on at least 15 pairs, all
blocks, one worker resident compressed input to consumed released output
against the strongest shipping path, CPU and wall, both targets, peak
and exactness. Seek a whole 5% median CPU gain on both, 95% paired
log-t bounds below parity and no primary guard regression on text and
Wikidata. Check four workers and explain exposure before a workstation
proposal. Exploratory diagnostics never qualify production. No change
to the queue, release or production under this investigation.
