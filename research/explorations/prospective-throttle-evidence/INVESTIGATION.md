# Prospective throttling evidence compatibility

Question: distinguish unavailable counters from measured zero before a future
physical screen starts, preserving #2437's VOID and every frozen registration.

Acquired `explore--prospective-throttle-evidence`, session `78a3ff498905`.
Base/source: `6b4bcdfa17b7c9f056cdccd9c773a9f2bf77f56c`.
Budget: 90 minutes local analysis and hermetic correctness probes; no benchmark,
workstation execution, queue mutation or spend. Stop after a reproducible
counterexample and bounded prospective repair are recorded. No performance result
or retrospective validity change is permitted.

Before execution, freeze these cases: complete v2 and v1 counters must retain
units; absent time, invalid time and overflow must not establish a measured zero;
absent count and absent file remain unavailable; zero in both counters is measured
zero. Test the actual extracted `throttled` body with only filesystem reads
redirected to a fixture. Then test the smallest strict-parser correction against
the same cases. This is a source-level candidate, not a production port.

Archive: evidence commit `7882b5918254a76d078a2149e4059aea738c87d2`,
`a6a-v2-screen/run-20261203T100542Z.tar.gz`, SHA-256
`2d38859ae7e1385981e1217621ff9e4ec32625793f9accd3dffa0c2f2bb01ffc`.
Verify its digest before extracting the existing machine facts and row shapes.
The archive does not contain raw cpu.stat, so do not infer the cause of its nulls.
