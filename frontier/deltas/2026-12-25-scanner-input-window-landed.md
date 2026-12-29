claim: scanner-adaptive-seam-composed
by: claude-code
outcome: done
evidence: #4025 merged as 1167b7d6c46f031a12facd7c44b9ec3266155620; i9 readbacks frontier/deltas/2026-12-25-scanner-input-window-i9-readback.md (STOP) and frontier/deltas/2026-12-25-scanner-input-window-text-i9-readback.md (CLEARED); docs/journal/decisions.md; reviews 6505298331, 6506384072 and 6508251974

# The streaming reader scans compressed input where it arrived

**What landed.** `BzReader::parallel` no longer copies each 4 MiB input chunk into its scanner's window. On the i9, against master at 3d04bf96, Wikidata x4 takes 0.945 [0.942, 0.948] of the time at 10 threads and 0.926 [0.907, 0.946] at 16, no Wikidata cell is slower, and x4's peak memory is 11% to 18% lower.

**What the merge rests on.** The 24 December delta said to merge only on the run's ADMIT. The run gave STOP, on `text` at two threads, and that stands as recorded. The merge rests on two later things: the one re-run the policy allows that cell, which cleared it at 1.0015 [0.9878, 1.0155], and the owner's acceptance, for this change alone, of CI's `pattern` flag at four threads.

**What it costs.** In CI's bench at four threads: `pattern` +5.4% (+1.3%, +9.7%) at 83eb821b and +4.3% (−0.7%, +9.5%) at the merged head, on another CPU model; `random` +4.5% (+1.2%, +7.9%) at the merged head. The reviewer's 252 rounds on a 4-CPU VM read `random` there at 1.013 [1.002, 1.025] with a level control, and `pattern` level. The `random` cost looks small but real, and its cause has not been looked for. The i9 read `random` level at every count.

**Not known.** The i9 has not run this together with #3940. The 0.5.38 release comparison will be the first to do so.

**The pool.** On a 4-CPU VM the change did nothing for #3923's whole-block pool, which has its own feeder. The i9 comparison of the four combinations is parked: #3923's dispatch was rejected on 25 December, so no pool composition is eligible. Its card says what would resume it.

**For the next 16-round run at two threads:** decodes confined to two CPUs fall into two groups about 4 ms apart, in both builds. Sixteen rounds can catch them unevenly, and the interval did not warn of it. Plan enough rounds for that cell, or read its groups first.

incidents: none
