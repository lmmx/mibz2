## Native follow-up fixed after copiers.log and before balance.log

One fresh, unpinned 24-round repeated random permutation (Python seed
178934), x4 in RAM. Compare (a) current public decode_parallel(input,4),
(b) the parallel-copy bounded research pool forced locally to four workers
and two copiers, (c) the same with one copier. Cross all three with the
glibc THP tunable off (normal process) or on. Primary candidate (c) on.
Same four-CPU quota and five visible VM CPUs. Same new returned Vec,
no output reuse. Compare paired log ratios for API return wall time
against both untuned controls and the fastest other arm. Check complete
consumption time, process ticks, faults, THP and output integrity. Report
every arm including negative controls. This is a VM development decision.
Prefer the simpler two-copier option if cutting to one does not clearly
improve. A tie with another tuned arm cannot credit the extra change.
No dependency on any submitted i9 observation.
