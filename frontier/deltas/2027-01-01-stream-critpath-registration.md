claim: decoder-composition--stream-critpath
by: claude-code
outcome: partial
evidence: PR #4233; research/composition-probes/stream-critpath/{FORECAST.md,RESULTS.md,README.md,i9/}; bench/cooperative/bench-stream-critpath-i9.json (registration e66ba1ecf7d2a8f1); baseline d7bb84749, candidate 3eaa17ed1

**What was asked:** prepare the chunk-indexed streaming reader for its one i9 run: fix its formatting, confirm the source and build, make peak RSS part of the verdict, and time the generated `pattern` file or say why not.
**What I found:** the first scorer printed peak RSS and never judged it, and skipped files with missing samples. Rustfmt changes only formatting, and the ARM lint job then needed three attributes for items used only on x86-64; all three commits build the same x86-64 machine code. On a second 4-CPU VM the generated `pattern` file is 5 to 15% faster in wall time at 4 threads, where the first read it 9.7% slower with an interval spanning 1; it uses 6 to 14% more CPU and 8 to 9 MiB more memory on both.
**What changed:** `i9/score.py` applies PERFORMANCE-POLICY section 2 rule 4 at every file and both thread counts, judges every file at 2 threads as well as 10, never passes a Wikidata loss beyond noise, and requires the complete grid. `pattern-gen.bz2` (39.2 MB decoded) is a ninth judged file. The candidate is the formatted commit with those attributes. The forecast is as it was frozen before the implementation.
**What's next:** independent review at the exact head, full CI, the plan on master, then the queue row. One attempt. A PASS goes to the 0.5.43 release; the 0.5.43 preparation for StreamPool v2 is closed and is not reused.
**Caveats:** no i9 sample exists. At 2 threads, where both builds use the same reader, the generated `pattern` file read 1.041 [0.996, 1.088] on the VM, and the i9 rule makes a loss above 3% beyond noise there a LOSS. The reader asks its source for 512 KiB before its first byte and 1 to 4 MiB after that, so a source that trickles gets each block later than in 0.5.42.
**Incidents:** none
