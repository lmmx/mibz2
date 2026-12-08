claim: decoder-composition--pool-bytes-waiting
by: claude-code
outcome: done
evidence: research/composition-probes/pool-bytes-waiting/{README.md,analyse.py,findings.json,findings.tsv}; bundles pool-admission-window/run-20261208T100913Z (sha256 cfd9c8b0…) and oracle-crossing-timeline/run-20261207T090829Z (sha256 cb5c1741…) on the evidence branch

**What was asked:** with the exact block sizes in blocks_x4.tsv, test whether bytes waiting for
delivery, rather than the block count, predict the pool's slowdown and traffic in the UNSEPARATED
admission-window receipt (20261208T100908Z-e2791500df3c); report in ms of the 16.
**What I found:** frozen verdict NOT-SEPARATED. Count and bytes fit equally (leave-one-window-out
RMSE wall 31.2 against 31.6 ms, DRAM 1.12 against 1.15 GB; per-block out-of-sample 0.1417 against
0.1419; both positive in the joint model). Bytes waiting are 0.90 MB times full blocks waiting at
every window, and held runts and full blocks correlate 0.99 block by block, so this receipt cannot
tell bytes from count. Milliseconds of the 16: none with standing; descriptively, cutting the
default's waiting to window 9's at fixed concurrency implies 6.3 ms [5.0, 10.7] (count model) or
3.3 ms [2.2, 7.6] (bytes model).
**What changed:** the investigation record only. No decoder source, queue entry, frozen verdict or
lead ordering changed; no benchmark ran.
**Gap:** unchanged.
**Next:** a window sweep or uniform delivery delay (P4) moves bytes and count together. To separate
them, add a ballast arm at the default window: each finished block holds an extra written 900 KB
buffer until it is Taken (and a runt-only variant), paired with a control, measuring wall and DRAM.
**Incidents:** none.
