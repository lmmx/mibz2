# Can the LF table fit in a private 2 MiB cache?

Compare the release source b866e1585115acd455496a163506bbb72cd8bed1
and the checked distance walk 6672431cec8cfab90df8cbe67ec9a8d4b002f10a.
Both spend 3.6 MB on the ordinary links of a full block. The hot
path here is large Segmented, including text. Primary Open at high
thread counts has its own representation.

Within 32,768 successive source rows split occurrences of each
symbol into groups of 128. Reserve one of 512 tags for anchors.
Store a tag and the seven-bit ordinal. For each tag a single 32-bit
word supplies the destination base and the byte. This trades capacity
for an additional dependent load. Unlike the padded u24 investigations,
use no F-aligned gaps between symbols. Keep the exact 512 starts, 32
lanes, 32-step batches, reversed scratch, draining and join of #3509.
Transpose its artificial rows to allow a single anchor tag per tile.

This is distinct from the defeated lane changes on unchanged u32 LF,
MTF to relative LF, LF squared, and the prebuilt tagged-FL products.
See frontier/dead-ends.tsv rows 28, 43 and 70, compact-lf-capability,
maxruns-fused-segmented and the selective partial contraction record.
Where those spend more arithmetic to recover the byte we must price
an additional lookup.

## Local stop rule before measurement

Use the first four large blocks (131072 through 900000 rows) of each
fixed ab gen 16 text, random and records input. Compare each step's
decoded word and the complete inverse output with production and the
checked distance walk. Any discrepancy stops that build. Include
short cycles in correctness checks. Small tables keep the old route.

First give each arm a prepared table. Clone into retained scratch
immediately before each block, off clock for all. Pay every anchor
edit and restoration, artificial extension, output and join. Use
an untimed check, one warm and nine measured passes in balanced
three-arm order (rotate and reverse), each with three traversals of
the four tables. Linux CLOCK_THREAD_CPUTIME_ID and wall, taskset
CPU 2, no competing measurement, rustc 1.99.1, Haswell and 32-byte
branch alignment. Report all ratios, no censoring. Use the geometric
mean of paired CPU ratios. One alternative decoder for these codes
is allowed to attack a demonstrated cost. Freeze it before timing.

Only pay the streaming constructor if a variant is below 0.98 of
both controls on text and within 1.05 of both on random and records.
On qualification freeze the paid question before the remaining
blocks. On failure release the executable and stop. No physical
spend or production change.
