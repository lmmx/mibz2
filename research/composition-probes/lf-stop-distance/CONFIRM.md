# Reader confirmation

Freeze before the new build. The exploratory locked reader used the earlier
unchecked lane code with separate suffix buffers. The only transfer candidate
is stop.rs with checked indexing, one allocation for the strided bytes,
and a live mask per change of width. Keep production entry points and
dispatch outside Segmented untouched. Test the stock default BzReader
against the changed one, both built from the same crate tree on rustc
1.99.1 with cargo build --locked --release --example ab.

Use reader.py, 21 paired rounds plus warmup, CPU 2 at one thread,
mask 0–3 at four, all four fixed inputs, unmodified child accounting,
balanced order, length and hash on every sample, external lbzip2
digest before timing. Use the existing paired log-ratio interval.
Report all cells plus a separate low-parent 11-pair memory series.
No removal or optional extensions. Timeouts or digest failures invalidate
the comparison. A practical gain near 3% on primary text, with lower
memory or CPU, is worth testing on the i9 if no clear primary losses
appear. Call an interval crossing one inconclusive. These are transfer
screens only. No adoption or performance-policy exceptions.
