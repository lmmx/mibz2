# LF pages with an unknown origin

Use a206616f69a716ac055a99a61214fd660d80010a, the post-release decoder.
The largest remaining redundant dense work after #3510 is a second
rank-by-letter recurrence over a materialised L column. #3513 saves
cache on that route but still pays both recurrences. It lost on text.
Only the dense column route is at issue here. The primary Open and
run-record routes have different cost structures.

Write the source-tile code at MTF retirement, keeping a per-page
letter and relative address. Apply the letter starts to the directory
after the last request. Page corrections cost O(n/128 + alphabet per
tile). No LF32, L or per-row patch sweep in the direct producer.
Compare against stock 0.5.30, #3510 + #3509 and #3510 + #3513 using
the real emitted bytes of every block. The #3510 variant is split.rs
at a1405d9c0828d858d85877c8ba040ed77d635ea8. Distance and two-byte
walk pins in the #3513 builder are unchanged.

## VM development decision before data

Linux x86-64, Rust 1.99.1 Haswell with 32-byte branch alignment, CPU 2.
Use ab gen 16 random and records under the hashes from #3513. First
four complete blocks for development, then all remaining eligible
blocks once. Training is 12 paired rounds of two passes after warmup.
Report complete compact symbols to raw inverse and a separate run
through final LF construction. Time with fresh scratch per sample,
all initialisation and destruction included. Same process, balanced
four-arm order, thread CPU primary, wall also reported. Verify every
link, reachable or otherwise, the restored links after the walk and
all raw bytes against the original. Test malformed runs and patch
positions. Stop a wrong build before timing.

Allow up to two structural repairs to an identified cost. Seek at
least 3% lower CPU in construction than both dated controls on each
training input and no increase in the combined estimate against
the faster dated control. If earned, freeze code and test 20 held-out
paired rounds, one pass, log paired t 95% intervals, no exclusions.
A whole public reader is warranted if the direct construction upper
bound beats both on both inputs and combined point estimates beat
both with at least one confirmed saving over the faster control.
Otherwise keep the executable result and stop this layout. Budget
one VM only, no workstation, adoption or default change. Any new
reader test gets a separate rule beforehand. B5 remains independent.
