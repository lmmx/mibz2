# Wire an implicit final head during the original queue traversal

Constructor receipt for `decoder-composition--implicit-first-link`.
[Full record](../../composition-probes/implicit-first-link/README.md) ·
[implementation](../../composition-probes/implicit-first-link/paid.rs) ·
[decision](../../composition-probes/implicit-first-link/measured.txt).

The complete constructor retains all m physical u32 links, adds a
2m-byte side address space, writes only the final tier to it and
returns the exact visit count and original AA groups. Checked every
entry on the 233 enabled blocks. Held-out medians cost 2.523 / 2.529
times stock wire under default / JCC32 where 2.431 was allowed by
the separate-emission budget. STOP before the downstream program.
This is a **constructor-only** negative result. No new catalogue
record, physical run or promotion.
