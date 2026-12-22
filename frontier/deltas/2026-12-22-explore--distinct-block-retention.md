claim: explore--distinct-block-retention
by: claude-code
outcome: done
evidence: docs/journal/2026-12-22-distinct-block-retention.md; research/explorations/distinct-block-retention/{census*,kernel,results}; frozen prediction commit e29a512b3e

**What was asked:** Why distinct Wikidata blocks retain about twice the rows of the benchmark, whether that holds under like-for-like sampling, how the stages price per class, and whether an earlier stage can eliminate or traverse whole bands collectively.
**What I found:** It holds. The distinct prefix has m/n 0.225 against the benchmark's 0.127 (Open with Open, n >= 800k). Dump date is irrelevant and position decides. It is the same structure at 1.69x Huffman symbols per byte (m/n = 1.206 huff/n - 0.018, R2 0.98). Retention rates double uniformly across JSON fields; m/records, the width-1 share (41%) and rows per J piece (1.77 vs 1.85) are unchanged. The shared model prices D at 171.0 ms against 110.0 ms, and an oracle router never picks Segmented. Kernel K's collective band constructor is exact on 3,629 blocks but needs 1.24 interval operations per retained row, for a 2.3% bound. STOP.
**What changed:** Journal entry, research crate and results, one dead-ends row. src/ untouched; no i9 queue work.
