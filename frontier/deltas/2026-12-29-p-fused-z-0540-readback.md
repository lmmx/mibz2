claim: p-fused-z-0540-i9-queue
by: claude-code
outcome: done
evidence: `evidence` branch at 488854f2, bench-p-fused-z-0540-i9/20261229T221252Z-890a4995d630-batch-0003.tar.gz (sha256 a558fd754d1b7f15d7073f0f4025e032322a3da2b8e366b7f0602a4807e57525); PR #4171 at 890a4995; review 6551330216

# The front-only fused constructor passes: 7.1% less time on Wikidata x4

`bench-p-fused-z-0540-i9` ran once at the reviewed head, 22:12 to 22:32 UTC: 4,608 scored decodes, 128 paired rounds in each code layout. The four bundles match their digests, and the frozen scorer was rerun offline at the pin. Verdict: **PASS**.

`decode_parallel` into a fresh output at ten unrestricted threads, Z over 0.5.40, both layouts pooled:

- **Wikidata x4: 0.9287 [0.9258, 0.9316]**, medians 115.03 to 107.14 ms. By layout, 0.9302 and 0.9271. CPU time is 0.934.
- Wikidata x1 is 0.9313 [0.9274, 0.9353], and the distinct blocks of h06 0.9185 [0.9110, 0.9260].
- text is 0.9709 [0.9656, 0.9762]. No other guard is slower beyond noise; random is 1.0030 [0.9972, 1.0088].
- Peak memory is within the 5% limit everywhere. The most is 3.9% more, on h06.

Every input, both layouts and all medians: `research/composition-probes/p-fused-z-0540/results/i9.md`.

**Predictions.** x4 was forecast at 0.905 and 0.925 and measured at 0.930 and 0.927, so the default layout gained less than expected. x1 was forecast at 0.915 and 0.930 and measured at 0.933 and 0.930; h06 at 0.890 and 0.905, measured at 0.918 and 0.919. The secondary guards were forecast level, and text and pattern gained about 3%.

**What merges is what was measured,** apart from a formatter's line-wrap in `Cargo.toml` and two `allow(dead_code)` attributes for builds without the front's rank queues. The disassembly of `examples/ab` matches the measured arm's in all but four constants, which look like the length of the build path.

**Evidence for the unsafe code.** Miri does not compile `src/joined`, so its green check says nothing about this code. The review's guard-page and differential runs, and the six faults planted again in this port, are the evidence. All six were caught, two of them as a crash (`results/faults-0540.txt`).

**The hosted benchmark** at 890a4995 times the streaming reader, not `decode_parallel`. Of its 21 wall-time cells one reads slower: text at two threads, +3.6% (0.1 to 7.3). Wikidata is level. Z adds no work there: in Callgrind the same decode of text runs 201,585,530 instructions before and 201,586,542 after at one thread, and 0.3% fewer at two.

**Not measured:** thread counts other than ten on the i9, warm calls, and peak memory over repeated calls in one process.

**What's next.** #4171 goes to its ordinary gates, then 0.5.41 to its release qualification. Position-composed Y and the b2v9 constructor stay a separate question.

incidents: none
