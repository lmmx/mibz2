# Correction to local RSS collection before scoring

During the grid, 162 of the first 234 children had exactly 274452 KiB peak
RSS. The same number appeared on onebyte and the 2.67 GB distinct decode,
on both arms. Earlier children repeatedly reported 56568 KiB. The Python
parent used read_bytes() for input hashes. Its /proc high water was
274452 KiB with only 12844 KiB still resident (local.txt). The abrupt
steps coincide with reading x4 and then distinct. On this system the
child's rusage includes a peak from before exec. These are contaminated
maxima. Discard **all** timing-grid RSS observations for both arms, keep
the unmodified raw grid, retain all its timings and verdicts. The physical
receipts and their rules are unchanged.

Before any replacement, require one memory-only pass using rss.sh,
with the same four ab executables, files, order and pair counts. The
launcher holds a result line at a time and uses a small timeout wrapper.
Record the launcher's high water. Retain only RSS, output hash, length
and cell identifiers, check them against every original child. Report
the maximum per arm and cell including absolute MiB differences. If
again censored, report the limitation. No performance re-test, selection
or opportunity to qualify the candidate on this correction.
