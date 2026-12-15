# An exception that holds both cursors still

Base e66ea7e090f32268691a42c7a2068224411ba0c1 (0.5.30 decoder). The paid scanner from
[#3499](https://github.com/lmmx/mibz2/tree/0afb91df225e825b255f84c2504c98478089ca02/research/composition-probes/worker-survival-safe-stack)
already batches live-bit debits, gates book building and uses a direct
window. It still branches on every entry. Can an abnormal entry be its
own successor, making one exceptional test per batch sufficient? No
offset prediction, new book or additional pass.

Compare compact block reading with all book preparation, storage,
patching, selectors and bit consumption included. Shipped code and the
H constituent of #3499 are independent controls. Run common scanner
driver and exact transcript from #3530. Check transcript, errors,
end position, accepted output and CRC before interpreting performance.
Exercise bad books, escapes in each batch position, EOB, bit exhaustion
and public truncated or mutated streams. Any unresolved mismatch stops
the arm. No new unsafe, production, signal or queue changes.

First four blocks per input for development, 8 balanced paired rounds,
10 scans a child, CPU 2 on this VM. Haswell, -O3, one codegen unit,
32-byte branch boundary mitigation. Compare child CPU time, record wall.
One compact control, the D11g control, one direct encoding on compact,
then at most three structural repairs (including composition with D11g)
before the holdout. Advance a form with Wikidata point ratio below
0.95 against both, without a guard above 1.08 vs stock. Restrict to
the affected table class as needed. Stop on a clear physical defeat.
Confirmation on the rest of the blocks, 16 balanced paired rounds per
layout, one scan a child. Require a paired log t 95% CPU upper below
0.98 on Wikidata against both in the primary layout and a lower bound
at most 1.05 vs stock on each guard. Check the direction in the native
layout too. Freeze any public decoder transfer separately, including
fresh initialization and the strongest full control. Cap 90 minutes.
